use crate::cli::XcodeCloudAction;
use crate::commands::AppContext;
use crate::error::Result;
use serde_json::{json, Map, Value};

pub async fn run(ctx: &AppContext, action: XcodeCloudAction) -> Result<()> {
    match action {
        XcodeCloudAction::Products { list } => {
            let q = list.to_query();
            let val = ctx
                .client
                .get_paginated("/v1/ciProducts", &q, list.all, list.max_pages)
                .await?;
            ctx.emit(val)
        }
        XcodeCloudAction::Workflows { product_id, list } => {
            let q = list.to_query();
            let val = ctx
                .client
                .get_paginated(
                    &format!("/v1/ciProducts/{product_id}/workflows"),
                    &q,
                    list.all,
                    list.max_pages,
                )
                .await?;
            ctx.emit(val)
        }
        XcodeCloudAction::Builds { workflow_id, list } => {
            let q = list.to_query();
            let val = ctx
                .client
                .get_paginated(
                    &format!("/v1/ciWorkflows/{workflow_id}/buildRuns"),
                    &q,
                    list.all,
                    list.max_pages,
                )
                .await?;
            ctx.emit(val)
        }
        XcodeCloudAction::GetBuild { build_run_id } => {
            let val = ctx
                .client
                .get(&format!("/v1/ciBuildRuns/{build_run_id}"), &[])
                .await?;
            ctx.emit(val)
        }
        XcodeCloudAction::StartBuild {
            workflow_id,
            git_ref_id,
            clean,
        } => {
            let mut rels = Map::new();
            rels.insert(
                "workflow".into(),
                json!({ "data": { "type": "ciWorkflows", "id": workflow_id } }),
            );
            if let Some(ref_id) = git_ref_id {
                rels.insert(
                    "sourceBranchOrTag".into(),
                    json!({ "data": { "type": "scmGitReferences", "id": ref_id } }),
                );
            }
            let payload = json!({
                "data": {
                    "type": "ciBuildRuns",
                    "attributes": { "clean": clean },
                    "relationships": Value::Object(rels)
                }
            });
            let val = ctx.client.post("/v1/ciBuildRuns", payload).await?;
            ctx.emit(val)
        }
        XcodeCloudAction::Issues {
            build_action_id,
            list,
        } => {
            let q = list.to_query();
            let val = ctx
                .client
                .get_paginated(
                    &format!("/v1/ciBuildActions/{build_action_id}/issues"),
                    &q,
                    list.all,
                    list.max_pages,
                )
                .await?;
            ctx.emit(val)
        }
        XcodeCloudAction::Artifacts {
            build_action_id,
            list,
        } => {
            let q = list.to_query();
            let val = ctx
                .client
                .get_paginated(
                    &format!("/v1/ciBuildActions/{build_action_id}/artifacts"),
                    &q,
                    list.all,
                    list.max_pages,
                )
                .await?;
            ctx.emit(val)
        }
    }
}
