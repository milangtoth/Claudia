//! The app's own preferences (crab position, sound, alerts…), kept as a
//! JSON object in `~/.claudia/desktop.json`. The daemon's settings live in
//! `config.json` and go through `claudiad config` instead.

use serde_json::{Map, Value};
use std::sync::Mutex;

pub struct Prefs {
    values: Mutex<Map<String, Value>>,
}

fn path() -> std::path::PathBuf {
    crate::daemon::claudia_dir().join("desktop.json")
}

impl Prefs {
    pub fn load() -> Prefs {
        let values = std::fs::read_to_string(path())
            .ok()
            .and_then(|s| serde_json::from_str::<Value>(&s).ok())
            .and_then(|v| v.as_object().cloned())
            .unwrap_or_default();
        Prefs { values: Mutex::new(values) }
    }

    pub fn all(&self) -> Value {
        Value::Object(self.values.lock().unwrap().clone())
    }

    pub fn get(&self, key: &str) -> Option<Value> {
        self.values.lock().unwrap().get(key).cloned()
    }

    pub fn bool(&self, key: &str, default: bool) -> bool {
        self.get(key).and_then(|v| v.as_bool()).unwrap_or(default)
    }

    /// Merge `patch` (null removes a key) and save.
    pub fn update(&self, patch: &Value) {
        let mut v = self.values.lock().unwrap();
        if let Some(p) = patch.as_object() {
            for (k, val) in p {
                if val.is_null() {
                    v.remove(k);
                } else {
                    v.insert(k.clone(), val.clone());
                }
            }
        }
        let text = serde_json::to_string_pretty(&Value::Object(v.clone())).unwrap_or_default();
        let p = path();
        if let Some(dir) = p.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let tmp = p.with_extension("json.tmp");
        if std::fs::write(&tmp, text).is_ok() && std::fs::rename(&tmp, &p).is_err() {
            let _ = std::fs::remove_file(&tmp);
        }
    }

    pub fn set(&self, key: &str, value: Value) {
        self.update(&Value::Object(Map::from_iter([(key.to_string(), value)])));
    }
}
