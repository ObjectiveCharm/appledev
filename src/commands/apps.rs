use crate::cli::AppsAction;
use crate::commands::AppContext;
use crate::error::Result;

pub async fn run(ctx: &AppContext, action: AppsAction) -> Result<()> {
    match action {
        AppsAction::List {
            bundle_id,
            sku,
            name,
            list,
        } => {
            let mut q = list.to_query();
            if let Some(v) = bundle_id {
                q.push(("filter[bundleId]".into(), v));
            }
            if let Some(v) = sku {
                q.push(("filter[sku]".into(), v));
            }
            if let Some(v) = name {
                q.push(("filter[name]".into(), v));
            }
            let val = ctx
                .client
                .get_paginated("/v1/apps", &q, list.all, list.max_pages)
                .await?;
            ctx.emit(val)
        }
        AppsAction::Get { app, include } => {
            let app_id = ctx.resolve_app_id(&app).await?;
            let mut q = Vec::new();
            if let Some(inc) = include {
                q.push(("include".into(), inc));
            }
            let val = ctx.client.get(&format!("/v1/apps/{app_id}"), &q).await?;
            ctx.emit(val)
        }
        AppsAction::Versions {
            app,
            platform,
            state,
            list,
        } => {
            let app_id = ctx.resolve_app_id(&app).await?;
            let mut q = list.to_query();
            if let Some(p) = platform {
                q.push(("filter[platform]".into(), p));
            }
            if let Some(s) = state {
                q.push(("filter[appStoreState]".into(), s));
            }
            let val = ctx
                .client
                .get_paginated(
                    &format!("/v1/apps/{app_id}/appStoreVersions"),
                    &q,
                    list.all,
                    list.max_pages,
                )
                .await?;
            ctx.emit(val)
        }
        AppsAction::Builds {
            app,
            version,
            processing_state,
            list,
        } => {
            let app_id = ctx.resolve_app_id(&app).await?;
            let mut q = list.to_query();
            q.push(("filter[app]".into(), app_id));
            if let Some(v) = version {
                q.push(("filter[version]".into(), v));
            }
            if let Some(s) = processing_state {
                q.push(("filter[processingState]".into(), s));
            }
            let val = ctx
                .client
                .get_paginated("/v1/builds", &q, list.all, list.max_pages)
                .await?;
            ctx.emit(val)
        }
        AppsAction::Availability { app } => {
            let app_id = ctx.resolve_app_id(&app).await?;
            let val = ctx
                .client
                .get(&format!("/v2/appAvailabilities/{app_id}"), &[])
                .await?;
            ctx.emit(val)
        }
        AppsAction::Infos { app, list } => {
            let app_id = ctx.resolve_app_id(&app).await?;
            let q = list.to_query();
            let val = ctx
                .client
                .get_paginated(&format!("/v1/apps/{app_id}/appInfos"), &q, list.all, list.max_pages)
                .await?;
            ctx.emit(val)
        }
    }
}
