use crate::cli::DiagnosticsAction;
use crate::commands::AppContext;
use crate::error::{AppError, Result};

pub async fn run(ctx: &AppContext, action: DiagnosticsAction) -> Result<()> {
    match action {
        DiagnosticsAction::Signatures {
            build,
            app,
            diagnostic_type,
            list,
        } => {
            let build_id = match (build, app) {
                (Some(b), _) => b,
                (None, Some(a)) => {
                    let app_id = ctx.resolve_app_id(&a).await?;
                    let resp = ctx
                        .client
                        .get(
                            "/v1/builds",
                            &[
                                ("filter[app]".into(), app_id),
                                ("sort".into(), "-uploadedDate".into()),
                                ("limit".into(), "1".into()),
                            ],
                        )
                        .await?;
                    resp.get("data")
                        .and_then(|d| d.as_array())
                        .and_then(|arr| arr.first())
                        .and_then(|item| item.get("id"))
                        .and_then(|v| v.as_str())
                        .map(String::from)
                        .ok_or_else(|| AppError::NotFound(format!("no builds found for app '{a}'")))?
                }
                (None, None) => {
                    return Err(AppError::Usage(
                        "pass --build <BUILD_ID> or --app <APP_ID|BUNDLE_ID>".into(),
                    ))
                }
            };

            let mut q = list.to_query();
            if let Some(dt) = diagnostic_type {
                q.push(("filter[diagnosticType]".into(), dt));
            }
            let val = ctx
                .client
                .get_paginated(
                    &format!("/v1/builds/{build_id}/diagnosticSignatures"),
                    &q,
                    list.all,
                    list.max_pages,
                )
                .await?;
            ctx.emit(val)
        }

        DiagnosticsAction::Logs {
            signature_id,
            limit,
        } => {
            let mut q = Vec::new();
            if let Some(l) = limit {
                q.push(("limit".into(), l.to_string()));
            }
            // Apple returns `application/vnd.apple.diagnostic-logs+json` (or JSON)
            let (bytes, _) = ctx
                .client
                .get_bytes(
                    &format!("/v1/diagnosticSignatures/{signature_id}/logs"),
                    &q,
                    "application/vnd.apple.diagnostic-logs+json, application/json",
                )
                .await?;
            let text = crate::client::AppleClient::maybe_gunzip_to_string(&bytes)?;
            let parsed: serde_json::Value = serde_json::from_str(&text)
                .unwrap_or_else(|_| serde_json::json!({ "raw": text }));
            ctx.emit(parsed)
        }

        DiagnosticsAction::Metrics {
            app,
            build,
            metric_type,
            platform,
            device_type,
        } => {
            let path = match (build, app) {
                (Some(b), _) => format!("/v1/builds/{b}/perfPowerMetrics"),
                (None, Some(a)) => {
                    let app_id = ctx.resolve_app_id(&a).await?;
                    format!("/v1/apps/{app_id}/perfPowerMetrics")
                }
                (None, None) => {
                    return Err(AppError::Usage(
                        "pass --app <APP_ID|BUNDLE_ID> or --build <BUILD_ID>".into(),
                    ))
                }
            };
            let mut q = Vec::new();
            if let Some(mt) = metric_type {
                q.push(("filter[metricType]".into(), mt));
            }
            if let Some(p) = platform {
                q.push(("filter[platform]".into(), p));
            }
            if let Some(dt) = device_type {
                q.push(("filter[deviceType]".into(), dt));
            }
            let (bytes, _) = ctx
                .client
                .get_bytes(
                    &path,
                    &q,
                    "application/vnd.apple.xcode-metrics+json, application/json",
                )
                .await?;
            let text = crate::client::AppleClient::maybe_gunzip_to_string(&bytes)?;
            let parsed: serde_json::Value = serde_json::from_str(&text)
                .unwrap_or_else(|_| serde_json::json!({ "raw": text }));
            ctx.emit(parsed)
        }
    }
}
