//! API keys for the assistant. They stay out of preferences.json.

use std::path::PathBuf;

use serde_json::{Map, Value};

const FILE_NAME: &str = "ai-secrets.json";

/// Key for `provider`, from the environment first, then the secrets file.
pub fn api_key(provider: &str) -> String {
    if let Ok(value) = std::env::var("APRINT_AI_API_KEY") {
        if !value.is_empty() {
            return value;
        }
    }
    read_map()
        .get(provider)
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string()
}

/// Writes `key` for `provider`. An empty key removes that provider.
pub fn set_api_key(provider: &str, key: &str) {
    if provider.is_empty() || provider == "off" {
        return;
    }
    let mut map = read_map();
    if key.is_empty() {
        map.remove(provider);
    } else {
        map.insert(provider.into(), Value::String(key.into()));
    }
    let _ = write_map(&map);
}

fn read_map() -> Map<String, Value> {
    let Some(path) = secrets_path() else {
        return Map::new();
    };
    let Ok(text) = std::fs::read_to_string(path) else {
        return Map::new();
    };
    match serde_json::from_str::<Value>(&text) {
        Ok(Value::Object(map)) => map,
        _ => Map::new(),
    }
}

fn write_map(map: &Map<String, Value>) -> bool {
    let Some(path) = secrets_path() else {
        return false;
    };
    let Some(parent) = path.parent() else {
        return false;
    };
    if std::fs::create_dir_all(parent).is_err() {
        return false;
    }
    let mut text =
        serde_json::to_string_pretty(&Value::Object(map.clone())).unwrap_or_else(|_| "{}".into());
    text.push('\n');
    if std::fs::write(&path, text).is_err() {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600));
    }
    true
}

fn secrets_path() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_CONFIG_HOME").filter(|value| !value.is_empty());
    let base = base
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))?;
    Some(base.join("aprint-studio").join(FILE_NAME))
}
