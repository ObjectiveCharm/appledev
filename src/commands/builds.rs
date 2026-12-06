use crate::cli::BuildsAction;
use crate::commands::AppContext;
use crate::error::{AppError, Result};
use serde_json::{json, Map, Value};
use std::path::Path;
use std::time::{Duration, Instant};
use tokio::process::Command;

pub async fn run(ctx: &AppContext, action: BuildsAction) -> Result<()> {
    match action {
        BuildsAction::List {
            app,
            version,
            processing_state,
            expired,
            list,
        } => {
            let mut q = list.to_query();
            if let Some(a) = app {
                let app_id = ctx.resolve_app_id(&a).await?;
                q.push(("filter[app]".into(), app_id));
            }
            if let Some(v) = version {
                q.push(("filter[version]".into(), v));
            }
            if let Some(s) = processing_state {
                q.push(("filter[processingState]".into(), s));
            }
            if let Some(e) = expired {
                q.push(("filter[expired]".into(), e.to_string()));
            }
            let val = ctx
                .client
                .get_paginated("/v1/builds", &q, list.all, list.max_pages)
                .await?;
            ctx.emit(val)
        }

        BuildsAction::Get { id, include } => {
            let mut q = Vec::new();
            if let Some(inc) = include {
                q.push(("include".into(), inc));
            }
            let val = ctx.client.get(&format!("/v1/builds/{id}"), &q).await?;
            ctx.emit(val)
        }

        BuildsAction::Update {
            id,
            expired,
            uses_non_exempt_encryption,
        } => {
            let mut attrs = Map::new();
            if let Some(e) = expired {
                attrs.insert("expired".into(), json!(e));
            }
            if let Some(enc) = uses_non_exempt_encryption {
                attrs.insert("usesNonExemptEncryption".into(), json!(enc));
            }
            if attrs.is_empty() {
                return Err(AppError::Usage("specify --expired and/or --uses-non-exempt-encryption".into()));
            }
            let payload = json!({
                "data": {
                    "type": "builds",
                    "id": id,
                    "attributes": Value::Object(attrs)
                }
            });
            let val = ctx.client.patch(&format!("/v1/builds/{id}"), payload).await?;
            ctx.emit(val)
        }

        BuildsAction::Wait {
            id,
            interval_secs,
            timeout_secs,
        } => {
            let start = Instant::now();
            let timeout = Duration::from_secs(timeout_secs);
            let interval = Duration::from_secs(interval_secs.max(2));
            loop {
                let val = ctx.client.get(&format!("/v1/builds/{id}"), &[]).await?;
                let state = val
                    .get("data")
                    .and_then(|d| d.get("attributes"))
                    .and_then(|a| a.get("processingState"))
                    .and_then(|s| s.as_str())
                    .unwrap_or("UNKNOWN");
                if state == "VALID" || state == "FAILED" || state == "INVALID" {
                    return ctx.emit(val);
                }
                if start.elapsed() >= timeout {
                    return Err(AppError::Other(format!(
                        "timed out waiting for build {id} after {timeout_secs}s (last state: {state})"
                    )));
                }
                tokio::time::sleep(interval).await;
            }
        }

        BuildsAction::Upload {
            file,
            platform,
            validate_only,
        } => {
            let file_path = Path::new(&file);
            if !file_path.exists() {
                return Err(AppError::NotFound(format!("file not found: {file}")));
            }
            let issuer = ctx.creds.issuer_id.as_deref().ok_or_else(|| AppError::Auth {
                message: "xcrun altool requires a Team API Key with --issuer-id".into(),
                hint: None,
            })?;

            // Stage key in a temporary directory named AuthKey_<KEY_ID>.p8 so altool finds it cleanly
            let temp_dir = std::env::temp_dir().join(format!("appledev-key-{}", std::process::id()));
            std::fs::create_dir_all(&temp_dir)?;
            let key_file = temp_dir.join(format!("AuthKey_{}.p8", ctx.creds.key_id));
            std::fs::write(&key_file, &ctx.creds.private_key_pem)?;
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let _ = std::fs::set_permissions(&key_file, std::fs::Permissions::from_mode(0o600));
            }

            let action_flag = if validate_only {
                "--validate-app"
            } else {
                "--upload-app"
            };
            let args = vec![
                "altool".to_string(),
                action_flag.to_string(),
                "-f".to_string(),
                file.clone(),
                "-t".to_string(),
                platform.clone(),
                "--apiKey".to_string(),
                ctx.creds.key_id.clone(),
                "--apiIssuer".to_string(),
                issuer.to_string(),
                "--output-format".to_string(),
                "json".to_string(),
            ];

            if ctx.client.is_dry_run() {
                let _ = std::fs::remove_dir_all(&temp_dir);
                return ctx.emit(json!({
                    "dry_run": true,
                    "command": "xcrun",
                    "args": args
                }));
            }

            let output = Command::new("xcrun")
                .args(&args)
                .env("API_PRIVATE_KEYS_DIR", &temp_dir)
                .output()
                .await;
            let _ = std::fs::remove_dir_all(&temp_dir);
            let output = output?;

            let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
            let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
            if !output.status.success() {
                return Err(AppError::ExternalTool(format!(
                    "xcrun altool failed ({}): {}",
                    output.status,
                    if !stdout.is_empty() { stdout } else { stderr }
                )));
            }
            let parsed: Value = serde_json::from_str(&stdout).unwrap_or_else(|_| {
                json!({
                    "ok": true,
                    "stdout": stdout,
                    "stderr": stderr
                })
            });
            ctx.emit(parsed)
        }

        BuildsAction::BetaDetail { id } => {
            let val = ctx
                .client
                .get(&format!("/v1/builds/{id}/buildBetaDetail"), &[])
                .await?;
            ctx.emit(val)
        }

        BuildsAction::PreReleaseVersions { app, list } => {
            let mut q = list.to_query();
            if let Some(a) = app {
                let app_id = ctx.resolve_app_id(&a).await?;
                q.push(("filter[app]".into(), app_id));
            }
            let val = ctx
                .client
                .get_paginated("/v1/preReleaseVersions", &q, list.all, list.max_pages)
                .await?;
            ctx.emit(val)
        }
    }
}
