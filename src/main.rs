mod api;
mod args;
mod campaign;
mod commands;
mod config;
mod credentials;
mod gm;
mod systems;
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
        let mut problem = serde_json::json!({"error":err.message,"exit":err.code});
        if let Some(change) = err.change {
            problem["code"] = "breaking_system_change".into();
            problem["change"] = serde_json::json!(change);
        }
        eprintln!("{problem}");
    } else {
        eprintln!("tdt: {}", api::clean(&err.message));
        if let Some(change) = err.change {
            eprintln!("{}", api::clean(&change.review()));
        }
    }
    ExitCode::from(err.code)
}
