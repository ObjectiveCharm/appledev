use crate::config::ResolvedCredentials;
use crate::error::{AppError, Result};
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use chrono::Utc;
use p256::ecdsa::signature::Signer;
use p256::ecdsa::{Signature, SigningKey};
use p256::pkcs8::DecodePrivateKey;
use serde::Serialize;

/// Pure-Rust ES256 (ECDSA P-256 + SHA-256) JWT generator for Apple's official REST APIs:
/// - App Store Connect API (`aud: "appstoreconnect-v1"`)
/// - Apple Notary API v2 (`aud: "appstoreconnect-v1"`)
///
/// Supports both Team API Keys (`iss: <issuer_id>`) and Individual API Keys (`sub: "user"`).
#[derive(Clone)]
pub struct TokenSigner {
    key_id: String,
    issuer_id: Option<String>,
    signing_key: SigningKey,
}

#[derive(Serialize)]
struct JwtHeader<'a> {
    alg: &'a str,
    kid: &'a str,
    typ: &'a str,
}

#[derive(Serialize)]
struct JwtClaims<'a> {
    #[serde(skip_serializing_if = "Option::is_none")]
    iss: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    sub: Option<&'a str>,
    iat: i64,
    exp: i64,
    aud: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    scope: Option<&'a [String]>,
}

impl TokenSigner {
    pub fn from_credentials(creds: &ResolvedCredentials) -> Result<Self> {
        Self::new(
            creds.key_id.clone(),
            creds.issuer_id.clone(),
            &creds.private_key_pem,
        )
    }

    pub fn new(key_id: String, issuer_id: Option<String>, pem: &str) -> Result<Self> {
        let trimmed = pem.trim();
        let signing_key = SigningKey::from_pkcs8_pem(trimmed).map_err(|e| AppError::Auth {
            message: format!("invalid PKCS#8 ECDSA P-256 .p8 private key: {e}"),
            hint: Some(
                "Ensure the file is an untouched AuthKey_<KEY_ID>.p8 downloaded from App Store Connect.".into(),
            ),
        })?;
        Ok(Self {
            key_id,
            issuer_id,
            signing_key,
        })
    }

    /// Mint a fresh Apple REST API JWT. Apple caps token lifetime at 20 minutes (1200s);
    /// we default to 15 minutes (900s) and clamp to [60, 1200].
    pub fn mint_jwt(&self, ttl_secs: i64, scope: Option<&[String]>) -> Result<(String, i64)> {
        let now = Utc::now().timestamp();
        let ttl = ttl_secs.clamp(60, 1200);
        let exp = now + ttl;

        let header = JwtHeader {
            alg: "ES256",
            kid: &self.key_id,
            typ: "JWT",
        };
        let (iss, sub) = match &self.issuer_id {
            Some(iss) if !iss.is_empty() => (Some(iss.as_str()), None),
            _ => (None, Some("user")),
        };
        let claims = JwtClaims {
            iss,
            sub,
            iat: now,
            exp,
            aud: "appstoreconnect-v1",
            scope: scope.filter(|s| !s.is_empty()),
        };

        let header_b64 = URL_SAFE_NO_PAD.encode(serde_json::to_vec(&header)?);
        let claims_b64 = URL_SAFE_NO_PAD.encode(serde_json::to_vec(&claims)?);
        let signing_input = format!("{header_b64}.{claims_b64}");

        // Apple requires raw fixed-size 64-byte (r || s) ES256 signature (RFC 7518 Section 3.4).
        let sig: Signature = self.signing_key.sign(signing_input.as_bytes());
        let sig_b64 = URL_SAFE_NO_PAD.encode(sig.to_bytes());

        Ok((format!("{signing_input}.{sig_b64}"), exp))
    }

    pub fn key_id(&self) -> &str {
        &self.key_id
    }

    pub fn issuer_id(&self) -> Option<&str> {
        self.issuer_id.as_deref()
    }

    pub fn is_individual(&self) -> bool {
        self.issuer_id
            .as_deref()
            .map(|s| s.is_empty())
            .unwrap_or(true)
    }
}
