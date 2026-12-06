use crate::error::{AppError, Result};
use base64::Engine;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ConfigFile {
    #[serde(default)]
    pub default_profile: Option<String>,
    #[serde(default)]
    pub profiles: BTreeMap<String, ProfileConfig>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProfileConfig {
    pub key_id: String,
    /// Optional for Apple Individual API Keys (uses `sub: "user"` when absent).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub issuer_id: Option<String>,
    /// Path to the `.p8` private key file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub private_key_path: Option<String>,
    /// Optional base64-encoded PEM stored in config (0600 file permissions).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub private_key_b64: Option<String>,
    /// Optional default vendor number for sales/finance reports.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vendor_number: Option<String>,
    /// Optional API base URL override (for testing/proxies).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub api_base_url: Option<String>,
}

#[derive(Debug, Clone)]
pub struct ResolvedCredentials {
    pub profile_name: String,
    pub key_id: String,
    pub issuer_id: Option<String>,
    pub private_key_pem: String,
    pub private_key_path: Option<PathBuf>,
    pub vendor_number: Option<String>,
    pub api_base_url: Option<String>,
    pub source: String,
}

pub fn config_dir() -> PathBuf {
    if let Ok(dir) = std::env::var("APPLEDEV_CONFIG_DIR") {
        return PathBuf::from(dir);
    }
    dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("appledev")
}

pub fn config_path() -> PathBuf {
    config_dir().join("config.toml")
}

pub fn keys_dir() -> PathBuf {
    config_dir().join("keys")
}

pub fn load_config() -> Result<ConfigFile> {
    let path = config_path();
    if !path.exists() {
        return Ok(ConfigFile::default());
    }
    let content = fs::read_to_string(&path)?;
    toml::from_str(&content)
        .map_err(|e| AppError::Other(format!("failed to parse {}: {e}", path.display())))
}

pub fn save_config(cfg: &ConfigFile) -> Result<PathBuf> {
    let dir = config_dir();
    fs::create_dir_all(&dir)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&dir, fs::Permissions::from_mode(0o700));
    }
    let path = config_path();
    let body = toml::to_string_pretty(cfg)
        .map_err(|e| AppError::Other(format!("failed to serialize config: {e}")))?;
    fs::write(&path, body)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&path, fs::Permissions::from_mode(0o600));
    }
    Ok(path)
}

pub fn save_key_file(profile_name: &str, pem: &str) -> Result<PathBuf> {
    let dir = keys_dir();
    fs::create_dir_all(&dir)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&dir, fs::Permissions::from_mode(0o700));
    }
    let safe_name: String = profile_name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let path = dir.join(format!("{safe_name}.p8"));
    fs::write(&path, pem)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&path, fs::Permissions::from_mode(0o600));
    }
    Ok(path)
}

/// Resolve credentials in priority order:
/// 1. Explicit env vars (`APPLEDEV_KEY_ID` + `APPLEDEV_PRIVATE_KEY_PATH` / `APPLEDEV_PRIVATE_KEY_B64` / `APPLEDEV_PRIVATE_KEY`)
/// 2. Named profile (`--profile` or `APPLEDEV_PROFILE` or `default_profile` in `config.toml`)
/// 3. Standard Xcode/Apple private key fallback (`~/.appstoreconnect/private_keys/AuthKey_<KEY_ID>.p8`)
pub fn resolve_credentials(profile_override: Option<&str>) -> Result<ResolvedCredentials> {
    // 1. Check direct environment variables when no explicit profile override was passed.
    if profile_override.is_none() {
        if let Ok(key_id) = std::env::var("APPLEDEV_KEY_ID") {
            if !key_id.trim().is_empty() {
                let issuer_id = std::env::var("APPLEDEV_ISSUER_ID")
                    .ok()
                    .filter(|s| !s.trim().is_empty());
                let (pem, key_path) = resolve_env_key(&key_id)?;
                return Ok(ResolvedCredentials {
                    profile_name: "env".into(),
                    key_id: key_id.trim().to_string(),
                    issuer_id,
                    private_key_pem: pem,
                    private_key_path: key_path,
                    vendor_number: std::env::var("APPLEDEV_VENDOR_NUMBER")
                        .ok()
                        .filter(|s| !s.trim().is_empty()),
                    api_base_url: std::env::var("APPLEDEV_API_BASE_URL")
                        .ok()
                        .filter(|s| !s.trim().is_empty()),
                    source: "environment".into(),
                });
            }
        }
    }

    // 2. Load from config.toml
    let cfg = load_config()?;
    let env_profile = std::env::var("APPLEDEV_PROFILE")
        .ok()
        .filter(|s| !s.trim().is_empty());
    let chosen_name = profile_override
        .map(String::from)
        .or(env_profile)
        .or(cfg.default_profile.clone())
        .or_else(|| {
            if cfg.profiles.len() == 1 {
                cfg.profiles.keys().next().cloned()
            } else {
                None
            }
        })
        .ok_or_else(|| AppError::Auth {
            message: "no Apple Developer / App Store Connect credentials configured".into(),
            hint: Some(
                "Run `appledev auth login --key-id <KID> --issuer-id <ISS> --key-path <AuthKey.p8>` or set APPLEDEV_KEY_ID / APPLEDEV_ISSUER_ID / APPLEDEV_PRIVATE_KEY_PATH.".into(),
            ),
        })?;

    let profile = cfg
        .profiles
        .get(&chosen_name)
        .ok_or_else(|| AppError::Auth {
            message: format!("profile '{chosen_name}' not found in {}", config_path().display()),
            hint: Some("Run `appledev auth profiles` to list available profiles.".into()),
        })?;

    let (pem, key_path) = load_profile_pem(profile)?;
    let api_base_url = std::env::var("APPLEDEV_API_BASE_URL")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .or_else(|| profile.api_base_url.clone());

    Ok(ResolvedCredentials {
        profile_name: chosen_name.clone(),
        key_id: profile.key_id.clone(),
        issuer_id: profile.issuer_id.clone(),
        private_key_pem: pem,
        private_key_path: key_path,
        vendor_number: std::env::var("APPLEDEV_VENDOR_NUMBER")
            .ok()
            .filter(|s| !s.trim().is_empty())
            .or_else(|| profile.vendor_number.clone()),
        api_base_url,
        source: format!("profile:{chosen_name}"),
    })
}

fn resolve_env_key(key_id: &str) -> Result<(String, Option<PathBuf>)> {
    if let Ok(path) = std::env::var("APPLEDEV_PRIVATE_KEY_PATH") {
        if !path.trim().is_empty() {
            let expanded = expand_tilde(&path);
            let pem = fs::read_to_string(&expanded).map_err(|e| AppError::Auth {
                message: format!("failed to read private key at {}: {e}", expanded.display()),
                hint: None,
            })?;
            return Ok((pem, Some(expanded)));
        }
    }
    if let Ok(b64) = std::env::var("APPLEDEV_PRIVATE_KEY_B64") {
        if !b64.trim().is_empty() {
            let bytes = base64::engine::general_purpose::STANDARD
                .decode(b64.trim())
                .map_err(|e| AppError::Auth {
                    message: format!("invalid base64 in APPLEDEV_PRIVATE_KEY_B64: {e}"),
                    hint: None,
                })?;
            let pem = String::from_utf8(bytes).map_err(|e| AppError::Auth {
                message: format!("APPLEDEV_PRIVATE_KEY_B64 is not valid UTF-8 PEM: {e}"),
                hint: None,
            })?;
            return Ok((pem, None));
        }
    }
    if let Ok(raw) = std::env::var("APPLEDEV_PRIVATE_KEY") {
        if !raw.trim().is_empty() {
            return Ok((raw.replace("\\n", "\n"), None));
        }
    }
    // Check Apple standard key discovery directories
    if let Some(found) = find_standard_auth_key(key_id) {
        let pem = fs::read_to_string(&found).map_err(|e| AppError::Auth {
            message: format!("failed to read private key at {}: {e}", found.display()),
            hint: None,
        })?;
        return Ok((pem, Some(found)));
    }
    Err(AppError::Auth {
        message: "APPLEDEV_KEY_ID is set, but no private key was provided".into(),
        hint: Some(
            "Set APPLEDEV_PRIVATE_KEY_PATH, APPLEDEV_PRIVATE_KEY_B64, or place AuthKey_<KEY_ID>.p8 in ~/.appstoreconnect/private_keys/.".into(),
        ),
    })
}

fn load_profile_pem(profile: &ProfileConfig) -> Result<(String, Option<PathBuf>)> {
    if let Some(ref path) = profile.private_key_path {
        let expanded = expand_tilde(path);
        let pem = fs::read_to_string(&expanded).map_err(|e| AppError::Auth {
            message: format!("failed to read private key at {}: {e}", expanded.display()),
            hint: Some("Ensure the .p8 file exists or re-run `appledev auth login`.".into()),
        })?;
        return Ok((pem, Some(expanded)));
    }
    if let Some(ref b64) = profile.private_key_b64 {
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(b64.trim())
            .map_err(|e| AppError::Auth {
                message: format!("invalid base64 private key in profile: {e}"),
                hint: None,
            })?;
        let pem = String::from_utf8(bytes).map_err(|e| AppError::Auth {
            message: format!("profile private key is not UTF-8 PEM: {e}"),
            hint: None,
        })?;
        return Ok((pem, None));
    }
    if let Some(found) = find_standard_auth_key(&profile.key_id) {
        let pem = fs::read_to_string(&found)?;
        return Ok((pem, Some(found)));
    }
    Err(AppError::Auth {
        message: format!("no private key configured for key_id '{}'", profile.key_id),
        hint: None,
    })
}

pub fn find_standard_auth_key(key_id: &str) -> Option<PathBuf> {
    let filename = format!("AuthKey_{key_id}.p8");
    let mut candidates = Vec::new();
    if let Some(home) = dirs::home_dir() {
        candidates.push(home.join(".appstoreconnect/private_keys").join(&filename));
        candidates.push(home.join(".private_keys").join(&filename));
        candidates.push(home.join("private_keys").join(&filename));
    }
    candidates.push(keys_dir().join(&filename));
    candidates.into_iter().find(|p| p.exists())
}

pub fn expand_tilde(path: &str) -> PathBuf {
    if let Some(rest) = path.strip_prefix("~/") {
        if let Some(home) = dirs::home_dir() {
            return home.join(rest);
        }
    }
    Path::new(path).to_path_buf()
}
