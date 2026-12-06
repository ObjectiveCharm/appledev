use crate::cli::{
    BetaGroupsAction, BetaLocalizationsAction, BetaTestersAction, TestFlightAction,
};
use crate::commands::AppContext;
use crate::error::{AppError, Result};
use serde_json::{json, Map, Value};

pub async fn run(ctx: &AppContext, action: TestFlightAction) -> Result<()> {
    match action {
        TestFlightAction::Groups { action } => run_groups(ctx, action).await,
        TestFlightAction::Testers { action } => run_testers(ctx, action).await,
        TestFlightAction::SubmitBetaReview { build_id } => {
            let payload = json!({
                "data": {
                    "type": "betaAppReviewSubmissions",
                    "relationships": {
                        "build": {
                            "data": { "type": "builds", "id": build_id }
                        }
                    }
                }
            });
            let val = ctx.client.post("/v1/betaAppReviewSubmissions", payload).await?;
            ctx.emit(val)
        }
        TestFlightAction::BetaReviewStatus { build_id } => {
            let val = ctx
                .client
                .get(&format!("/v1/builds/{build_id}/betaAppReviewSubmission"), &[])
                .await?;
            ctx.emit(val)
        }
        TestFlightAction::Localizations { action } => run_localizations(ctx, action).await,
        TestFlightAction::Feedback { app, kind, list } => {
            let app_id = ctx.resolve_app_id(&app).await?;
            let endpoint = match kind.as_str() {
                "crashes" | "crash" => format!("/v1/apps/{app_id}/betaFeedbackCrashSubmissions"),
                "screenshots" | "screenshot" => {
                    format!("/v1/apps/{app_id}/betaFeedbackScreenshotSubmissions")
                }
                other => {
                    return Err(AppError::Usage(format!(
                        "unsupported feedback kind '{other}'; expected 'crashes' or 'screenshots'"
                    )))
                }
            };
            let q = list.to_query();
            let val = ctx
                .client
                .get_paginated(&endpoint, &q, list.all, list.max_pages)
                .await?;
            ctx.emit(val)
        }
    }
}

async fn run_groups(ctx: &AppContext, action: BetaGroupsAction) -> Result<()> {
    match action {
        BetaGroupsAction::List { app, list } => {
            let mut q = list.to_query();
            if let Some(a) = app {
                let app_id = ctx.resolve_app_id(&a).await?;
                q.push(("filter[app]".into(), app_id));
            }
            let val = ctx
                .client
                .get_paginated("/v1/betaGroups", &q, list.all, list.max_pages)
                .await?;
            ctx.emit(val)
        }
        BetaGroupsAction::Get { id } => {
            let val = ctx.client.get(&format!("/v1/betaGroups/{id}"), &[]).await?;
            ctx.emit(val)
        }
        BetaGroupsAction::Create {
            app,
            name,
            public_link_enabled,
            public_link_limit,
            feedback_enabled,
        } => {
            let app_id = ctx.resolve_app_id(&app).await?;
            let mut attrs = Map::new();
            attrs.insert("name".into(), json!(name));
            if let Some(v) = public_link_enabled {
                attrs.insert("publicLinkEnabled".into(), json!(v));
            }
            if let Some(v) = public_link_limit {
                attrs.insert("publicLinkLimitEnabled".into(), json!(true));
                attrs.insert("publicLinkLimit".into(), json!(v));
            }
            if let Some(v) = feedback_enabled {
                attrs.insert("feedbackEnabled".into(), json!(v));
            }
            let payload = json!({
                "data": {
                    "type": "betaGroups",
                    "attributes": Value::Object(attrs),
                    "relationships": {
                        "app": {
                            "data": { "type": "apps", "id": app_id }
                        }
                    }
                }
            });
            let val = ctx.client.post("/v1/betaGroups", payload).await?;
            ctx.emit(val)
        }
        BetaGroupsAction::Delete { id } => {
            ctx.require_confirmation(&format!("delete beta group {id}"))?;
            let val = ctx.client.delete(&format!("/v1/betaGroups/{id}")).await?;
            ctx.emit(val)
        }
        BetaGroupsAction::AddBuild { group_id, build_id } => {
            let payload = json!({
                "data": [{ "type": "builds", "id": build_id }]
            });
            let val = ctx
                .client
                .post(&format!("/v1/betaGroups/{group_id}/relationships/builds"), payload)
                .await?;
            ctx.emit(val)
        }
        BetaGroupsAction::RemoveBuild { group_id, build_id } => {
            ctx.require_confirmation(&format!("remove build {build_id} from beta group {group_id}"))?;
            let payload = json!({
                "data": [{ "type": "builds", "id": build_id }]
            });
            let val = ctx
                .client
                .delete_with_body(
                    &format!("/v1/betaGroups/{group_id}/relationships/builds"),
                    payload,
                )
                .await?;
            ctx.emit(val)
        }
        BetaGroupsAction::Builds { group_id, list } => {
            let q = list.to_query();
            let val = ctx
                .client
                .get_paginated(
                    &format!("/v1/betaGroups/{group_id}/builds"),
                    &q,
                    list.all,
                    list.max_pages,
                )
                .await?;
            ctx.emit(val)
        }
    }
}

async fn run_testers(ctx: &AppContext, action: BetaTestersAction) -> Result<()> {
    match action {
        BetaTestersAction::List {
            email,
            app,
            group_id,
            list,
        } => {
            let mut q = list.to_query();
            if let Some(e) = email {
                q.push(("filter[email]".into(), e));
            }
            if let Some(a) = app {
                let app_id = ctx.resolve_app_id(&a).await?;
                q.push(("filter[apps]".into(), app_id));
            }
            if let Some(g) = group_id {
                q.push(("filter[betaGroups]".into(), g));
            }
            let val = ctx
                .client
                .get_paginated("/v1/betaTesters", &q, list.all, list.max_pages)
                .await?;
            ctx.emit(val)
        }
        BetaTestersAction::Invite {
            email,
            first_name,
            last_name,
            group_ids,
        } => {
            let mut attrs = Map::new();
            attrs.insert("email".into(), json!(email));
            if let Some(f) = first_name {
                attrs.insert("firstName".into(), json!(f));
            }
            if let Some(l) = last_name {
                attrs.insert("lastName".into(), json!(l));
            }
            let mut data = Map::new();
            data.insert("type".into(), json!("betaTesters"));
            data.insert("attributes".into(), Value::Object(attrs));
            if !group_ids.is_empty() {
                let groups: Vec<Value> = group_ids
                    .iter()
                    .map(|id| json!({ "type": "betaGroups", "id": id }))
                    .collect();
                data.insert(
                    "relationships".into(),
                    json!({ "betaGroups": { "data": groups } }),
                );
            }
            let val = ctx
                .client
                .post("/v1/betaTesters", json!({ "data": Value::Object(data) }))
                .await?;
            ctx.emit(val)
        }
        BetaTestersAction::Delete { id } => {
            ctx.require_confirmation(&format!("delete beta tester {id}"))?;
            let val = ctx.client.delete(&format!("/v1/betaTesters/{id}")).await?;
            ctx.emit(val)
        }
    }
}

async fn run_localizations(ctx: &AppContext, action: BetaLocalizationsAction) -> Result<()> {
    match action {
        BetaLocalizationsAction::List { build_id, list } => {
            let q = list.to_query();
            let val = ctx
                .client
                .get_paginated(
                    &format!("/v1/builds/{build_id}/betaBuildLocalizations"),
                    &q,
                    list.all,
                    list.max_pages,
                )
                .await?;
            ctx.emit(val)
        }
        BetaLocalizationsAction::Set {
            build_id,
            locale,
            whats_new,
        } => {
            // Idempotent upsert: check if localization for this locale already exists
            let existing = ctx
                .client
                .get(
                    &format!("/v1/builds/{build_id}/betaBuildLocalizations"),
                    &[("filter[locale]".into(), locale.clone())],
                )
                .await?;
            if let Some(existing_id) = existing
                .get("data")
                .and_then(|d| d.as_array())
                .and_then(|arr| arr.first())
                .and_then(|item| item.get("id"))
                .and_then(|v| v.as_str())
            {
                let payload = json!({
                    "data": {
                        "type": "betaBuildLocalizations",
                        "id": existing_id,
                        "attributes": { "whatsNew": whats_new }
                    }
                });
                let val = ctx
                    .client
                    .patch(&format!("/v1/betaBuildLocalizations/{existing_id}"), payload)
                    .await?;
                ctx.emit(val)
            } else {
                let payload = json!({
                    "data": {
                        "type": "betaBuildLocalizations",
                        "attributes": {
                            "locale": locale,
                            "whatsNew": whats_new
                        },
                        "relationships": {
                            "build": { "data": { "type": "builds", "id": build_id } }
                        }
                    }
                });
                let val = ctx
                    .client
                    .post("/v1/betaBuildLocalizations", payload)
                    .await?;
                ctx.emit(val)
            }
        }
    }
}
