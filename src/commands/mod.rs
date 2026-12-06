pub mod api_cmd;
pub mod apps;
pub mod auth_cmd;
pub mod builds;
pub mod bundle_ids;
pub mod certs;
pub mod devices;
pub mod diagnostics;
pub mod iap;
pub mod notary;
pub mod profiles;
pub mod reports;
pub mod reviews;
pub mod testflight;
pub mod users;
pub mod versions;
pub mod xcode_cloud;

use crate::auth::TokenSigner;
use crate::cli::{Cli, Command};
use crate::client::{AppleClient, ClientOptions, DEFAULT_ASC_BASE_URL};
use crate::config::{resolve_credentials, ResolvedCredentials};
use crate::error::{AppError, Result};
use crate::output::{print_value, OutputOptions};
use crate::schema;
use clap::CommandFactory;
use serde_json::Value;

pub struct AppContext {
    pub creds: ResolvedCredentials,
    pub client: AppleClient,
    pub out: OutputOptions,
    pub yes: bool,
}

impl AppContext {
    pub fn build(
        profile: Option<&str>,
        api_base: Option<String>,
        dry_run: bool,
        timeout: u64,
        verbose: bool,
        yes: bool,
        out: OutputOptions,
    ) -> Result<Self> {
        let creds = resolve_credentials(profile)?;
        let signer = TokenSigner::from_credentials(&creds)?;
        let base_url = api_base
            .or_else(|| creds.api_base_url.clone())
            .unwrap_or_else(|| DEFAULT_ASC_BASE_URL.into());
        let client = AppleClient::new(
            signer,
            ClientOptions {
                base_url,
                dry_run,
                max_retries: 3,
                timeout_secs: timeout,
                verbose,
            },
        )?;
        Ok(Self {
            creds,
            client,
            out,
            yes,
        })
    }

    pub fn emit(&self, val: Value) -> Result<()> {
        print_value(val, &self.out)
    }

    /// Resolve an app identifier that may be either a numeric App Store ID (e.g. "6740123456")
    /// or a Bundle ID (e.g. "com.example.MyApp").
    pub async fn resolve_app_id(&self, app_ref: &str) -> Result<String> {
        if app_ref.chars().all(|c| c.is_ascii_digit()) && !app_ref.is_empty() {
            return Ok(app_ref.to_string());
        }
        let resp = self
            .client
            .get("/v1/apps", &[("filter[bundleId]".into(), app_ref.to_string())])
            .await?;
        let id = resp
            .get("data")
            .and_then(|d| d.as_array())
            .and_then(|arr| arr.first())
            .and_then(|item| item.get("id"))
            .and_then(|v| v.as_str())
            .map(String::from);
        id.ok_or_else(|| AppError::NotFound(format!("no app found with bundleId '{app_ref}'")))
    }

    pub fn require_confirmation(&self, action: &str) -> Result<()> {
        if self.yes || self.client.is_dry_run() {
            return Ok(());
        }
        Err(AppError::Usage(format!(
            "refusing destructive action '{action}' without --yes (or pass --dry-run to preview)"
        )))
    }
}

pub async fn dispatch(cli: Cli, out: &OutputOptions) -> Result<()> {
    let Cli {
        profile,
        dry_run,
        yes,
        api_base,
        timeout,
        verbose,
        command,
        ..
    } = cli;

    match command {
        Command::Auth { action } => {
            auth_cmd::run(action, profile.as_deref(), api_base.as_deref(), out).await
        }
        Command::Schema { command } => {
            let val = schema::build_schema(command.as_deref());
            print_value(val, out)
        }
        Command::Skill => {
            print!("{}", include_str!("../../SKILL.md"));
            Ok(())
        }
        Command::Completions { shell } => {
            let mut cmd = Cli::command();
            clap_complete::generate(shell, &mut cmd, "appledev", &mut std::io::stdout());
            Ok(())
        }
        cmd => {
            let ctx = AppContext::build(
                profile.as_deref(),
                api_base,
                dry_run,
                timeout,
                verbose,
                yes,
                out.clone(),
            )?;
            match cmd {
                Command::Api(args) => api_cmd::run(&ctx, args).await,
                Command::Apps { action } => apps::run(&ctx, action).await,
                Command::Versions { action } => versions::run(&ctx, action).await,
                Command::Builds { action } => builds::run(&ctx, action).await,
                Command::Testflight { action } => testflight::run(&ctx, action).await,
                Command::Diagnostics { action } => diagnostics::run(&ctx, action).await,
                Command::Certs { action } => certs::run(&ctx, action).await,
                Command::Devices { action } => devices::run(&ctx, action).await,
                Command::BundleIds { action } => bundle_ids::run(&ctx, action).await,
                Command::Profiles { action } => profiles::run(&ctx, action).await,
                Command::Users { action } => users::run(&ctx, action).await,
                Command::Reviews { action } => reviews::run(&ctx, action).await,
                Command::Iap { action } => iap::run(&ctx, action).await,
                Command::Reports { action } => reports::run(&ctx, action).await,
                Command::XcodeCloud { action } => xcode_cloud::run(&ctx, action).await,
                Command::Notary { action } => notary::run(&ctx, action).await,
                Command::Auth { .. }
                | Command::Schema { .. }
                | Command::Skill
                | Command::Completions { .. } => unreachable!(),
            }
        }
    }
}
