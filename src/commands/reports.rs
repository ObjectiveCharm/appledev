use crate::cli::{AnalyticsAction, ReportsAction};
use crate::client::AppleClient;
use crate::commands::AppContext;
use crate::error::{AppError, Result};
use crate::output::parse_tsv_to_json;
use serde_json::json;
use std::fs;

pub async fn run(ctx: &AppContext, action: ReportsAction) -> Result<()> {
    match action {
        ReportsAction::Sales {
            vendor_number,
            report_type,
            report_sub_type,
            frequency,
            report_date,
            version,
            out,
        } => {
            let vendor = vendor_number
                .or_else(|| ctx.creds.vendor_number.clone())
                .ok_or_else(|| {
                    AppError::Usage(
                        "--vendor-number is required (or set APPLEDEV_VENDOR_NUMBER / profile vendor_number)"
                            .into(),
                    )
                })?;
            let mut q = vec![
                ("filter[vendorNumber]".into(), vendor),
                ("filter[reportType]".into(), report_type),
                ("filter[reportSubType]".into(), report_sub_type),
                ("filter[frequency]".into(), frequency),
                ("filter[reportDate]".into(), report_date),
            ];
            if let Some(v) = version {
                q.push(("filter[version]".into(), v));
            }
            let (bytes, _) = ctx
                .client
                .get_bytes("/v1/salesReports", &q, "application/a-gzip")
                .await?;
            let tsv = AppleClient::maybe_gunzip_to_string(&bytes)?;
            if let Some(path) = out {
                fs::write(&path, &tsv)?;
                return ctx.emit(json!({
                    "saved_to": path,
                    "bytes": tsv.len()
                }));
            }
            let rows = parse_tsv_to_json(&tsv);
            let count = rows.as_array().map(|a| a.len()).unwrap_or(0);
            ctx.emit(json!({ "count": count, "data": rows }))
        }

        ReportsAction::Finance {
            vendor_number,
            region_code,
            report_type,
            report_date,
            out,
        } => {
            let vendor = vendor_number
                .or_else(|| ctx.creds.vendor_number.clone())
                .ok_or_else(|| {
                    AppError::Usage(
                        "--vendor-number is required (or set APPLEDEV_VENDOR_NUMBER / profile vendor_number)"
                            .into(),
                    )
                })?;
            let q = vec![
                ("filter[vendorNumber]".into(), vendor),
                ("filter[regionCode]".into(), region_code),
                ("filter[reportType]".into(), report_type),
                ("filter[reportDate]".into(), report_date),
            ];
            let (bytes, _) = ctx
                .client
                .get_bytes("/v1/financeReports", &q, "application/a-gzip")
                .await?;
            let tsv = AppleClient::maybe_gunzip_to_string(&bytes)?;
            if let Some(path) = out {
                fs::write(&path, &tsv)?;
                return ctx.emit(json!({
                    "saved_to": path,
                    "bytes": tsv.len()
                }));
            }
            let rows = parse_tsv_to_json(&tsv);
            let count = rows.as_array().map(|a| a.len()).unwrap_or(0);
            ctx.emit(json!({ "count": count, "data": rows }))
        }

        ReportsAction::Analytics { action } => match action {
            AnalyticsAction::ListRequests { app, list } => {
                let app_id = ctx.resolve_app_id(&app).await?;
                let q = list.to_query();
                let val = ctx
                    .client
                    .get_paginated(
                        &format!("/v1/apps/{app_id}/analyticsReportRequests"),
                        &q,
                        list.all,
                        list.max_pages,
                    )
                    .await?;
                ctx.emit(val)
            }
            AnalyticsAction::CreateRequest { app, access_type } => {
                let app_id = ctx.resolve_app_id(&app).await?;
                let payload = json!({
                    "data": {
                        "type": "analyticsReportRequests",
                        "attributes": { "accessType": access_type },
                        "relationships": {
                            "app": { "data": { "type": "apps", "id": app_id } }
                        }
                    }
                });
                let val = ctx
                    .client
                    .post("/v1/analyticsReportRequests", payload)
                    .await?;
                ctx.emit(val)
            }
            AnalyticsAction::Reports { request_id, list } => {
                let q = list.to_query();
                let val = ctx
                    .client
                    .get_paginated(
                        &format!("/v1/analyticsReportRequests/{request_id}/reports"),
                        &q,
                        list.all,
                        list.max_pages,
                    )
                    .await?;
                ctx.emit(val)
            }
            AnalyticsAction::Instances { report_id, list } => {
                let q = list.to_query();
                let val = ctx
                    .client
                    .get_paginated(
                        &format!("/v1/analyticsReports/{report_id}/instances"),
                        &q,
                        list.all,
                        list.max_pages,
                    )
                    .await?;
                ctx.emit(val)
            }
            AnalyticsAction::Segments { instance_id, list } => {
                let q = list.to_query();
                let val = ctx
                    .client
                    .get_paginated(
                        &format!("/v1/analyticsReportInstances/{instance_id}/segments"),
                        &q,
                        list.all,
                        list.max_pages,
                    )
                    .await?;
                ctx.emit(val)
            }
        },
    }
}
