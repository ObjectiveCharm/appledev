use crate::cli::ReviewsAction;
use crate::commands::AppContext;
use crate::error::Result;
use serde_json::json;

pub async fn run(ctx: &AppContext, action: ReviewsAction) -> Result<()> {
    match action {
        ReviewsAction::List {
            app,
            rating,
            territory,
            list,
        } => {
            let app_id = ctx.resolve_app_id(&app).await?;
            let mut q = list.to_query();
            if let Some(r) = rating {
                q.push(("filter[rating]".into(), r));
            }
            if let Some(t) = territory {
                q.push(("filter[territory]".into(), t));
            }
            let val = ctx
                .client
                .get_paginated(
                    &format!("/v1/apps/{app_id}/customerReviews"),
                    &q,
                    list.all,
                    list.max_pages,
                )
                .await?;
            ctx.emit(val)
        }
        ReviewsAction::Get { id } => {
            let val = ctx
                .client
                .get(&format!("/v1/customerReviews/{id}"), &[])
                .await?;
            ctx.emit(val)
        }
        ReviewsAction::Respond { review_id, body } => {
            let payload = json!({
                "data": {
                    "type": "customerReviewResponses",
                    "attributes": { "responseBody": body },
                    "relationships": {
                        "review": {
                            "data": { "type": "customerReviews", "id": review_id }
                        }
                    }
                }
            });
            let val = ctx
                .client
                .post("/v1/customerReviewResponses", payload)
                .await?;
            ctx.emit(val)
        }
        ReviewsAction::DeleteResponse { response_id } => {
            ctx.require_confirmation(&format!("delete review response {response_id}"))?;
            let val = ctx
                .client
                .delete(&format!("/v1/customerReviewResponses/{response_id}"))
                .await?;
            ctx.emit(val)
        }
    }
}
