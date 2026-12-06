use serde::Serialize;
use std::process::ExitCode;
use thiserror::Error;

/// Deterministic exit codes so AI agents can branch reliably without scraping text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum AppExitCode {
    Success = 0,
    General = 1,
    Usage = 2,
    Auth = 3,
    NotFound = 4,
    ConflictOrValidation = 5,
    RateLimitOrTransient = 6,
}

impl From<AppExitCode> for ExitCode {
    fn from(code: AppExitCode) -> Self {
        ExitCode::from(code as u8)
    }
}

#[derive(Debug, Clone, Serialize, serde::Deserialize)]
pub struct AppleApiErrorItem {
    #[serde(default)]
    pub id: Option<String>,
    #[serde(default)]
    pub status: Option<String>,
    #[serde(default)]
    pub code: Option<String>,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub detail: Option<String>,
    #[serde(default)]
    pub source: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Serialize)]
pub struct StructuredError {
    pub code: &'static str,
    pub exit_code: u8,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub http_status: Option<u16>,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hint: Option<String>,
    pub retryable: bool,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub apple_errors: Vec<AppleApiErrorItem>,
}

#[derive(Debug, Error)]
pub enum AppError {
    #[error("authentication error: {message}")]
    Auth {
        message: String,
        hint: Option<String>,
    },

    #[error("invalid argument: {0}")]
    Usage(String),

    #[error("not found: {0}")]
    NotFound(String),

    #[error("apple API error (HTTP {status}): {message}")]
    AppleApi {
        status: u16,
        message: String,
        errors: Vec<AppleApiErrorItem>,
        retryable: bool,
    },

    #[error("network error: {0}")]
    Network(#[from] reqwest::Error),

    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),

    #[error("external tool error: {0}")]
    ExternalTool(String),

    #[error("{0}")]
    Other(String),
}

impl AppError {
    pub fn exit_code(&self) -> AppExitCode {
        match self {
            Self::Auth { .. } => AppExitCode::Auth,
            Self::Usage(_) => AppExitCode::Usage,
            Self::NotFound(_) => AppExitCode::NotFound,
            Self::AppleApi { status, .. } => match *status {
                401 | 403 => AppExitCode::Auth,
                404 => AppExitCode::NotFound,
                409 | 422 => AppExitCode::ConflictOrValidation,
                429 | 500..=599 => AppExitCode::RateLimitOrTransient,
                _ => AppExitCode::General,
            },
            Self::Network(_) => AppExitCode::RateLimitOrTransient,
            Self::Io(_) | Self::Json(_) | Self::ExternalTool(_) | Self::Other(_) => {
                AppExitCode::General
            }
        }
    }

    pub fn to_structured(&self) -> StructuredError {
        let exit = self.exit_code();
        match self {
            Self::Auth { message, hint } => StructuredError {
                code: "auth_error",
                exit_code: exit as u8,
                http_status: None,
                message: message.clone(),
                hint: hint.clone().or_else(|| {
                    Some("Run `appledev auth login` or set APPLEDEV_KEY_ID, APPLEDEV_ISSUER_ID, and APPLEDEV_PRIVATE_KEY_PATH.".into())
                }),
                retryable: false,
                apple_errors: vec![],
            },
            Self::Usage(msg) => StructuredError {
                code: "usage_error",
                exit_code: exit as u8,
                http_status: None,
                message: msg.clone(),
                hint: Some("Run `appledev schema` or `--help` to inspect required flags.".into()),
                retryable: false,
                apple_errors: vec![],
            },
            Self::NotFound(msg) => StructuredError {
                code: "not_found",
                exit_code: exit as u8,
                http_status: Some(404),
                message: msg.clone(),
                hint: None,
                retryable: false,
                apple_errors: vec![],
            },
            Self::AppleApi {
                status,
                message,
                errors,
                retryable,
            } => {
                let (code, hint) = match *status {
                    401 => (
                        "unauthorized",
                        Some("Verify Key ID, Issuer ID, .p8 key match, and system clock. Run `appledev auth status --verify`.".into()),
                    ),
                    403 => (
                        "forbidden",
                        Some("API key role lacks permission for this endpoint. Check key roles in App Store Connect > Users and Access > Integrations.".into()),
                    ),
                    404 => ("not_found", None),
                    409 => (
                        "conflict",
                        Some("Resource state conflict or duplicate identifier. Inspect existing state before retrying.".into()),
                    ),
                    422 => ("validation_error", None),
                    429 => (
                        "rate_limited",
                        Some("Apple API rate limit exceeded. Wait and retry.".into()),
                    ),
                    500..=599 => ("server_error", Some("Apple API transient server error; safe to retry.".into())),
                    _ => ("apple_api_error", None),
                };
                StructuredError {
                    code,
                    exit_code: exit as u8,
                    http_status: Some(*status),
                    message: message.clone(),
                    hint,
                    retryable: *retryable,
                    apple_errors: errors.clone(),
                }
            }
            Self::Network(e) => StructuredError {
                code: "network_error",
                exit_code: exit as u8,
                http_status: e.status().map(|s| s.as_u16()),
                message: e.to_string(),
                hint: Some("Check network connectivity to api.appstoreconnect.apple.com.".into()),
                retryable: true,
                apple_errors: vec![],
            },
            Self::Io(e) => StructuredError {
                code: "io_error",
                exit_code: exit as u8,
                http_status: None,
                message: e.to_string(),
                hint: None,
                retryable: false,
                apple_errors: vec![],
            },
            Self::Json(e) => StructuredError {
                code: "json_error",
                exit_code: exit as u8,
                http_status: None,
                message: e.to_string(),
                hint: None,
                retryable: false,
                apple_errors: vec![],
            },
            Self::ExternalTool(msg) => StructuredError {
                code: "external_tool_error",
                exit_code: exit as u8,
                http_status: None,
                message: msg.clone(),
                hint: None,
                retryable: false,
                apple_errors: vec![],
            },
            Self::Other(msg) => StructuredError {
                code: "error",
                exit_code: exit as u8,
                http_status: None,
                message: msg.clone(),
                hint: None,
                retryable: false,
                apple_errors: vec![],
            },
        }
    }
}

pub type Result<T> = std::result::Result<T, AppError>;
