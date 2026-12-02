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

    /// Sets `key` (`Null` removes it). Refused when the values would grow past [`MAX_BYTES`].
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

    /// Writes the values if they changed: to a temporary file, then renamed over.
    pub fn flush(&mut self, dir: &Path, id: &str) -> std::io::Result<()> {
        if !self.dirty {
            return Ok(());
        }
        fs::create_dir_all(dir)?;
        let path = dir.join(format!("{id}.json"));
        let tmp = dir.join(format!(".{id}.json.tmp"));
        let text = serde_json::to_string_pretty(&self.values).map_err(std::io::Error::other)?;
        fs::write(&tmp, text)?;
        fs::rename(&tmp, &path)?;
        self.dirty = false;
        Ok(())
    }
}
