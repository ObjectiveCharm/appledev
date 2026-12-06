use crate::cli::ApiArgs;
use crate::client::DEFAULT_NOTARY_BASE_URL;
use crate::commands::AppContext;
use crate::error::{AppError, Result};
use reqwest::Method;
use serde_json::Value;
use std::fs;
use std::io::Read;

pub async fn run(ctx: &AppContext, args: ApiArgs) -> Result<()> {
    let method = Method::from_bytes(args.method.to_uppercase().as_bytes())
        .map_err(|_| AppError::Usage(format!("unsupported HTTP method '{}'", args.method)))?;

    let mut query = Vec::new();
    for pair in &args.query {
        let (k, v) = pair
            .split_once('=')
            .ok_or_else(|| AppError::Usage(format!("invalid --query '{pair}', expected key=value")))?;
        query.push((k.to_string(), v.to_string()));
    }

    let body = if let Some(ref raw) = args.body {
        let text = if raw == "-" {
            let mut buf = String::new();
            std::io::stdin().read_to_string(&mut buf)?;
            buf
        } else if let Some(file_path) = raw.strip_prefix('@') {
            fs::read_to_string(file_path)?
        } else {
            raw.clone()
        };
        let parsed: Value = serde_json::from_str(&text)
            .map_err(|e| AppError::Usage(format!("invalid JSON body: {e}")))?;
        Some(parsed)
    } else {
        None
    };

    let client = if args.notary {
        ctx.client.with_base_url(DEFAULT_NOTARY_BASE_URL)
    } else {
        ctx.client.clone()
    };

    let val = if method == Method::GET && args.all {
        client
            .get_paginated(&args.path, &query, true, args.max_pages)
            .await?
    } else {
        client.request_json(method, &args.path, &query, body).await?
    };

    ctx.emit(val)
}
