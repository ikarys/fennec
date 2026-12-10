//! `fennec`: the composition root. Parses the command line, reads the
//! settings and hands them to the web or terminal adapter.

mod adr;
mod agent;
mod agents;
mod architecture;
mod budget;
mod changes;
mod chat;
mod cli;
mod config;
mod domain;
mod executable;
mod folders;
mod git;
mod instructions;
mod integration;
mod listening;
mod llm;
mod locks;
mod mcp;
mod metering;
mod modified_files;
mod module_map;
mod notifier;
mod plugins;
mod process_start;
mod procfs;
mod project_files;
mod protected;
mod resources;
mod risk;
mod sandbox;
mod scanners;
mod security_scan;
mod server_config;
mod server_log;
mod server_runs;
mod servers;
mod service;
mod setup;
mod skills;
mod snapshot;
mod store;
mod tools;
mod turn_build;
mod update;
mod web;
mod workflows;
mod worktree;

use config::Settings;
use store::SqliteStore;

const USAGE: &str = "usage:
  fennec [serve] [--port <n>]              web UI on http://127.0.0.1:7777 (or the port of
                                           ~/.config/fennec/settings.yaml, `port: <n>`)
  fennec remote <enable|disable|status>    open the server to the network (asks for a password
                                           first) or keep it on 127.0.0.1
  fennec password                          set or change the remote-access password
  fennec run [--quiet] [--session <id>] [--agent <id>] [--image <path>]... <prompt>
                                           run the agent loop in the current directory;
                                           agent: plan (default, read-only) or builder;
                                           --quiet: hide the model's reasoning
  fennec run --workflow <id> [--night] [--quiet] [--port <n>] <task>
                                           run a workflow (e.g. plan-build-verify) on the running
                                           server: steps print here, gates read your answer
                                           (--night: take the first choice at every gate;
                                           --quiet: hide the model's reasoning;
                                           --port: the server to use, default: the configured one)
  fennec compact <session>                 compact a session in the current directory
  fennec doctor                            check what fennec needs: model, sandbox, git, a project
  fennec sessions                          list sessions
  fennec log <session>                     replay a session from the event store
  fennec update [--check]                  install the latest release (--check: only report it)
  fennec service <install|start|stop|restart|status|uninstall>
                                           keep the server running in the background
  fennec --version                         print the version

env: FENNEC_LLM_URL (no default: or set it in Settings), FENNEC_MODEL (default: first of /models),
     FENNEC_API_KEY, FENNEC_MAX_TOKENS (default 32000), FENNEC_COMPACT_AT (default 0.85),
     FENNEC_MODEL_CONCURRENCY (local endpoints, default 1), FENNEC_DB (default ~/.local/share/fennec/fennec.db);
     these are defaults; the Settings page overrides them";

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Err(e) = run(&args) {
        eprintln!("fennec: {e}");
        std::process::exit(1);
    }
}

fn run(args: &[String]) -> Result<(), String> {
    match args.first().map(String::as_str) {
        Some("--version" | "-V") => {
            match update::BUILD {
                Some(build) => println!("fennec {} (build {})", env!("CARGO_PKG_VERSION"), build),
                None => println!("fennec {}", env!("CARGO_PKG_VERSION")),
            }
            Ok(())
        }
        None | Some("serve") | Some("--port") => {
            let rest = if args.first().is_some_and(|a| a == "serve") {
                &args[1..]
            } else {
                args
            };
            let port = match rest {
                [] => server_config::port()?,
                [flag, n] if flag == "--port" => n.parse().map_err(|_| USAGE)?,
                _ => return Err(USAGE.into()),
            };
            let listen = server_config::listen()?;
            let password = server_config::password()?;
            web::serve(port, listen, password, Settings::from_env()?)
        }
        Some("password") => cli::password::run(),
        Some("remote") => cli::remote::run(&args[1..]),
        Some("run") => {
            let mut session = None;
            let mut agent = None;
            let mut images = Vec::new();
            let mut workflow = None;
            let mut night = false;
            let mut quiet = false;
            let mut port = None;
            let mut i = 1;
            while i < args.len() {
                let flag = &args[i];
                if !flag.starts_with("--") {
                    break;
                }
                if flag == "--night" || flag == "--quiet" {
                    if flag == "--night" {
                        night = true;
                    } else {
                        quiet = true;
                    }
                    i += 1;
                    continue;
                }
                let value = args.get(i + 1).ok_or(USAGE)?.clone();
                match flag.as_str() {
                    "--session" => session = Some(value),
                    "--agent" => agent = Some(value),
                    "--image" => images.push(value),
                    "--workflow" => workflow = Some(value),
                    "--port" => port = Some(value.parse().map_err(|_| USAGE)?),
                    _ => return Err(USAGE.into()),
                }
                i += 2;
            }
            let prompt = args[i..].join(" ");
            if prompt.trim().is_empty() {
                return Err(USAGE.into());
            }
            if let Some(workflow) = workflow {
                if session.is_some() || agent.is_some() || !images.is_empty() {
                    return Err(USAGE.into());
                }
                return cli::workflow_run::run(&workflow, night, quiet, port, &prompt);
            }
            if night || port.is_some() {
                return Err(USAGE.into());
            }
            cli::run(
                &Settings::from_env()?,
                session,
                agent,
                &images,
                quiet,
                &prompt,
            )
        }
        Some("compact") => cli::compact(&Settings::from_env()?, args.get(1).ok_or(USAGE)?),
        Some("update") => cli::update::run(&args[1..]),
        Some("service") => cli::service::run(&args[1..]),
        Some("doctor") => cli::doctor::run(&Settings::from_env()?, &open_store()?),
        Some("sessions") => cli::list_sessions(&open_store()?),
        Some("log") => cli::replay(&open_store()?, args.get(1).ok_or(USAGE)?),
        _ => Err(USAGE.into()),
    }
}

/// `sessions` and `log` only read the store: no need to reach the model.
fn open_store() -> Result<SqliteStore, String> {
    Ok(SqliteStore::open(&config::db_path()?)?)
}
