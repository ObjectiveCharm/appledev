use crate::auth::TokenSigner;
use crate::error::{AppError, AppleApiErrorItem, Result};
use chrono::Utc;
use flate2::read::GzDecoder;
use reqwest::{Client, Method, StatusCode};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::io::Read;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::RwLock;

pub const DEFAULT_ASC_BASE_URL: &str = "https://api.appstoreconnect.apple.com";
pub const DEFAULT_NOTARY_BASE_URL: &str = "https://appstoreconnect.apple.com/notary/v2";

#[derive(Debug, Clone)]
pub struct ClientOptions {
    pub base_url: String,
    pub dry_run: bool,
    pub max_retries: u32,
    pub timeout_secs: u64,
    pub verbose: bool,
}

impl Default for ClientOptions {
    fn default() -> Self {
        Self {
            base_url: DEFAULT_ASC_BASE_URL.into(),
            dry_run: false,
            max_retries: 3,
            timeout_secs: 60,
            verbose: false,
        }
    }
}

#[derive(Clone)]
pub struct AppleClient {
    http: Client,
    signer: Arc<TokenSigner>,
    token_cache: Arc<RwLock<Option<(String, i64)>>>,
    opts: ClientOptions,
}

#[derive(Debug, Deserialize)]
struct AppleErrorEnvelope {
    #[serde(default)]
    errors: Vec<AppleApiErrorItem>,
}

#[derive(Debug, Serialize)]
pub struct DryRunPreview {
    pub dry_run: bool,
    pub method: String,
    pub url: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub body: Option<Value>,
}

impl AppleClient {
    pub fn new(signer: TokenSigner, opts: ClientOptions) -> Result<Self> {
        let http = Client::builder()
            .timeout(Duration::from_secs(opts.timeout_secs))
            .user_agent(concat!("appledev/", env!("CARGO_PKG_VERSION")))
            .build()?;
        Ok(Self {
            http,
            signer: Arc::new(signer),
            token_cache: Arc::new(RwLock::new(None)),
            opts,
        })
    }

    pub fn with_base_url(&self, base_url: impl Into<String>) -> Self {
        let mut cloned = self.clone();
        cloned.opts.base_url = base_url.into();
        cloned
    }

    pub fn is_dry_run(&self) -> bool {
        self.opts.dry_run
    }

    pub fn signer(&self) -> &TokenSigner {
        &self.signer
    }

    async fn bearer_token(&self, force_refresh: bool) -> Result<String> {
        let now = Utc::now().timestamp();
        if !force_refresh {
            let guard = self.token_cache.read().await;
            if let Some((tok, exp)) = guard.as_ref() {
                if *exp - now > 60 {
                    return Ok(tok.clone());
                }
            }
        }
        let (tok, exp) = self.signer.mint_jwt(900, None)?;
        let mut guard = self.token_cache.write().await;
        *guard = Some((tok.clone(), exp));
        Ok(tok)
    }

    pub fn build_url(&self, path_or_url: &str, query: &[(String, String)]) -> Result<String> {
        let raw = if path_or_url.starts_with("http://") || path_or_url.starts_with("https://") {
            path_or_url.to_string()
        } else {
            let base = self.opts.base_url.trim_end_matches('/');
            let path = if path_or_url.starts_with('/') {
                path_or_url.to_string()
            } else {
                format!("/{path_or_url}")
            };
            format!("{base}{path}")
        };
        let mut parsed =
            url::Url::parse(&raw).map_err(|e| AppError::Usage(format!("invalid URL '{raw}': {e}")))?;
        if !query.is_empty() {
            let mut pairs = parsed.query_pairs_mut();
            for (k, v) in query {
                pairs.append_pair(k, v);
            }
        }
        Ok(parsed.to_string())
    }

    pub async fn get(&self, path: &str, query: &[(String, String)]) -> Result<Value> {
        self.request_json(Method::GET, path, query, None).await
    }

    pub async fn post(&self, path: &str, body: Value) -> Result<Value> {
        self.request_json(Method::POST, path, &[], Some(body)).await
    }

    pub async fn patch(&self, path: &str, body: Value) -> Result<Value> {
        self.request_json(Method::PATCH, path, &[], Some(body)).await
    }

    pub async fn delete(&self, path: &str) -> Result<Value> {
        self.request_json(Method::DELETE, path, &[], None).await
    }

    pub async fn delete_with_body(&self, path: &str, body: Value) -> Result<Value> {
        self.request_json(Method::DELETE, path, &[], Some(body)).await
    }

    /// Execute a JSON REST request with automatic ES256 JWT auth, retry on 429/5xx,
    /// single refresh retry on 401, and `--dry-run` preview for mutating verbs.
    pub async fn request_json(
        &self,
        method: Method,
        path_or_url: &str,
        query: &[(String, String)],
        body: Option<Value>,
    ) -> Result<Value> {
        let url = self.build_url(path_or_url, query)?;

        if self.opts.dry_run && method != Method::GET {
            let preview = DryRunPreview {
                dry_run: true,
                method: method.to_string(),
                url,
                body,
            };
            return Ok(serde_json::to_value(preview)?);
        }

        let mut force_refresh = false;
        for attempt in 0..=self.opts.max_retries {
            let token = self.bearer_token(force_refresh).await?;
            force_refresh = false;

            if self.opts.verbose {
                eprintln!("[appledev] {} {}", method, url);
            }

            let mut req = self
                .http
                .request(method.clone(), &url)
                .bearer_auth(&token)
                .header("Accept", "application/json");
            if let Some(ref payload) = body {
                req = req.json(payload);
            }

            let resp = match req.send().await {
                Ok(r) => r,
                Err(e) if attempt < self.opts.max_retries && (e.is_timeout() || e.is_connect()) => {
                    tokio::time::sleep(backoff(attempt, None)).await;
                    continue;
                }
                Err(e) => return Err(AppError::Network(e)),
            };

            let status = resp.status();
            let retry_after = resp
                .headers()
                .get("retry-after")
                .and_then(|v| v.to_str().ok())
                .and_then(|s| s.parse::<u64>().ok());

            if status == StatusCode::UNAUTHORIZED && attempt == 0 {
                force_refresh = true;
                continue;
            }

            if (status == StatusCode::TOO_MANY_REQUESTS || status.is_server_error())
                && attempt < self.opts.max_retries
            {
                tokio::time::sleep(backoff(attempt, retry_after)).await;
                continue;
            }

            let text = resp.text().await?;
            if status.is_success() {
                if text.trim().is_empty() {
                    return Ok(json!({ "ok": true, "status": status.as_u16() }));
                }
                let parsed: Value = serde_json::from_str(&text)
                    .unwrap_or_else(|_| json!({ "raw": text, "status": status.as_u16() }));
                return Ok(parsed);
            }

            return Err(parse_apple_error(status, &text));
        }

        Err(AppError::Other("request exceeded max retries".into()))
    }

    /// Fetch paginated JSON:API collection endpoints (`links.next`).
    /// When `fetch_all` is false, returns the single page response.
    /// When `fetch_all` is true, merges all `data` items and `included` items across pages up to `max_pages`.
    pub async fn get_paginated(
        &self,
        path: &str,
        query: &[(String, String)],
        fetch_all: bool,
        max_pages: usize,
    ) -> Result<Value> {
        let first = self.get(path, query).await?;
        if !fetch_all {
            return Ok(first);
        }

        let mut all_data = first
            .get("data")
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default();
        let mut all_included = first
            .get("included")
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default();

        let mut next_url = extract_next_link(&first);
        let mut pages_fetched = 1usize;
        let mut truncated = false;

        while let Some(url) = next_url.take() {
            if pages_fetched >= max_pages {
                truncated = true;
                break;
            }
            let page = self.request_json(Method::GET, &url, &[], None).await?;
            if let Some(arr) = page.get("data").and_then(|v| v.as_array()) {
                all_data.extend(arr.iter().cloned());
            }
            if let Some(inc) = page.get("included").and_then(|v| v.as_array()) {
                all_included.extend(inc.iter().cloned());
            }
            next_url = extract_next_link(&page);
            pages_fetched += 1;
        }

        let mut result = serde_json::Map::new();
        result.insert("data".into(), Value::Array(all_data));
        if !all_included.is_empty() {
            result.insert("included".into(), Value::Array(all_included));
        }
        result.insert(
            "meta".into(),
            json!({
                "pages_fetched": pages_fetched,
                "truncated": truncated,
            }),
        );
        Ok(Value::Object(result))
    }

    /// Download raw bytes (e.g. gzipped Sales/Finance reports or diagnostic logs).
    pub async fn get_bytes(
        &self,
        path: &str,
        query: &[(String, String)],
        accept: &str,
    ) -> Result<(Vec<u8>, Option<String>)> {
        let url = self.build_url(path, query)?;
        let token = self.bearer_token(false).await?;
        let resp = self
            .http
            .get(&url)
            .bearer_auth(&token)
            .header("Accept", accept)
            .send()
            .await?;

        let status = resp.status();
        let content_type = resp
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .map(String::from);

        if status.is_success() {
            let bytes = resp.bytes().await?.to_vec();
            return Ok((bytes, content_type));
        }

        let text = resp.text().await?;
        Err(parse_apple_error(status, &text))
    }

    /// Decompress gzip payload if gzip magic header is present, otherwise return as UTF-8 text.
    pub fn maybe_gunzip_to_string(bytes: &[u8]) -> Result<String> {
        if bytes.len() >= 2 && bytes[0] == 0x1f && bytes[1] == 0x8b {
            let mut decoder = GzDecoder::new(bytes);
            let mut out = String::new();
            decoder.read_to_string(&mut out)?;
            Ok(out)
        } else {
            Ok(String::from_utf8_lossy(bytes).into_owned())
        }
    }
}

fn extract_next_link(val: &Value) -> Option<String> {
    val.get("links")
        .and_then(|l| l.get("next"))
        .and_then(|n| n.as_str())
        .map(String::from)
}

fn backoff(attempt: u32, retry_after_secs: Option<u64>) -> Duration {
    if let Some(secs) = retry_after_secs {
        return Duration::from_secs(secs.clamp(1, 60));
    }
    Duration::from_millis(500 * (1u64 << attempt.min(5)))
}

pub fn parse_apple_error(status: StatusCode, body: &str) -> AppError {
    let code = status.as_u16();
    let retryable = code == 429 || (500..=599).contains(&code);
    if let Ok(env) = serde_json::from_str::<AppleErrorEnvelope>(body) {
        if !env.errors.is_empty() {
            let summary = env
                .errors
                .iter()
                .map(|e| {
                    let t = e.title.as_deref().unwrap_or("Error");
                    let d = e.detail.as_deref().unwrap_or("");
                    if d.is_empty() {
                        t.to_string()
                    } else {
                        format!("{t}: {d}")
                    }
                })
                .collect::<Vec<_>>()
                .join(" | ");
            return AppError::AppleApi {
                status: code,
                message: summary,
                errors: env.errors,
                retryable,
            };
        }
    }
    let snippet = body.trim();
    let message = if snippet.is_empty() {
        status.canonical_reason().unwrap_or("HTTP error").to_string()
    } else {
        snippet.chars().take(400).collect()
    };
    AppError::AppleApi {
        status: code,
        message,
        errors: vec![],
        retryable,
    }
}
