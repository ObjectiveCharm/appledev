use appledev::cli::Cli;
use appledev::commands;
use appledev::error::AppExitCode;
use appledev::output::{print_error, OutputOptions};
use clap::Parser;
use std::process::ExitCode;

#[tokio::main]
async fn main() -> ExitCode {
    let cli = Cli::parse();
    let out_opts = OutputOptions::resolve(cli.format, cli.json, cli.compact, cli.select.clone());

    match commands::dispatch(cli, &out_opts).await {
        Ok(()) => AppExitCode::Success.into(),
        Err(err) => {
            print_error(&err);
            err.exit_code().into()
        }
    }
}
