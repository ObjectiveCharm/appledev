use crate::cli::{BundleIdsAction, CapabilitiesAction};
use crate::commands::AppContext;
use crate::error::{AppError, Result};
use serde_json::{json, Map, Value};

pub async fn run(ctx: &AppContext, action: BundleIdsAction) -> Result<()> {
    match action {
        BundleIdsAction::List {
            identifier,
            platform,
            name,
            list,
        } => {
            let mut q = list.to_query();
            if let Some(i) = identifier {
                q.push(("filter[identifier]".into(), i));
            }
            if let Some(p) = platform {
                q.push(("filter[platform]".into(), p));
            }
            if let Some(n) = name {
                q.push(("filter[name]".into(), n));
            }
            let val = ctx
                .client
                .get_paginated("/v1/bundleIds", &q, list.all, list.max_pages)
                .await?;
            ctx.emit(val)
        }
        BundleIdsAction::Get { id, include } => {
            let mut q = Vec::new();
            if let Some(inc) = include {
                q.push(("include".into(), inc));
            }
            let val = ctx.client.get(&format!("/v1/bundleIds/{id}"), &q).await?;
            ctx.emit(val)
        }
        BundleIdsAction::Create {
            identifier,
            name,
            platform,
            seed_id,
        } => {
            let mut attrs = Map::new();
            attrs.insert("identifier".into(), json!(identifier));
            attrs.insert("name".into(), json!(name));
            attrs.insert("platform".into(), json!(platform));
            if let Some(s) = seed_id {
                attrs.insert("seedId".into(), json!(s));
            }
            let payload = json!({
                "data": {
                    "type": "bundleIds",
                    "attributes": Value::Object(attrs)
                }
            });
            let val = ctx.client.post("/v1/bundleIds", payload).await?;
            ctx.emit(val)
        }
        BundleIdsAction::Update { id, name } => {
            let payload = json!({
                "data": {
                    "type": "bundleIds",
                    "id": id,
                    "attributes": { "name": name }
                }
            });
            let val = ctx.client.patch(&format!("/v1/bundleIds/{id}"), payload).await?;
            ctx.emit(val)
        }
        BundleIdsAction::Delete { id } => {
            ctx.require_confirmation(&format!("delete bundle ID {id}"))?;
            let val = ctx.client.delete(&format!("/v1/bundleIds/{id}")).await?;
            ctx.emit(val)
        }
        BundleIdsAction::Capabilities { action } => match action {
            CapabilitiesAction::List {
                bundle_id_resource,
                list,
            } => {
                let q = list.to_query();
                let val = ctx
                    .client
                    .get_paginated(
                        &format!("/v1/bundleIds/{bundle_id_resource}/bundleIdCapabilities"),
                        &q,
                        list.all,
                        list.max_pages,
                    )
                    .await?;
                ctx.emit(val)
            }
            CapabilitiesAction::Enable {
                bundle_id_resource,
                capability_type,
                settings_json,
            } => {
                let mut attrs = Map::new();
                attrs.insert("capabilityType".into(), json!(capability_type));
                if let Some(s) = settings_json {
                    let parsed: Value = serde_json::from_str(&s)
                        .map_err(|e| AppError::Usage(format!("invalid --settings-json: {e}")))?;
                    attrs.insert("settings".into(), parsed);
                }
                let payload = json!({
                    "data": {
                        "type": "bundleIdCapabilities",
                        "attributes": Value::Object(attrs),
                        "relationships": {
                            "bundleId": {
                                "data": { "type": "bundleIds", "id": bundle_id_resource }
                            }
                        }
                    }
                });
                let val = ctx.client.post("/v1/bundleIdCapabilities", payload).await?;
                ctx.emit(val)
            }
            CapabilitiesAction::Disable { capability_id } => {
                ctx.require_confirmation(&format!("disable capability {capability_id}"))?;
                let val = ctx
                    .client
                    .delete(&format!("/v1/bundleIdCapabilities/{capability_id}"))
                    .await?;
                ctx.emit(val)
            }
        },
    }
}
