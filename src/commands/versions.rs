use crate::cli::{
    ReviewDetailAction, SubmissionsAction, VersionLocalizationsAction, VersionsAction,
};
use crate::commands::AppContext;
use crate::error::{AppError, Result};
use serde_json::{json, Map, Value};

pub async fn run(ctx: &AppContext, action: VersionsAction) -> Result<()> {
    match action {
        VersionsAction::List {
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

        VersionsAction::Get { id, include } => {
            let mut q = Vec::new();
            if let Some(inc) = include {
                q.push(("include".into(), inc));
            }
            let val = ctx
                .client
                .get(&format!("/v1/appStoreVersions/{id}"), &q)
                .await?;
            ctx.emit(val)
        }

        VersionsAction::Create {
            app,
            version,
            platform,
            release_type,
            copyright,
        } => {
            let app_id = ctx.resolve_app_id(&app).await?;
            let mut attrs = Map::new();
            attrs.insert("platform".into(), json!(platform));
            attrs.insert("versionString".into(), json!(version));
            attrs.insert("releaseType".into(), json!(release_type));
            if let Some(c) = copyright {
                attrs.insert("copyright".into(), json!(c));
            }
            let payload = json!({
                "data": {
                    "type": "appStoreVersions",
                    "attributes": Value::Object(attrs),
                    "relationships": {
                        "app": {
                            "data": { "type": "apps", "id": app_id }
                        }
                    }
                }
            });
            let val = ctx.client.post("/v1/appStoreVersions", payload).await?;
            ctx.emit(val)
        }

        VersionsAction::Update {
            id,
            version,
            copyright,
            release_type,
            earliest_release_date,
        } => {
            let mut attrs = Map::new();
            if let Some(v) = version {
                attrs.insert("versionString".into(), json!(v));
            }
            if let Some(c) = copyright {
                attrs.insert("copyright".into(), json!(c));
            }
            if let Some(r) = release_type {
                attrs.insert("releaseType".into(), json!(r));
            }
            if let Some(d) = earliest_release_date {
                attrs.insert("earliestReleaseDate".into(), json!(d));
            }
            if attrs.is_empty() {
                return Err(AppError::Usage("no update fields specified".into()));
            }
            let payload = json!({
                "data": {
                    "type": "appStoreVersions",
                    "id": id,
                    "attributes": Value::Object(attrs)
                }
            });
            let val = ctx
                .client
                .patch(&format!("/v1/appStoreVersions/{id}"), payload)
                .await?;
            ctx.emit(val)
        }

        VersionsAction::Delete { id } => {
            ctx.require_confirmation(&format!("delete version {id}"))?;
            let val = ctx
                .client
                .delete(&format!("/v1/appStoreVersions/{id}"))
                .await?;
            ctx.emit(val)
        }

        VersionsAction::AttachBuild {
            version_id,
            build_id,
        } => {
            let payload = json!({
                "data": {
                    "type": "builds",
                    "id": build_id
                }
            });
            let val = ctx
                .client
                .patch(
                    &format!("/v1/appStoreVersions/{version_id}/relationships/build"),
                    payload,
                )
                .await?;
            ctx.emit(val)
        }

        VersionsAction::Release { version_id } => {
            let payload = json!({
                "data": {
                    "type": "appStoreVersionReleaseRequests",
                    "relationships": {
                        "appStoreVersion": {
                            "data": { "type": "appStoreVersions", "id": version_id }
                        }
                    }
                }
            });
            let val = ctx
                .client
                .post("/v1/appStoreVersionReleaseRequests", payload)
                .await?;
            ctx.emit(val)
        }

        VersionsAction::Localizations { action } => run_localizations(ctx, action).await,
        VersionsAction::ReviewDetail { action } => run_review_detail(ctx, action).await,
        VersionsAction::Submissions { action } => run_submissions(ctx, action).await,
    }
}

async fn run_localizations(ctx: &AppContext, action: VersionLocalizationsAction) -> Result<()> {
    match action {
        VersionLocalizationsAction::List { version_id, list } => {
            let q = list.to_query();
            let val = ctx
                .client
                .get_paginated(
                    &format!("/v1/appStoreVersions/{version_id}/appStoreVersionLocalizations"),
                    &q,
                    list.all,
                    list.max_pages,
                )
                .await?;
            ctx.emit(val)
        }
        VersionLocalizationsAction::Create {
            version_id,
            locale,
            description,
            keywords,
            whats_new,
            promotional_text,
            support_url,
            marketing_url,
        } => {
            let mut attrs = Map::new();
            attrs.insert("locale".into(), json!(locale));
            insert_opt(&mut attrs, "description", description);
            insert_opt(&mut attrs, "keywords", keywords);
            insert_opt(&mut attrs, "whatsNew", whats_new);
            insert_opt(&mut attrs, "promotionalText", promotional_text);
            insert_opt(&mut attrs, "supportUrl", support_url);
            insert_opt(&mut attrs, "marketingUrl", marketing_url);
            let payload = json!({
                "data": {
                    "type": "appStoreVersionLocalizations",
                    "attributes": Value::Object(attrs),
                    "relationships": {
                        "appStoreVersion": {
                            "data": { "type": "appStoreVersions", "id": version_id }
                        }
                    }
                }
            });
            let val = ctx
                .client
                .post("/v1/appStoreVersionLocalizations", payload)
                .await?;
            ctx.emit(val)
        }
        VersionLocalizationsAction::Update {
            localization_id,
            description,
            keywords,
            whats_new,
            promotional_text,
            support_url,
            marketing_url,
        } => {
            let mut attrs = Map::new();
            insert_opt(&mut attrs, "description", description);
            insert_opt(&mut attrs, "keywords", keywords);
            insert_opt(&mut attrs, "whatsNew", whats_new);
            insert_opt(&mut attrs, "promotionalText", promotional_text);
            insert_opt(&mut attrs, "supportUrl", support_url);
            insert_opt(&mut attrs, "marketingUrl", marketing_url);
            if attrs.is_empty() {
                return Err(AppError::Usage("no localization fields specified".into()));
            }
            let payload = json!({
                "data": {
                    "type": "appStoreVersionLocalizations",
                    "id": localization_id,
                    "attributes": Value::Object(attrs)
                }
            });
            let val = ctx
                .client
                .patch(&format!("/v1/appStoreVersionLocalizations/{localization_id}"), payload)
                .await?;
            ctx.emit(val)
        }
    }
}

async fn run_review_detail(ctx: &AppContext, action: ReviewDetailAction) -> Result<()> {
    match action {
        ReviewDetailAction::Get { version_id } => {
            let val = ctx
                .client
                .get(
                    &format!("/v1/appStoreVersions/{version_id}/appStoreReviewDetail"),
                    &[],
                )
                .await?;
            ctx.emit(val)
        }
        ReviewDetailAction::Update {
            review_detail_id,
            contact_first_name,
            contact_last_name,
            contact_email,
            contact_phone,
            demo_account_name,
            demo_account_password,
            demo_account_required,
            notes,
        } => {
            let mut attrs = Map::new();
            insert_opt(&mut attrs, "contactFirstName", contact_first_name);
            insert_opt(&mut attrs, "contactLastName", contact_last_name);
            insert_opt(&mut attrs, "contactEmail", contact_email);
            insert_opt(&mut attrs, "contactPhone", contact_phone);
            insert_opt(&mut attrs, "demoAccountName", demo_account_name);
            insert_opt(&mut attrs, "demoAccountPassword", demo_account_password);
            if let Some(req) = demo_account_required {
                attrs.insert("demoAccountRequired".into(), json!(req));
            }
            insert_opt(&mut attrs, "notes", notes);
            let payload = json!({
                "data": {
                    "type": "appStoreReviewDetails",
                    "id": review_detail_id,
                    "attributes": Value::Object(attrs)
                }
            });
            let val = ctx
                .client
                .patch(&format!("/v1/appStoreReviewDetails/{review_detail_id}"), payload)
                .await?;
            ctx.emit(val)
        }
    }
}

async fn run_submissions(ctx: &AppContext, action: SubmissionsAction) -> Result<()> {
    match action {
        SubmissionsAction::List { app, list } => {
            let app_id = ctx.resolve_app_id(&app).await?;
            let q = list.to_query();
            let val = ctx
                .client
                .get_paginated(
                    &format!("/v1/apps/{app_id}/reviewSubmissions"),
                    &q,
                    list.all,
                    list.max_pages,
                )
                .await?;
            ctx.emit(val)
        }
        SubmissionsAction::SubmitVersion {
            app,
            version_id,
            platform,
        } => {
            let app_id = ctx.resolve_app_id(&app).await?;
            let create_sub = json!({
                "data": {
                    "type": "reviewSubmissions",
                    "attributes": { "platform": platform },
                    "relationships": {
                        "app": { "data": { "type": "apps", "id": app_id } }
                    }
                }
            });
            let created = ctx.client.post("/v1/reviewSubmissions", create_sub).await?;
            if ctx.client.is_dry_run() {
                return ctx.emit(json!({
                    "dry_run": true,
                    "steps": [
                        created,
                        { "method": "POST", "url": "/v1/reviewSubmissionItems", "version_id": version_id },
                        { "method": "PATCH", "url": "/v1/reviewSubmissions/<id>", "attributes": { "submitted": true } }
                    ]
                }));
            }
            let submission_id = created
                .get("data")
                .and_then(|d| d.get("id"))
                .and_then(|v| v.as_str())
                .ok_or_else(|| AppError::Other("missing reviewSubmission id in Apple response".into()))?
                .to_string();

            let add_item = json!({
                "data": {
                    "type": "reviewSubmissionItems",
                    "relationships": {
                        "reviewSubmission": { "data": { "type": "reviewSubmissions", "id": submission_id } },
                        "appStoreVersion": { "data": { "type": "appStoreVersions", "id": version_id } }
                    }
                }
            });
            let _ = ctx.client.post("/v1/reviewSubmissionItems", add_item).await?;

            let confirm = json!({
                "data": {
                    "type": "reviewSubmissions",
                    "id": submission_id,
                    "attributes": { "submitted": true }
                }
            });
            let submitted = ctx
                .client
                .patch(&format!("/v1/reviewSubmissions/{submission_id}"), confirm)
                .await?;
            ctx.emit(submitted)
        }
        SubmissionsAction::Cancel { submission_id } => {
            let payload = json!({
                "data": {
                    "type": "reviewSubmissions",
                    "id": submission_id,
                    "attributes": { "canceled": true }
                }
            });
            let val = ctx
                .client
                .patch(&format!("/v1/reviewSubmissions/{submission_id}"), payload)
                .await?;
            ctx.emit(val)
        }
    }
}

fn insert_opt(map: &mut Map<String, Value>, key: &str, val: Option<String>) {
    if let Some(v) = val {
        map.insert(key.into(), json!(v));
    }
}
