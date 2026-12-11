//! A plugin's saved values: one JSON object per plugin, `<dir>/<id>.json`, written when changed.

use std::fs;
use std::path::Path;

use serde_json::{Map, Value};

/// The most bytes one plugin's values may take, as JSON.
pub const MAX_BYTES: usize = 1 << 20;

#[derive(Debug, Default)]
pub struct PluginStore {
    values: Map<String, Value>,
    dirty: bool,
}

impl PluginStore {
    /// The values saved for plugin `id` under `dir`; none if there's no dir, file or valid JSON.
    pub fn open(dir: Option<&Path>, id: &str) -> Self {
        let values = dir
            .and_then(|d| fs::read_to_string(d.join(format!("{id}.json"))).ok())
            .and_then(|text| serde_json::from_str::<Value>(&text).ok())
            .and_then(|v| match v {
                Value::Object(map) => Some(map),
                _ => None,
            })
            .unwrap_or_default();
        Self { values, dirty: false }
    }

    pub fn get(&self, key: &str) -> Option<Value> {
        self.values.get(key).cloned()
    }

    /// Sets `key` (`Null` removes it). Refused when the values would grow past `MAX_BYTES`.
    pub fn set(&mut self, key: &str, value: Value) -> Result<(), String> {
        let old = if value.is_null() { self.values.remove(key) } else { self.values.insert(key.to_owned(), value.clone()) };
        if serde_json::to_vec(&self.values).map_or(usize::MAX, |b| b.len()) > MAX_BYTES {
            match old {
                Some(v) => self.values.insert(key.to_owned(), v),
                None => self.values.remove(key),
            };
            return Err(format!("plugin data is limited to {} KiB", MAX_BYTES / 1024));
        }
        if old.as_ref() != Some(&value) {
            self.dirty = true;
        }
        Ok(())
    }

    /// Writes the values if they changed ([`sleipnir_settings::durable::write`]).
    pub fn flush(&mut self, dir: &Path, id: &str) -> std::io::Result<()> {
        if !self.dirty {
            return Ok(());
        }
        fs::create_dir_all(dir)?;
        let text = serde_json::to_string_pretty(&self.values).map_err(std::io::Error::other)?;
        sleipnir_settings::durable::write(&dir.join(format!("{id}.json")), text.as_bytes())?;
        self.dirty = false;
        Ok(())
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn plugin_store_flush_is_durable() {
        let dir = std::env::temp_dir().join(format!("sleipnir-plugin-store-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        // A stale temp file of the old fixed name, as a crash mid-write would leave.
        fs::create_dir(dir.join(".demo.json.tmp")).unwrap();

        let mut store = PluginStore::open(Some(&dir), "demo");
        store.set("a", json!(1)).unwrap();
        store.flush(&dir, "demo").unwrap();
        store.set("b", json!("two")).unwrap();
        store.flush(&dir, "demo").unwrap();

        let saved = PluginStore::open(Some(&dir), "demo");
        assert_eq!(saved.get("a"), Some(json!(1)));
        assert_eq!(saved.get("b"), Some(json!("two")));
        let mut names: Vec<String> = fs::read_dir(&dir).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
        names.sort();
        assert_eq!(names, [".demo.json.tmp", "demo.json"], "no temp file of its own left");
        let _ = fs::remove_dir_all(&dir);
    }
}
