use crate::cli::CertsAction;
use crate::commands::AppContext;
use crate::error::{AppError, Result};
use base64::Engine;
use serde_json::json;
use std::fs;
use tokio::process::Command;

pub async fn run(ctx: &AppContext, action: CertsAction) -> Result<()> {
    match action {
        CertsAction::List {
            cert_type,
            display_name,
            list,
        } => {
            let mut q = list.to_query();
            if let Some(t) = cert_type {
                q.push(("filter[certificateType]".into(), t));
            }
            if let Some(n) = display_name {
                q.push(("filter[displayName]".into(), n));
            }
            let val = ctx
                .client
                .get_paginated("/v1/certificates", &q, list.all, list.max_pages)
                .await?;
            ctx.emit(val)
        }

        CertsAction::Get { id } => {
            let val = ctx.client.get(&format!("/v1/certificates/{id}"), &[]).await?;
            ctx.emit(val)
        }

        CertsAction::Create {
            cert_type,
            csr,
            generate_key_out,
            common_name,
            out_cer,
        } => {
            let csr_content = if let Some(path) = csr {
                fs::read_to_string(&path)?
            } else if let Some(key_out) = generate_key_out {
                generate_rsa_csr(&key_out, &common_name).await?
            } else {
                return Err(AppError::Usage(
                    "pass --csr <path.csr> or --generate-key-out <private.key>".into(),
                ));
            };

            let payload = json!({
                "data": {
                    "type": "certificates",
                    "attributes": {
                        "certificateType": cert_type,
                        "csrContent": csr_content
                    }
                }
            });
            let val = ctx.client.post("/v1/certificates", payload).await?;
            if let Some(out_path) = out_cer {
                if !ctx.client.is_dry_run() {
                    if let Some(b64) = val
                        .get("data")
                        .and_then(|d| d.get("attributes"))
                        .and_then(|a| a.get("certificateContent"))
                        .and_then(|c| c.as_str())
                    {
                        let der = base64::engine::general_purpose::STANDARD
                            .decode(b64)
                            .map_err(|e| AppError::Other(format!("failed to decode certificateContent: {e}")))?;
                        fs::write(&out_path, der)?;
                    }
                }
            }
            ctx.emit(val)
        }

        CertsAction::Download { id, out, pem } => {
            let val = ctx.client.get(&format!("/v1/certificates/{id}"), &[]).await?;
            let b64 = val
                .get("data")
                .and_then(|d| d.get("attributes"))
                .and_then(|a| a.get("certificateContent"))
                .and_then(|c| c.as_str())
                .ok_or_else(|| AppError::Other("certificateContent missing in Apple response".into()))?;
            let bytes = if pem {
                let mut wrapped = String::from("-----BEGIN CERTIFICATE-----\n");
                for chunk in b64.as_bytes().chunks(64) {
                    wrapped.push_str(std::str::from_utf8(chunk).unwrap_or(""));
                    wrapped.push('\n');
                }
                wrapped.push_str("-----END CERTIFICATE-----\n");
                wrapped.into_bytes()
            } else {
                base64::engine::general_purpose::STANDARD
                    .decode(b64)
                    .map_err(|e| AppError::Other(format!("invalid base64 certificateContent: {e}")))?
            };
            fs::write(&out, &bytes)?;
            ctx.emit(json!({
                "id": id,
                "saved_to": out,
                "format": if pem { "pem" } else { "der" },
                "bytes": bytes.len()
            }))
        }

        CertsAction::Revoke { id } => {
            ctx.require_confirmation(&format!("revoke certificate {id}"))?;
            let val = ctx.client.delete(&format!("/v1/certificates/{id}")).await?;
            ctx.emit(val)
        }
    }
}

async fn generate_rsa_csr(key_out: &str, common_name: &str) -> Result<String> {
    let subj = format!("/CN={common_name}");
    let output = Command::new("openssl")
        .args([
            "req",
            "-new",
            "-newkey",
            "rsa:2048",
            "-nodes",
            "-keyout",
            key_out,
            "-subj",
            &subj,
        ])
        .output()
        .await?;
    if !output.status.success() {
        return Err(AppError::ExternalTool(format!(
            "openssl CSR generation failed: {}",
            String::from_utf8_lossy(&output.stderr)
        )));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(key_out, fs::Permissions::from_mode(0o600));
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}
