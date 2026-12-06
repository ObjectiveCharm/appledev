use crate::cli::DevicesAction;
use crate::commands::AppContext;
use crate::error::{AppError, Result};
use serde_json::{json, Map, Value};

pub async fn run(ctx: &AppContext, action: DevicesAction) -> Result<()> {
    match action {
        DevicesAction::List {
            platform,
            status,
            udid,
            name,
            list,
        } => {
            let mut q = list.to_query();
            if let Some(p) = platform {
                q.push(("filter[platform]".into(), p));
            }
            if let Some(s) = status {
                q.push(("filter[status]".into(), s));
            }
            if let Some(u) = udid {
                q.push(("filter[udid]".into(), u));
            }
            if let Some(n) = name {
                q.push(("filter[name]".into(), n));
            }
            let val = ctx
                .client
                .get_paginated("/v1/devices", &q, list.all, list.max_pages)
                .await?;
            ctx.emit(val)
        }
        DevicesAction::Get { id } => {
            let val = ctx.client.get(&format!("/v1/devices/{id}"), &[]).await?;
            ctx.emit(val)
        }
        DevicesAction::Register {
            name,
            udid,
            platform,
        } => {
            let payload = json!({
                "data": {
                    "type": "devices",
                    "attributes": {
                        "name": name,
                        "platform": platform,
                        "udid": udid
                    }
                }
            });
            let val = ctx.client.post("/v1/devices", payload).await?;
            ctx.emit(val)
        }
        DevicesAction::Update { id, name, status } => {
            let mut attrs = Map::new();
            if let Some(n) = name {
                attrs.insert("name".into(), json!(n));
            }
            if let Some(s) = status {
                attrs.insert("status".into(), json!(s));
            }
            if attrs.is_empty() {
                return Err(AppError::Usage("specify --name and/or --status".into()));
            }
            let payload = json!({
                "data": {
                    "type": "devices",
                    "id": id,
                    "attributes": Value::Object(attrs)
                }
            });
            let val = ctx.client.patch(&format!("/v1/devices/{id}"), payload).await?;
            ctx.emit(val)
        }
    }
}
