//! Minimal JSON-RPC 2.0 MCP server over stdin/stdout exposing safe Cenrust tools.

use crate::bangs::load_or_create_bangs_config;
use crate::clipboard_history::ClipboardHistory;
use crate::files::search_files_sync;
use crate::indexer::scan_installed_apps;
use crate::port_killer::search_listening_ports;
use crate::search::search_items;
use crate::settings::load_settings;
use crate::usage::UsageTracker;
use crate::window_switcher::list_open_windows;
use fuzzy_matcher::skim::SkimMatcherV2;
use serde_json::{Value, json};
use std::io::{self, BufRead, Write};
use std::sync::Arc;

const PROTOCOL_VERSION: &str = "2024-11-05";

fn tool_definitions() -> Value {
    json!([
        {
            "name": "search_apps",
            "description": "Search indexed Windows applications and built-in Cenrust actions.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "query": { "type": "string", "description": "Search query" }
                },
                "required": ["query"]
            }
        },
        {
            "name": "list_windows",
            "description": "List open desktop windows matching an optional filter.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "filter": { "type": "string" },
                    "limit": { "type": "integer", "minimum": 1, "maximum": 50 }
                }
            }
        },
        {
            "name": "get_clipboard_history",
            "description": "Return recent deduplicated clipboard history entries.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "limit": { "type": "integer", "minimum": 1, "maximum": 50 }
                }
            }
        },
        {
            "name": "list_tcp_ports",
            "description": "List listening TCP ports and owning processes.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "filter": { "type": "string" },
                    "limit": { "type": "integer", "minimum": 1, "maximum": 50 }
                }
            }
        },
        {
            "name": "search_files",
            "description": "Search user files matching a query string.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "query": { "type": "string" },
                    "limit": { "type": "integer", "minimum": 1, "maximum": 50 }
                },
                "required": ["query"]
            }
        }
    ])
}

fn call_tool(name: &str, args: &Value) -> Result<Value, String> {
    let limit = args
        .get("limit")
        .and_then(Value::as_u64)
        .unwrap_or(15)
        .clamp(1, 50) as usize;

    match name {
        "search_apps" => {
            let query = args.get("query").and_then(Value::as_str).unwrap_or("");
            let apps: Vec<Arc<_>> = scan_installed_apps().into_iter().map(Arc::new).collect();
            let usage = UsageTracker::load();
            let clipboard = ClipboardHistory::load();
            let cfg = load_settings();
            let bangs = load_or_create_bangs_config();
            let matcher = SkimMatcherV2::default();
            let hits: Vec<Value> =
                search_items(query, &apps, &usage, &clipboard, &cfg, &bangs, &matcher)
                    .into_iter()
                    .take(limit)
                    .map(|e| {
                        json!({
                            "name": e.name,
                            "subtitle": e.subtitle,
                            "entry_type": e.entry_type,
                            "target": e.launch_target
                        })
                    })
                    .collect();
            Ok(json!(hits))
        }
        "list_windows" => {
            let filter = args.get("filter").and_then(Value::as_str).unwrap_or("");
            let hits: Vec<Value> = list_open_windows(filter, limit)
                .into_iter()
                .map(|e| json!({ "name": e.name, "subtitle": e.subtitle, "target": e.launch_target }))
                .collect();
            Ok(json!(hits))
        }
        "get_clipboard_history" => {
            let items = ClipboardHistory::load().snapshot(limit);
            serde_json::to_value(items).map_err(|e| format!("serialize error: {e}"))
        }
        "list_tcp_ports" => {
            let filter = args.get("filter").and_then(Value::as_str).unwrap_or("");
            let hits: Vec<Value> = search_listening_ports(filter, limit)
                .into_iter()
                .map(|e| json!({ "name": e.name, "subtitle": e.subtitle, "target": e.launch_target }))
                .collect();
            Ok(json!(hits))
        }
        "search_files" => {
            let query = args.get("query").and_then(Value::as_str).unwrap_or("");
            let cfg = load_settings();
            let hits: Vec<Value> = search_files_sync(
                query,
                &cfg.extra_search_dirs,
                &cfg.excluded_dirs,
                limit,
            )
            .into_iter()
            .map(|e| json!({ "name": e.name, "subtitle": e.subtitle, "path": e.launch_target }))
            .collect();
            Ok(json!(hits))
        }
        _ => Err(format!("Unknown tool: {name}")),
    }
}

/// Processes a single JSON-RPC 2.0 request line and returns an optional response JSON value.
/// Notifications (messages without an `id`) return `None`.
pub fn handle_json_rpc_line(line: &str) -> Option<Value> {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return None;
    }
    let req: Value = match serde_json::from_str(trimmed) {
        Ok(v) => v,
        Err(err) => {
            return Some(json!({
                "jsonrpc": "2.0",
                "id": Value::Null,
                "error": { "code": -32700, "message": format!("Parse error: {err}") }
            }));
        }
    };

    let id = req.get("id")?.clone();
    let method = req.get("method").and_then(Value::as_str).unwrap_or("");

    let response = match method {
        "initialize" => json!({
            "jsonrpc": "2.0",
            "id": id,
            "result": {
                "protocolVersion": PROTOCOL_VERSION,
                "capabilities": { "tools": {} },
                "serverInfo": {
                    "name": "cenrust",
                    "version": env!("CARGO_PKG_VERSION")
                }
            }
        }),
        "ping" => json!({
            "jsonrpc": "2.0",
            "id": id,
            "result": {}
        }),
        "tools/list" => json!({
            "jsonrpc": "2.0",
            "id": id,
            "result": { "tools": tool_definitions() }
        }),
        "tools/call" => {
            let params = req.get("params").cloned().unwrap_or(Value::Null);
            let name = params.get("name").and_then(Value::as_str).unwrap_or("");
            let args = params
                .get("arguments")
                .cloned()
                .unwrap_or_else(|| json!({}));
            match call_tool(name, &args) {
                Ok(data) => {
                    let text = serde_json::to_string_pretty(&data).unwrap_or_else(|_| "[]".into());
                    json!({
                        "jsonrpc": "2.0",
                        "id": id,
                        "result": {
                            "content": [{ "type": "text", "text": text }],
                            "isError": false
                        }
                    })
                }
                Err(msg) => json!({
                    "jsonrpc": "2.0",
                    "id": id,
                    "result": {
                        "content": [{ "type": "text", "text": msg }],
                        "isError": true
                    }
                }),
            }
        }
        _ => json!({
            "jsonrpc": "2.0",
            "id": id,
            "error": { "code": -32601, "message": format!("Method not found: {method}") }
        }),
    };

    Some(response)
}

pub fn run_mcp_stdio() -> io::Result<()> {
    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut out = io::BufWriter::new(stdout.lock());

    for line_res in stdin.lock().lines() {
        let line = line_res?;
        if let Some(resp) = handle_json_rpc_line(&line) {
            let encoded = serde_json::to_string(&resp)
                .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
            writeln!(out, "{encoded}")?;
            out.flush()?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initialize_returns_protocol_and_server_info() {
        let req = r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}"#;
        let resp = handle_json_rpc_line(req).expect("response expected");
        assert_eq!(resp["id"], 1);
        assert_eq!(resp["result"]["serverInfo"]["name"], "cenrust");
        assert_eq!(resp["result"]["protocolVersion"], PROTOCOL_VERSION);
    }

    #[test]
    fn notifications_return_none() {
        let req = r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#;
        assert!(handle_json_rpc_line(req).is_none());
    }

    #[test]
    fn tools_list_exposes_expected_tools() {
        let req = r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#;
        let resp = handle_json_rpc_line(req).expect("response expected");
        let tools = resp["result"]["tools"].as_array().expect("tools array");
        let names: Vec<&str> = tools.iter().filter_map(|t| t["name"].as_str()).collect();
        assert!(names.contains(&"search_apps"));
        assert!(names.contains(&"list_windows"));
        assert!(names.contains(&"get_clipboard_history"));
        assert!(names.contains(&"list_tcp_ports"));
        assert!(names.contains(&"search_files"));
    }

    #[test]
    fn unknown_tool_returns_is_error() {
        let req = r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"nope"}}"#;
        let resp = handle_json_rpc_line(req).expect("response expected");
        assert_eq!(resp["result"]["isError"], true);
    }

    #[test]
    fn invalid_json_returns_parse_error() {
        let resp = handle_json_rpc_line("{bad json").expect("parse error response");
        assert_eq!(resp["error"]["code"], -32700);
    }
}
