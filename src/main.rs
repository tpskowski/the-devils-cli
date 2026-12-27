mod api;
mod args;
mod campaign;
mod commands;
mod config;
mod credentials;
use api::Error;
use args::Cli;
use clap::Parser;
use std::process::ExitCode;

fn main() -> ExitCode {
    let cli = match Cli::try_parse() {
        Ok(cli) => cli,
        Err(e) if e.use_stderr() && std::env::args_os().any(|a| a == "--json") => {
            return report(Error::usage(e.to_string()), true);
        }
        Err(e) => e.exit(),
    };
    let json = cli.json;
    match commands::run(cli) {
        Ok(result) => {
            if json {
                println!("{}", result.data);
            } else {
                println!("{}", api::clean(&result.text));
            }
            ExitCode::SUCCESS
        }
        Err(error) => report(error, json),
    }
}

fn report(err: Error, json: bool) -> ExitCode {
    if json {
        eprintln!(
            "{}",
            serde_json::json!({"error":err.message,"exit":err.code})
        );
    } else {
        eprintln!("tdt: {}", api::clean(&err.message));
    }
    ExitCode::from(err.code)
}
