use keyring::{Entry, Error as KeyringError};
use serde::{Deserialize, Serialize};
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};

pub const KEYRING_SERVICE: &str = "mark-ai-overlay";
pub const KEYRING_USER: &str = "coarena-api-key";
pub const DEFAULT_BASE_URL: &str = "https://coarena.ai/api/v1";
pub const DEFAULT_MODEL: &str = "deepseek-v4-1-flash-1017";
pub const DEFAULT_REASONING_EFFORT: &str = "default";
pub const DEFAULT_SYSTEM_PROMPT: &str = "You are a concise, accurate visual assistant. Analyze the screenshot and provide a direct, well-structured Markdown answer with KaTeX math and fenced code blocks where appropriate.";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct HotkeyConfig {
    pub capture_full: String,
    pub capture_snip: String,
    pub toggle_visibility: String,
    pub toggle_mode: String,
    pub scroll_up: String,
    pub scroll_down: String,
    pub cancel_clear: String,
}

impl Default for HotkeyConfig {
    fn default() -> Self {
        Self {
            capture_full: "Ctrl+Alt+S".into(),
            capture_snip: "Ctrl+Alt+A".into(),
            toggle_visibility: "Ctrl+Alt+H".into(),
            toggle_mode: "Ctrl+Alt+I".into(),
            scroll_up: "Ctrl+Alt+Up".into(),
            scroll_down: "Ctrl+Alt+Down".into(),
            cancel_clear: "Ctrl+Alt+X".into(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub base_url: String,
    pub model: String,
    pub reasoning_effort: String,
    pub system_prompt: String,
    pub opacity: f64,
    pub hotkeys: HotkeyConfig,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            base_url: DEFAULT_BASE_URL.into(),
            model: DEFAULT_MODEL.into(),
            reasoning_effort: DEFAULT_REASONING_EFFORT.into(),
            system_prompt: DEFAULT_SYSTEM_PROMPT.into(),
            opacity: 0.82,
            hotkeys: HotkeyConfig::default(),
        }
    }
}

pub fn normalize_reasoning_effort(value: &str) -> String {
    match value.trim().to_ascii_lowercase().as_str() {
        "low" => "low".into(),
        "medium" => "medium".into(),
        "high" => "high".into(),
        _ => DEFAULT_REASONING_EFFORT.into(),
    }
}

pub fn clamp_opacity(value: f64) -> f64 {
    if value.is_nan() {
        return 0.82;
    }
    value.clamp(0.40, 0.95)
}

pub fn settings_path() -> Result<PathBuf, String> {
    let exe = std::env::current_exe().map_err(|e| format!("current_exe failed: {e}"))?;
    let parent = exe
        .parent()
        .ok_or_else(|| "executable has no parent directory".to_string())?;
    Ok(parent.join("settings.json"))
}

pub fn load_from_path(path: &Path) -> Settings {
    let Ok(raw) = fs::read_to_string(path) else {
        return Settings::default();
    };
    let mut parsed: Settings = serde_json::from_str(&raw).unwrap_or_default();
    parsed.opacity = clamp_opacity(parsed.opacity);
    parsed.reasoning_effort = normalize_reasoning_effort(&parsed.reasoning_effort);
    parsed
}

pub fn save_to_path(path: &Path, settings: &Settings) -> Result<Settings, String> {
    let mut normalized = settings.clone();
    normalized.opacity = clamp_opacity(normalized.opacity);
    normalized.reasoning_effort = normalize_reasoning_effort(&normalized.reasoning_effort);
    normalized.base_url = normalized.base_url.trim().trim_end_matches('/').to_string();
    if normalized.base_url.is_empty() {
        normalized.base_url = DEFAULT_BASE_URL.into();
    }
    if normalized.model.trim().is_empty() {
        normalized.model = DEFAULT_MODEL.into();
    }

    let parent = path
        .parent()
        .ok_or_else(|| "settings path has no parent".to_string())?;
    let tmp_path = parent.join("settings.json.tmp");
    let json = serde_json::to_string_pretty(&normalized)
        .map_err(|e| format!("serialize settings failed: {e}"))?;

    let write_res = (|| -> Result<(), String> {
        let mut file =
            File::create(&tmp_path).map_err(|e| format!("create tmp settings failed: {e}"))?;
        file.write_all(json.as_bytes())
            .map_err(|e| format!("write tmp settings failed: {e}"))?;
        file.sync_all()
            .map_err(|e| format!("sync tmp settings failed: {e}"))?;
        Ok(())
    })();

    if let Err(err) = write_res {
        let _ = fs::remove_file(&tmp_path);
        return Err(err);
    }

    if let Err(err) = fs::rename(&tmp_path, path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(format!("atomic rename settings failed: {err}"));
    }

    Ok(normalized)
}

pub fn load_settings_disk() -> Settings {
    match settings_path() {
        Ok(path) => load_from_path(&path),
        Err(_) => Settings::default(),
    }
}

pub fn save_settings_disk(settings: &Settings) -> Result<Settings, String> {
    let path = settings_path()?;
    save_to_path(&path, settings)
}

pub fn get_api_key_keyring() -> Result<String, String> {
    let entry =
        Entry::new(KEYRING_SERVICE, KEYRING_USER).map_err(|e| format!("keyring init failed: {e}"))?;
    match entry.get_password() {
        Ok(secret) => Ok(secret),
        Err(KeyringError::NoEntry) => Ok(String::new()),
        Err(e) => Err(format!("keyring read failed: {e}")),
    }
}

pub fn save_api_key_keyring(key: &str) -> Result<(), String> {
    let entry =
        Entry::new(KEYRING_SERVICE, KEYRING_USER).map_err(|e| format!("keyring init failed: {e}"))?;
    let trimmed = key.trim();
    if trimmed.is_empty() {
        match entry.delete_credential() {
            Ok(()) | Err(KeyringError::NoEntry) => Ok(()),
            Err(e) => Err(format!("keyring delete failed: {e}")),
        }
    } else {
        entry
            .set_password(trimmed)
            .map_err(|e| format!("keyring save failed: {e}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_dir(tag: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("mark_settings_test_{tag}_{nanos}"));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn atomic_roundtrip_and_opacity_clamp() {
        let dir = temp_dir("roundtrip");
        let path = dir.join("settings.json");

        let input = Settings {
            base_url: "https://coarena.ai/api/v1/".into(),
            model: "deepseek-v4-1-flash-1017".into(),
            reasoning_effort: "HIGH".into(),
            system_prompt: "Short".into(),
            opacity: 0.1,
            hotkeys: HotkeyConfig::default(),
        };
        let saved = save_to_path(&path, &input).unwrap();
        assert_eq!(saved.opacity, 0.40);
        assert_eq!(saved.base_url, "https://coarena.ai/api/v1");
        assert_eq!(saved.reasoning_effort, "high");
        assert!(!dir.join("settings.json.tmp").exists());

        let loaded = load_from_path(&path);
        assert_eq!(loaded, saved);

        let high = save_to_path(
            &path,
            &Settings {
                opacity: 1.5,
                reasoning_effort: "invalid".into(),
                ..saved
            },
        )
        .unwrap();
        assert_eq!(high.opacity, 0.95);
        assert_eq!(high.reasoning_effort, "default");

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn partial_json_falls_back_to_defaults() {
        let dir = temp_dir("partial");
        let path = dir.join("settings.json");
        fs::write(&path, r#"{"opacity": 0.65}"#).unwrap();
        let loaded = load_from_path(&path);
        assert_eq!(loaded.opacity, 0.65);
        assert_eq!(loaded.base_url, DEFAULT_BASE_URL);
        assert_eq!(loaded.model, "deepseek-v4-1-flash-1017");
        assert_eq!(loaded.reasoning_effort, "default");
        assert_eq!(loaded.hotkeys.capture_full, "Ctrl+Alt+S");
        let _ = fs::remove_dir_all(&dir);
    }
}
