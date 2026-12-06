use crate::cli::Cli;
use clap::{Command, CommandFactory};
use serde_json::{json, Value};

/// Export a complete machine-readable JSON schema of the CLI command tree, flags,
/// exit codes, and environment variables so AI agents can self-discover every capability.
pub fn build_schema(command_filter: Option<&str>) -> Value {
    let root = Cli::command();
    let global_flags = serialize_args(&root);

    let subcommands: Vec<Value> = root
        .get_subcommands()
        .filter(|sub| {
            command_filter
                .map(|f| sub.get_name() == f || sub.get_all_aliases().any(|a| a == f))
                .unwrap_or(true)
        })
        .map(serialize_command)
        .collect();

    json!({
        "name": root.get_name(),
        "version": env!("CARGO_PKG_VERSION"),
        "description": root.get_about().map(|s| s.to_string()),
        "api_bases": {
            "app_store_connect": "https://api.appstoreconnect.apple.com",
            "notary_v2": "https://appstoreconnect.apple.com/notary/v2"
        },
        "auth": {
            "method": "ES256 JWT (App Store Connect Official REST API)",
            "supports_team_keys": true,
            "supports_individual_keys": true,
            "env_vars": [
                "APPLEDEV_KEY_ID",
                "APPLEDEV_ISSUER_ID",
                "APPLEDEV_PRIVATE_KEY_PATH",
                "APPLEDEV_PRIVATE_KEY_B64",
                "APPLEDEV_PRIVATE_KEY",
                "APPLEDEV_PROFILE",
                "APPLEDEV_VENDOR_NUMBER",
                "APPLEDEV_API_BASE_URL",
                "APPLEDEV_CONFIG_DIR"
            ]
        },
        "exit_codes": {
            "0": "success",
            "1": "general_error",
            "2": "usage_error",
            "3": "auth_or_permission_error",
            "4": "not_found",
            "5": "conflict_or_validation_error",
            "6": "rate_limit_or_transient_error"
        },
        "global_flags": global_flags,
        "commands": subcommands
    })
}

fn serialize_command(cmd: &Command) -> Value {
    let aliases: Vec<&str> = cmd.get_all_aliases().collect();
    let subcommands: Vec<Value> = cmd.get_subcommands().map(serialize_command).collect();
    let mut obj = serde_json::Map::new();
    obj.insert("name".into(), json!(cmd.get_name()));
    if !aliases.is_empty() {
        obj.insert("aliases".into(), json!(aliases));
    }
    if let Some(about) = cmd.get_about() {
        obj.insert("about".into(), json!(about.to_string()));
    }
    let args = serialize_args(cmd);
    if !args.is_empty() {
        obj.insert("args".into(), Value::Array(args));
    }
    if !subcommands.is_empty() {
        obj.insert("subcommands".into(), Value::Array(subcommands));
    }
    Value::Object(obj)
}

fn serialize_args(cmd: &Command) -> Vec<Value> {
    cmd.get_arguments()
        .filter(|a| !a.is_hide_set() && a.get_id() != "help" && a.get_id() != "version")
        .map(|a| {
            let mut m = serde_json::Map::new();
            m.insert("id".into(), json!(a.get_id().as_str()));
            if let Some(long) = a.get_long() {
                m.insert("flag".into(), json!(format!("--{long}")));
            } else {
                m.insert("positional".into(), json!(true));
            }
            m.insert("required".into(), json!(a.is_required_set()));
            if let Some(help) = a.get_help() {
                m.insert("help".into(), json!(help.to_string()));
            }
            Value::Object(m)
        })
        .collect()
}
