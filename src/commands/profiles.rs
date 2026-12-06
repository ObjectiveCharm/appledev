use crate::cli::ProfilesAction;
use crate::commands::AppContext;
use crate::error::{AppError, Result};
use base64::Engine;
use serde_json::{json, Map, Value};
use std::fs;
use std::path::PathBuf;

pub async fn run(ctx: &AppContext, action: ProfilesAction) -> Result<()> {
    match action {
        ProfilesAction::List {
            profile_type,
            state,
            name,
            list,
        } => {
            let mut q = list.to_query();
            if let Some(t) = profile_type {
                q.push(("filter[profileType]".into(), t));
            }
            if let Some(s) = state {
                q.push(("filter[profileState]".into(), s));
            }
            if let Some(n) = name {
                q.push(("filter[name]".into(), n));
            }
            let val = ctx
                .client
                .get_paginated("/v1/profiles", &q, list.all, list.max_pages)
                .await?;
            ctx.emit(val)
        }
        ProfilesAction::Get { id, include } => {
            let mut q = Vec::new();
            if let Some(inc) = include {
                q.push(("include".into(), inc));
            }
            let val = ctx.client.get(&format!("/v1/profiles/{id}"), &q).await?;
            ctx.emit(val)
        }
        ProfilesAction::Create {
            name,
            profile_type,
            bundle_id,
            cert_ids,
            device_ids,
            out,
        } => {
            let certs: Vec<Value> = cert_ids
                .iter()
                .map(|id| json!({ "type": "certificates", "id": id }))
                .collect();
            let mut rels = Map::new();
            rels.insert(
                "bundleId".into(),
                json!({ "data": { "type": "bundleIds", "id": bundle_id } }),
            );
            rels.insert("certificates".into(), json!({ "data": certs }));
            if !device_ids.is_empty() {
                let devices: Vec<Value> = device_ids
                    .iter()
                    .map(|id| json!({ "type": "devices", "id": id }))
                    .collect();
                rels.insert("devices".into(), json!({ "data": devices }));
            }
            let payload = json!({
                "data": {
                    "type": "profiles",
                    "attributes": {
                        "name": name,
                        "profileType": profile_type
                    },
                    "relationships": Value::Object(rels)
                }
            });
            let val = ctx.client.post("/v1/profiles", payload).await?;
            if let Some(out_path) = out {
                if !ctx.client.is_dry_run() {
                    if let Some(b64) = val
                        .get("data")
                        .and_then(|d| d.get("attributes"))
                        .and_then(|a| a.get("profileContent"))
                        .and_then(|c| c.as_str())
                    {
                        let bytes = base64::engine::general_purpose::STANDARD
                            .decode(b64)
                            .map_err(|e| AppError::Other(format!("invalid profileContent base64: {e}")))?;
                        fs::write(&out_path, bytes)?;
                    }
                }
            }
            ctx.emit(val)
        }
        ProfilesAction::Download {
            id,
            out,
            install_xcode,
        } => {
            let val = ctx.client.get(&format!("/v1/profiles/{id}"), &[]).await?;
            let attrs = val
                .get("data")
                .and_then(|d| d.get("attributes"))
                .ok_or_else(|| AppError::Other("missing profile attributes".into()))?;
            let b64 = attrs
                .get("profileContent")
                .and_then(|c| c.as_str())
                .ok_or_else(|| AppError::Other("profileContent missing in Apple response".into()))?;
            let uuid = attrs
                .get("uuid")
                .and_then(|u| u.as_str())
                .unwrap_or(&id);
            let bytes = base64::engine::general_purpose::STANDARD
                .decode(b64)
                .map_err(|e| AppError::Other(format!("invalid profileContent base64: {e}")))?;

            let target_path: PathBuf = if let Some(p) = out {
                PathBuf::from(p)
            } else if install_xcode {
                let home = dirs::home_dir()
                    .ok_or_else(|| AppError::Other("cannot locate home directory".into()))?;
                let dir = home.join("Library/Developer/Xcode/UserData/Provisioning Profiles");
                fs::create_dir_all(&dir)?;
                dir.join(format!("{uuid}.mobileprovision"))
            } else {
                PathBuf::from(format!("{uuid}.mobileprovision"))
            };
            fs::write(&target_path, &bytes)?;
            ctx.emit(json!({
                "id": id,
                "uuid": uuid,
                "saved_to": target_path,
                "bytes": bytes.len()
            }))
        }
        ProfilesAction::Delete { id } => {
            ctx.require_confirmation(&format!("delete provisioning profile {id}"))?;
            let val = ctx.client.delete(&format!("/v1/profiles/{id}")).await?;
            ctx.emit(val)
        }
    }
}
