use crate::cli::NotaryAction;
use crate::client::DEFAULT_NOTARY_BASE_URL;
use crate::commands::AppContext;
use crate::error::{AppError, Result};
use serde_json::{json, Value};
use std::path::Path;
use std::time::{Duration, Instant};
use tokio::process::Command;

pub async fn run(ctx: &AppContext, action: NotaryAction) -> Result<()> {
    let notary = ctx.client.with_base_url(DEFAULT_NOTARY_BASE_URL);
    match action {
        NotaryAction::List => {
            let val = notary.get("/submissions", &[]).await?;
            ctx.emit(val)
        }
        NotaryAction::Status { submission_id } => {
            let val = notary
                .get(&format!("/submissions/{submission_id}"), &[])
                .await?;
            ctx.emit(val)
        }
        NotaryAction::Log { submission_id } => {
            let val = notary
                .get(&format!("/submissions/{submission_id}/logs"), &[])
                .await?;
            // Notary returns `{ data: { attributes: { developerLogUrl: "..." } } }`.
            // Automatically fetch the signed S3 log JSON if present so agents get the actual log in one call!
            if let Some(log_url) = val
                .get("data")
                .and_then(|d| d.get("attributes"))
                .and_then(|a| a.get("developerLogUrl"))
                .and_then(|u| u.as_str())
            {
                let resp = reqwest::get(log_url).await?;
                if resp.status().is_success() {
                    let text = resp.text().await?;
                    let log_json: Value =
                        serde_json::from_str(&text).unwrap_or_else(|_| json!({ "raw": text }));
                    return ctx.emit(json!({
                        "submission_id": submission_id,
                        "developer_log_url": log_url,
                        "log": log_json
                    }));
                }
            }
            ctx.emit(val)
        }
        NotaryAction::Wait {
            submission_id,
            interval_secs,
            timeout_secs,
        } => {
            let start = Instant::now();
            let timeout = Duration::from_secs(timeout_secs);
            let interval = Duration::from_secs(interval_secs.max(2));
            loop {
                let val = notary
                    .get(&format!("/submissions/{submission_id}"), &[])
                    .await?;
                let status = val
                    .get("data")
                    .and_then(|d| d.get("attributes"))
                    .and_then(|a| a.get("status"))
                    .and_then(|s| s.as_str())
                    .unwrap_or("In Progress");
                if status == "Accepted" || status == "Invalid" || status == "Rejected" {
                    return ctx.emit(val);
                }
                if start.elapsed() >= timeout {
                    return Err(AppError::Other(format!(
                        "timed out waiting for notary submission {submission_id} (last status: {status})"
                    )));
                }
                tokio::time::sleep(interval).await;
            }
        }
        NotaryAction::Submit { file, wait } => {
            if !Path::new(&file).exists() {
                return Err(AppError::NotFound(format!("file not found: {file}")));
            }
            let issuer = ctx.creds.issuer_id.as_deref().ok_or_else(|| AppError::Auth {
                message: "xcrun notarytool requires a Team API Key with --issuer-id".into(),
                hint: None,
            })?;
            let key_path = std::env::temp_dir().join(format!(
                "appledev-notary-{}-{}.p8",
                std::process::id(),
                ctx.creds.key_id
            ));
            std::fs::write(&key_path, &ctx.creds.private_key_pem)?;
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let _ = std::fs::set_permissions(&key_path, std::fs::Permissions::from_mode(0o600));
            }
            let mut args = vec![
                "notarytool".to_string(),
                "submit".to_string(),
                file.clone(),
                "--key".to_string(),
                key_path.to_string_lossy().into_owned(),
                "--key-id".to_string(),
                ctx.creds.key_id.clone(),
                "--issuer".to_string(),
                issuer.to_string(),
                "--output-format".to_string(),
                "json".to_string(),
            ];
            if wait {
                args.push("--wait".to_string());
            }
            if ctx.client.is_dry_run() {
                let _ = std::fs::remove_file(&key_path);
                return ctx.emit(json!({ "dry_run": true, "command": "xcrun", "args": args }));
            }
            let out = Command::new("xcrun").args(&args).output().await;
            let _ = std::fs::remove_file(&key_path);
            let out = out?;
            let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
            let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
            if !out.status.success() {
                return Err(AppError::ExternalTool(format!(
                    "xcrun notarytool failed: {}",
                    if !stdout.is_empty() { stdout } else { stderr }
                )));
            }
            let parsed: Value = serde_json::from_str(&stdout)
                .unwrap_or_else(|_| json!({ "ok": true, "stdout": stdout, "stderr": stderr }));
            ctx.emit(parsed)
        }
    }
}
