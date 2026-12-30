use crate::indexer::AppEntry;
use crate::settings::config_dir;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BangDef {
    pub name: String,
    pub url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct BangsConfig {
    pub bangs: BTreeMap<String, BangDef>,
    pub aliases: BTreeMap<String, String>,
    pub snippets: BTreeMap<String, String>,
    pub pinned: Vec<String>,
}

impl Default for BangsConfig {
    fn default() -> Self {
        let mut bangs = BTreeMap::new();
        bangs.insert(
            "gh".to_string(),
            BangDef {
                name: "GitHub".to_string(),
                url: "https://github.com/search?q={query}".to_string(),
            },
        );
        bangs.insert(
            "yt".to_string(),
            BangDef {
                name: "YouTube".to_string(),
                url: "https://www.youtube.com/results?search_query={query}".to_string(),
            },
        );
        bangs.insert(
            "g".to_string(),
            BangDef {
                name: "Google".to_string(),
                url: "https://www.google.com/search?q={query}".to_string(),
            },
        );
        bangs.insert(
            "crates".to_string(),
            BangDef {
                name: "crates.io".to_string(),
                url: "https://crates.io/search?q={query}".to_string(),
            },
        );
        Self {
            bangs,
            aliases: BTreeMap::new(),
            snippets: BTreeMap::new(),
            pinned: Vec::new(),
        }
    }
}

const DEFAULT_CONFIG_TOML: &str = r#"# Cenrust custom bangs and quick-launch aliases
# Usage in launcher:
#   !gh rust        -> searches GitHub
#   !yt lo-fi       -> searches YouTube
#   !g weather      -> searches Google
#   !crates egui    -> searches crates.io
#
# Add your own bangs or quick-launch aliases below and type `reload` in Cenrust.

[bangs.gh]
name = "GitHub"
url = "https://github.com/search?q={query}"

[bangs.yt]
name = "YouTube"
url = "https://www.youtube.com/results?search_query={query}"

[bangs.g]
name = "Google"
url = "https://www.google.com/search?q={query}"

[bangs.crates]
name = "crates.io"
url = "https://crates.io/search?q={query}"

[aliases]
# mail = "https://mail.google.com"
# docs = "https://docs.rs"
"#;

pub fn config_toml_path() -> Option<PathBuf> {
    Some(config_dir()?.join("config.toml"))
}

pub fn load_or_create_bangs_config() -> BangsConfig {
    let Some(path) = config_toml_path() else {
        return BangsConfig::default();
    };

    if !path.exists() {
        let _ = fs::write(&path, DEFAULT_CONFIG_TOML);
        return BangsConfig::default();
    }

    fs::read_to_string(&path)
        .ok()
        .and_then(|raw| toml::from_str::<BangsConfig>(&raw).ok())
        .unwrap_or_default()
}

pub fn url_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len() * 2);
    for byte in input.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char);
            }
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

pub fn match_bang(trimmed: &str, cfg: &BangsConfig) -> Option<AppEntry> {
    let rest = trimmed.strip_prefix('!')?;
    let mut parts = rest.splitn(2, char::is_whitespace);
    let key = parts.next()?.trim().to_lowercase();
    let query = parts.next().unwrap_or("").trim();

    let bang = cfg.bangs.get(&key)?;
    if query.is_empty() {
        return Some(AppEntry {
            id: format!("bang:{key}:prompt"),
            name: format!("Search {} (!{key})", bang.name),
            subtitle: format!("Type your query after '!{key} '"),
            launch_target: String::new(),
            entry_type: "web".to_string(),
            icon_png: None,
        });
    }

    let url = bang.url.replace("{query}", &url_encode(query));
    Some(AppEntry {
        id: format!("bang:{key}:{query}"),
        name: format!("{}: {query}", bang.name),
        subtitle: format!("!{key} · Open in default browser"),
        launch_target: url,
        entry_type: "web".to_string(),
        icon_png: None,
    })
}

pub fn match_aliases(query_lower: &str, cfg: &BangsConfig) -> Vec<AppEntry> {
    if query_lower.is_empty() {
        return Vec::new();
    }
    cfg.aliases
        .iter()
        .filter(|(name, _)| name.to_lowercase().contains(query_lower))
        .map(|(name, target)| AppEntry {
            id: format!("alias:{name}"),
            name: name.clone(),
            subtitle: format!("Custom alias · {target}"),
            launch_target: target.clone(),
            entry_type: "web".to_string(),
            icon_png: None,
        })
        .collect()
}

pub fn match_snippets(query_lower: &str, cfg: &BangsConfig) -> Vec<AppEntry> {
    if query_lower.is_empty() {
        return Vec::new();
    }
    cfg.snippets
        .iter()
        .filter(|(name, _)| name.to_lowercase().contains(query_lower))
        .map(|(name, text)| {
            let preview: String = text.lines().next().unwrap_or("").chars().take(60).collect();
            AppEntry {
                id: format!("snippet:{name}"),
                name: name.clone(),
                subtitle: format!("Snippet · {preview}"),
                launch_target: text.clone(),
                entry_type: "dev_copy".to_string(),
                icon_png: None,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn url_encode_preserves_unreserved_and_escapes_symbols() {
        assert_eq!(url_encode("abc-123_4.5~6"), "abc-123_4.5~6");
        assert_eq!(url_encode("rust lang & docs"), "rust%20lang%20%26%20docs");
    }

    #[test]
    fn matches_snippets_case_insensitively() {
        let mut cfg = BangsConfig::default();
        cfg.snippets
            .insert("sig".to_string(), "Best regards,\nCenRust".to_string());
        let matches = match_snippets("sig", &cfg);
        assert_eq!(matches.len(), 1);
        assert_eq!(matches[0].name, "sig");
        assert!(matches[0].subtitle.contains("Best regards,"));
    }

    #[test]
    fn matches_bang_prefix_and_encodes_query() {
        let mut cfg = BangsConfig::default();
        cfg.bangs.insert(
            "g".to_string(),
            BangDef {
                name: "Example".to_string(),
                url: "https://example.com/?q={query}".to_string(),
            },
        );
        let entry = match_bang("!g rust 2024", &cfg).expect("bang should match");
        assert_eq!(entry.launch_target, "https://example.com/?q=rust%202024");
    }
}
