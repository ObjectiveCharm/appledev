use crate::cli::IapAction;
use crate::commands::AppContext;
use crate::error::Result;
use serde_json::{json, Map, Value};

pub async fn run(ctx: &AppContext, action: IapAction) -> Result<()> {
    match action {
        IapAction::List { app, list } => {
            let app_id = ctx.resolve_app_id(&app).await?;
            let q = list.to_query();
            let val = ctx
                .client
                .get_paginated(
                    &format!("/v1/apps/{app_id}/inAppPurchasesV2"),
                    &q,
                    list.all,
                    list.max_pages,
                )
                .await?;
            ctx.emit(val)
        }
        IapAction::Get { id } => {
            let val = ctx
                .client
                .get(&format!("/v2/inAppPurchases/{id}"), &[])
                .await?;
            ctx.emit(val)
        }
        IapAction::Create {
            app,
            name,
            product_id,
            iap_type,
            review_note,
        } => {
            let app_id = ctx.resolve_app_id(&app).await?;
            let mut attrs = Map::new();
            attrs.insert("name".into(), json!(name));
            attrs.insert("productId".into(), json!(product_id));
            attrs.insert("inAppPurchaseType".into(), json!(iap_type));
            if let Some(n) = review_note {
                attrs.insert("reviewNote".into(), json!(n));
            }
            let payload = json!({
                "data": {
                    "type": "inAppPurchases",
                    "attributes": Value::Object(attrs),
                    "relationships": {
                        "app": {
                            "data": { "type": "apps", "id": app_id }
                        }
                    }
                }
            });
            let val = ctx.client.post("/v2/inAppPurchases", payload).await?;
            ctx.emit(val)
        }
        IapAction::Delete { id } => {
            ctx.require_confirmation(&format!("delete in-app purchase {id}"))?;
            let val = ctx
                .client
                .delete(&format!("/v2/inAppPurchases/{id}"))
                .await?;
            ctx.emit(val)
        }
        IapAction::SubscriptionGroups { app, list } => {
            let app_id = ctx.resolve_app_id(&app).await?;
            let q = list.to_query();
            let val = ctx
                .client
                .get_paginated(
                    &format!("/v1/apps/{app_id}/subscriptionGroups"),
                    &q,
                    list.all,
                    list.max_pages,
                )
                .await?;
            ctx.emit(val)
        }
        IapAction::Subscriptions { group_id, list } => {
            let q = list.to_query();
            let val = ctx
                .client
                .get_paginated(
                    &format!("/v1/subscriptionGroups/{group_id}/subscriptions"),
                    &q,
                    list.all,
                    list.max_pages,
                )
                .await?;
            ctx.emit(val)
        }
    }
}
