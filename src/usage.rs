use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, RwLock};

#[derive(Clone, Default)]
pub struct UsageTracker {
    counts: Arc<RwLock<HashMap<String, u32>>>,
}

fn usage_file_path() -> Option<PathBuf> {
    let local_app_data = std::env::var_os("LOCALAPPDATA")?;
    let dir = PathBuf::from(local_app_data).join("Cenrust");
    if !dir.exists() {
        fs::create_dir_all(&dir).ok()?;
    }
    Some(dir.join("usage.json"))
}

impl UsageTracker {
    pub fn load() -> Self {
        let map = usage_file_path()
            .and_then(|path| fs::read_to_string(path).ok())
            .and_then(|raw| serde_json::from_str::<HashMap<String, u32>>(&raw).ok())
            .unwrap_or_default();

        Self {
            counts: Arc::new(RwLock::new(map)),
        }
    }

    pub fn get_count(&self, key: &str) -> u32 {
        let normalized = key.trim().to_lowercase();
        self.counts
            .read()
            .ok()
            .and_then(|guard| guard.get(&normalized).copied())
            .unwrap_or(0)
    }

    pub fn record_launch(&self, key: &str) {
        let normalized = key.trim().to_lowercase();
        if normalized.is_empty() {
            return;
        }

        let snapshot = {
            let Ok(mut guard) = self.counts.write() else {
                return;
            };
            let entry = guard.entry(normalized).or_insert(0);
            *entry = entry.saturating_add(1);
            guard.clone()
        };

        std::thread::spawn(move || {
            let Some(path) = usage_file_path() else {
                return;
            };
            if let Ok(json) = serde_json::to_string_pretty(&snapshot) {
                let tmp_path = path.with_extension("json.tmp");
                if fs::write(&tmp_path, json).is_ok() {
                    let _ = fs::rename(tmp_path, path);
                }
            }
        });
    }

    pub fn clear(&self) {
        if let Ok(mut guard) = self.counts.write() {
            guard.clear();
        }
        if let Some(path) = usage_file_path() {
            let _ = fs::remove_file(path);
        }
    }
}
