//! Headless CLI subcommands executed before initializing `eframe`/OpenGL.

use crate::bangs::load_or_create_bangs_config;
use crate::clipboard_history::ClipboardHistory;
use crate::indexer::scan_installed_apps;
use crate::mcp::run_mcp_stdio;
use crate::port_killer::search_listening_ports;
use crate::search::search_items;
use crate::settings::load_settings;
use crate::usage::UsageTracker;
use fuzzy_matcher::skim::SkimMatcherV2;
use serde::Serialize;
use std::sync::Arc;

#[derive(Debug, PartialEq, Eq)]
pub enum CliCommand {
    Search(String),
    Clip,
    Ports,
    Mcp,
    Help,
}

#[derive(Debug, Serialize)]
struct CliRow {
    name: String,
    subtitle: String,
    entry_type: String,
    target: String,
}

pub fn parse_cli_args(args: &[String]) -> Option<CliCommand> {
    let first = args.first()?.as_str();
    match first {
        "search" => Some(CliCommand::Search(args[1..].join(" "))),
        "clip" | "clipboard" => Some(CliCommand::Clip),
        "ports" => Some(CliCommand::Ports),
        "mcp" => Some(CliCommand::Mcp),
        "--help" | "-h" | "help" => Some(CliCommand::Help),
        _ => None,
    }
}

/// Inspects CLI arguments (excluding argv[0]) and runs headless commands when matched.
/// Returns `Some(exit_code)` if a CLI command ran and the process should exit immediately.
pub fn maybe_run_cli(args: &[String]) -> Option<i32> {
    let cmd = parse_cli_args(args)?;
    let code = match cmd {
        CliCommand::Help => {
            println!("Usage: cenrust [search <query> | clip | ports | mcp | --hidden | --startup]");
            0
        }
        CliCommand::Search(query) => {
            let apps: Vec<Arc<_>> = scan_installed_apps().into_iter().map(Arc::new).collect();
            let usage = UsageTracker::load();
            let clipboard = ClipboardHistory::load();
            let cfg = load_settings();
            let bangs = load_or_create_bangs_config();
            let matcher = SkimMatcherV2::default();
            let rows: Vec<CliRow> =
                search_items(&query, &apps, &usage, &clipboard, &cfg, &bangs, &matcher)
                    .into_iter()
                    .map(|e| CliRow {
                        name: e.name.clone(),
                        subtitle: e.subtitle.clone(),
                        entry_type: e.entry_type.clone(),
                        target: e.launch_target.clone(),
                    })
                    .collect();
            match serde_json::to_string_pretty(&rows) {
                Ok(json) => {
                    println!("{json}");
                    0
                }
                Err(err) => {
                    eprintln!("Failed to serialize search results: {err}");
                    1
                }
            }
        }
        CliCommand::Clip => {
            let items = ClipboardHistory::load().snapshot(50);
            match serde_json::to_string_pretty(&items) {
                Ok(json) => {
                    println!("{json}");
                    0
                }
                Err(err) => {
                    eprintln!("Failed to serialize clipboard history: {err}");
                    1
                }
            }
        }
        CliCommand::Ports => {
            let rows: Vec<CliRow> = search_listening_ports("", 50)
                .into_iter()
                .map(|e| CliRow {
                    name: e.name,
                    subtitle: e.subtitle,
                    entry_type: e.entry_type,
                    target: e.launch_target,
                })
                .collect();
            match serde_json::to_string_pretty(&rows) {
                Ok(json) => {
                    println!("{json}");
                    0
                }
                Err(err) => {
                    eprintln!("Failed to serialize TCP ports: {err}");
                    1
                }
            }
        }
        CliCommand::Mcp => match run_mcp_stdio() {
            Ok(()) => 0,
            Err(err) => {
                eprintln!("MCP server error: {err}");
                1
            }
        },
    };
    Some(code)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(items: &[&str]) -> Vec<String> {
        items.iter().map(|i| (*i).to_string()).collect()
    }

    #[test]
    fn parses_known_cli_subcommands() {
        assert_eq!(
            parse_cli_args(&s(&["search", "vs", "code"])),
            Some(CliCommand::Search("vs code".to_string()))
        );
        assert_eq!(parse_cli_args(&s(&["clip"])), Some(CliCommand::Clip));
        assert_eq!(parse_cli_args(&s(&["ports"])), Some(CliCommand::Ports));
        assert_eq!(parse_cli_args(&s(&["mcp"])), Some(CliCommand::Mcp));
        assert_eq!(parse_cli_args(&s(&["--help"])), Some(CliCommand::Help));
        assert_eq!(parse_cli_args(&s(&["--hidden"])), None);
        assert_eq!(parse_cli_args(&[]), None);
    }
}
