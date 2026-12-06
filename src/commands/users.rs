use crate::cli::{UserInvitationsAction, UsersAction};
use crate::commands::AppContext;
use crate::error::Result;
use serde_json::{json, Map, Value};

pub async fn run(ctx: &AppContext, action: UsersAction) -> Result<()> {
    match action {
        UsersAction::List {
            role,
            username,
            list,
        } => {
            let mut q = list.to_query();
            if let Some(r) = role {
                q.push(("filter[roles]".into(), r));
            }
            if let Some(u) = username {
                q.push(("filter[username]".into(), u));
            }
            let val = ctx
                .client
                .get_paginated("/v1/users", &q, list.all, list.max_pages)
                .await?;
            ctx.emit(val)
        }
        UsersAction::Get { id } => {
            let val = ctx.client.get(&format!("/v1/users/{id}"), &[]).await?;
            ctx.emit(val)
        }
        UsersAction::Update {
            id,
            roles,
            all_apps_visible,
            provisioning_allowed,
        } => {
            let mut attrs = Map::new();
            if !roles.is_empty() {
                attrs.insert("roles".into(), json!(roles));
            }
            if let Some(v) = all_apps_visible {
                attrs.insert("allAppsVisible".into(), json!(v));
            }
            if let Some(v) = provisioning_allowed {
                attrs.insert("provisioningAllowed".into(), json!(v));
            }
            let payload = json!({
                "data": {
                    "type": "users",
                    "id": id,
                    "attributes": Value::Object(attrs)
                }
            });
            let val = ctx.client.patch(&format!("/v1/users/{id}"), payload).await?;
            ctx.emit(val)
        }
        UsersAction::Delete { id } => {
            ctx.require_confirmation(&format!("delete user {id}"))?;
            let val = ctx.client.delete(&format!("/v1/users/{id}")).await?;
            ctx.emit(val)
        }
        UsersAction::Invitations { action } => match action {
            UserInvitationsAction::List { list } => {
                let q = list.to_query();
                let val = ctx
                    .client
                    .get_paginated("/v1/userInvitations", &q, list.all, list.max_pages)
                    .await?;
                ctx.emit(val)
            }
            UserInvitationsAction::Invite {
                email,
                first_name,
                last_name,
                roles,
                all_apps_visible,
                provisioning_allowed,
            } => {
                let payload = json!({
                    "data": {
                        "type": "userInvitations",
                        "attributes": {
                            "email": email,
                            "firstName": first_name,
                            "lastName": last_name,
                            "roles": roles,
                            "allAppsVisible": all_apps_visible,
                            "provisioningAllowed": provisioning_allowed
                        }
                    }
                });
                let val = ctx.client.post("/v1/userInvitations", payload).await?;
                ctx.emit(val)
            }
            UserInvitationsAction::Cancel { invitation_id } => {
                ctx.require_confirmation(&format!("cancel user invitation {invitation_id}"))?;
                let val = ctx
                    .client
                    .delete(&format!("/v1/userInvitations/{invitation_id}"))
                    .await?;
                ctx.emit(val)
            }
        },
    }
}
