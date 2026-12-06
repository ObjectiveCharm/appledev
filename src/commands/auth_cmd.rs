use crate::auth::TokenSigner;
use crate::cli::AuthAction;
use crate::client::{AppleClient, ClientOptions, DEFAULT_ASC_BASE_URL};
use crate::config::{
    config_path, expand_tilde, load_config, resolve_credentials, save_config, save_key_file,
    ProfileConfig,
};
use crate::error::{AppError, Result};
use crate::output::{print_value, OutputOptions};
use base64::Engine;
use serde_json::json;
use std::fs;
use std::process::Command;

pub const ASC_API_KEYS_URL: &str = "https://appstoreconnect.apple.com/access/integrations/api";

pub async fn run(
    action: AuthAction,
    profile_override: Option<&str>,
    api_base_override: Option<&str>,
    out: &OutputOptions,
) -> Result<()> {
    match action {
        AuthAction::Guide { open_browser } => {
            let opened = if open_browser {
                try_open_browser(ASC_API_KEYS_URL)
            } else {
                false
            };
            print_value(
                json!({
                    "url": ASC_API_KEYS_URL,
                    "browser_opened": opened,
                    "steps": [
                        "1. Open https://appstoreconnect.apple.com/access/integrations/api in a browser (only auth/key creation requires browser).",
                        "2. Create a Team API Key (or Individual API Key) with the required role (e.g. Admin or App Manager).",
                        "3. Download the AuthKey_<KEY_ID>.p8 file once (Apple only allows downloading it once).",
                        "4. Copy the Key ID and Issuer ID (UUID; omit Issuer ID for Individual Keys).",
                        "5. Run: appledev auth login --key-id <KEY_ID> --issuer-id <ISSUER_ID> --key-path ~/Downloads/AuthKey_<KEY_ID>.p8 --copy-key --verify"
                    ],
                    "env_vars": [
                        "APPLEDEV_KEY_ID",
                        "APPLEDEV_ISSUER_ID",
                        "APPLEDEV_PRIVATE_KEY_PATH (or APPLEDEV_PRIVATE_KEY_B64 / APPLEDEV_PRIVATE_KEY)",
                        "APPLEDEV_PROFILE",
                        "APPLEDEV_VENDOR_NUMBER"
                    ]
                }),
                out,
            )
        }

        AuthAction::Login {
            name,
            key_id,
            issuer_id,
            key_path,
            key_b64,
            copy_key,
            vendor_number,
            open_browser,
            verify,
        } => {
            if open_browser {
                let _ = try_open_browser(ASC_API_KEYS_URL);
            }
            let Some(key_id) = key_id else {
                return Err(AppError::Usage(format!(
                    "--key-id is required. Create an API key at {ASC_API_KEYS_URL} (or pass --open-browser) and re-run `appledev auth login --key-id <KID> --issuer-id <ISS> --key-path <AuthKey.p8>`."
                )));
            };

            let (pem, stored_key_path, stored_key_b64) = if let Some(ref path) = key_path {
                let expanded = expand_tilde(path);
                let pem = fs::read_to_string(&expanded).map_err(|e| AppError::Auth {
                    message: format!("failed to read .p8 key at {}: {e}", expanded.display()),
                    hint: None,
                })?;
                if copy_key {
                    let copied = save_key_file(&name, &pem)?;
                    (pem, Some(copied.to_string_lossy().into_owned()), None)
                } else {
                    (pem, Some(expanded.to_string_lossy().into_owned()), None)
                }
            } else if let Some(ref b64) = key_b64 {
                let bytes = base64::engine::general_purpose::STANDARD
                    .decode(b64.trim())
                    .map_err(|e| AppError::Usage(format!("invalid --key-b64: {e}")))?;
                let pem = String::from_utf8(bytes)
                    .map_err(|e| AppError::Usage(format!("--key-b64 is not valid UTF-8 PEM: {e}")))?;
                if copy_key {
                    let copied = save_key_file(&name, &pem)?;
                    (pem, Some(copied.to_string_lossy().into_owned()), None)
                } else {
                    (pem, None, Some(b64.trim().to_string()))
                }
            } else {
                return Err(AppError::Usage(
                    "either --key-path <AuthKey.p8> or --key-b64 <BASE64> is required".into(),
                ));
            };

            // Validate that the private key is a valid PKCS#8 P-256 key before saving.
            let signer = TokenSigner::new(key_id.clone(), issuer_id.clone(), &pem)?;

            let mut verified = false;
            if verify {
                let base_url = api_base_override
                    .map(String::from)
                    .unwrap_or_else(|| DEFAULT_ASC_BASE_URL.into());
                let client = AppleClient::new(
                    signer.clone(),
                    ClientOptions {
                        base_url,
                        ..Default::default()
                    },
                )?;
                let _ = client.get("/v1/apps", &[("limit".into(), "1".into())]).await?;
                verified = true;
            }

            let mut cfg = load_config()?;
            cfg.profiles.insert(
                name.clone(),
                ProfileConfig {
                    key_id: key_id.clone(),
                    issuer_id: issuer_id.clone(),
                    private_key_path: stored_key_path.clone(),
                    private_key_b64: stored_key_b64,
                    vendor_number: vendor_number.clone(),
                    api_base_url: api_base_override.map(String::from),
                },
            );
            if cfg.default_profile.is_none() || name == "default" {
                cfg.default_profile = Some(name.clone());
            }
            let saved_to = save_config(&cfg)?;

            print_value(
                json!({
                    "saved": true,
                    "profile": name,
                    "default_profile": cfg.default_profile,
                    "key_id": key_id,
                    "key_type": if signer.is_individual() { "individual" } else { "team" },
                    "issuer_id": issuer_id,
                    "key_path": stored_key_path,
                    "config_path": saved_to,
                    "verified": verified
                }),
                out,
            )
        }

        AuthAction::Status { verify } => {
            let creds = resolve_credentials(profile_override)?;
            let signer = TokenSigner::from_credentials(&creds)?;
            let mut api_reachable = serde_json::Value::Null;
            if verify {
                let base_url = api_base_override
                    .map(String::from)
                    .or_else(|| creds.api_base_url.clone())
                    .unwrap_or_else(|| DEFAULT_ASC_BASE_URL.into());
                let client = AppleClient::new(
                    signer.clone(),
                    ClientOptions {
                        base_url,
                        ..Default::default()
                    },
                )?;
                let resp = client.get("/v1/apps", &[("limit".into(), "1".into())]).await?;
                let sample_count = resp
                    .get("data")
                    .and_then(|d| d.as_array())
                    .map(|a| a.len())
                    .unwrap_or(0);
                api_reachable = json!({ "ok": true, "sample_apps_returned": sample_count });
            }
            print_value(
                json!({
                    "authenticated": true,
                    "profile": creds.profile_name,
                    "source": creds.source,
                    "key_id": creds.key_id,
                    "key_type": if signer.is_individual() { "individual" } else { "team" },
                    "issuer_id": creds.issuer_id,
                    "key_path": creds.private_key_path,
                    "vendor_number": creds.vendor_number,
                    "config_path": config_path(),
                    "verification": api_reachable
                }),
                out,
            )
        }

        AuthAction::Token { ttl, scopes, raw } => {
            let creds = resolve_credentials(profile_override)?;
            let signer = TokenSigner::from_credentials(&creds)?;
            let scope_opt = if scopes.is_empty() {
                None
            } else {
                Some(scopes.as_slice())
            };
            let (token, exp) = signer.mint_jwt(ttl, scope_opt)?;
            if raw {
                println!("{token}");
                return Ok(());
            }
            print_value(
                json!({
                    "token": token,
                    "expires_at": exp,
                    "key_id": creds.key_id,
                    "issuer_id": creds.issuer_id
                }),
                out,
            )
        }

        AuthAction::Profiles => {
            let cfg = load_config()?;
            let items: Vec<_> = cfg
                .profiles
                .iter()
                .map(|(name, p)| {
                    json!({
                        "name": name,
                        "default": cfg.default_profile.as_deref() == Some(name.as_str()),
                        "key_id": p.key_id,
                        "issuer_id": p.issuer_id,
                        "key_type": if p.issuer_id.as_deref().unwrap_or("").is_empty() { "individual" } else { "team" },
                        "key_path": p.private_key_path,
                        "vendor_number": p.vendor_number
                    })
                })
                .collect();
            print_value(
                json!({
                    "config_path": config_path(),
                    "default_profile": cfg.default_profile,
                    "data": items
                }),
                out,
            )
        }

        AuthAction::Use { name } => {
            let mut cfg = load_config()?;
            if !cfg.profiles.contains_key(&name) {
                return Err(AppError::NotFound(format!("profile '{name}' not found")));
            }
            cfg.default_profile = Some(name.clone());
            save_config(&cfg)?;
            print_value(json!({ "default_profile": name }), out)
        }

        AuthAction::Remove { name } => {
            let mut cfg = load_config()?;
            if cfg.profiles.remove(&name).is_none() {
                return Err(AppError::NotFound(format!("profile '{name}' not found")));
            }
            if cfg.default_profile.as_deref() == Some(name.as_str()) {
                cfg.default_profile = cfg.profiles.keys().next().cloned();
            }
            save_config(&cfg)?;
            print_value(
                json!({
                    "removed": name,
                    "default_profile": cfg.default_profile
                }),
                out,
            )
        }
    }
}

fn try_open_browser(url: &str) -> bool {
    #[cfg(target_os = "macos")]
    {
        Command::new("open").arg(url).status().map(|s| s.success()).unwrap_or(false)
    }
    #[cfg(target_os = "linux")]
    {
        Command::new("xdg-open").arg(url).status().map(|s| s.success()).unwrap_or(false)
    }
    #[cfg(target_os = "windows")]
    {
        Command::new("cmd").args(["/C", "start", url]).status().map(|s| s.success()).unwrap_or(false)
    }
}
