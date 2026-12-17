use keyring::{Entry, Error as KeyringError};
use serde::{Deserialize, Serialize};
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};

pub const KEYRING_SERVICE: &str = "mark-ai-overlay";
pub const KEYRING_USER_HEXIDE: &str = "hexide-api-key";
pub const KEYRING_USER_EIDE: &str = "eide-api-key";
pub const KEYRING_USER_COARENA: &str = "coarena-api-key";
pub const KEYRING_USER_CUSTOM: &str = "custom-api-key";
pub const DEFAULT_PROVIDER: &str = "hexide";
pub const HEXIDE_BASE_URL: &str = "https://gateway.hexide.fun/v1";
pub const HEXIDE_DEFAULT_MODEL: &str = "deepseek-v4.1-flash-1214";
pub const EIDE_BASE_URL: &str = "https://api.eide.pro/v1";
pub const EIDE_DEFAULT_MODEL: &str = "deepseek-v4.1-flash-1214-uncensored";
pub const COARENA_BASE_URL: &str = "https://coarena.ai/api/v1";
pub const COARENA_DEFAULT_MODEL: &str = "deepseek-v4-1-flash-1017";
pub const DEFAULT_BASE_URL: &str = HEXIDE_BASE_URL;
pub const DEFAULT_MODEL: &str = HEXIDE_DEFAULT_MODEL;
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
    pub toggle_tray: String,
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
            toggle_tray: "Ctrl+Alt+T".into(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub provider: String,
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
            provider: DEFAULT_PROVIDER.into(),
            base_url: DEFAULT_BASE_URL.into(),
            model: DEFAULT_MODEL.into(),
            reasoning_effort: DEFAULT_REASONING_EFFORT.into(),
            system_prompt: DEFAULT_SYSTEM_PROMPT.into(),
            opacity: 0.82,
            hotkeys: HotkeyConfig::default(),
        }
    }
}

pub fn normalize_provider(value: &str) -> String {
    match value.trim().to_ascii_lowercase().as_str() {
        "hexide" => "hexide".into(),
        "eide" => "eide".into(),
        "coarena" => "coarena".into(),
        "custom" => "custom".into(),
        _ => DEFAULT_PROVIDER.into(),
    }
}

pub fn infer_provider_from_url(base_url: &str) -> String {
    let lower = base_url.trim().to_ascii_lowercase();
    if lower.contains("hexide.fun") {
        "hexide".into()
    } else if lower.contains("coarena.ai") {
        "coarena".into()
    } else if lower.contains("eide.pro") {
        "eide".into()
    } else if !lower.is_empty() {
        "custom".into()
    } else {
        DEFAULT_PROVIDER.into()
    }
}

pub fn provider_defaults(provider: &str) -> (&'static str, &'static str) {
    match provider {
        "eide" => (EIDE_BASE_URL, EIDE_DEFAULT_MODEL),
        "coarena" => (COARENA_BASE_URL, COARENA_DEFAULT_MODEL),
        _ => (HEXIDE_BASE_URL, HEXIDE_DEFAULT_MODEL),
    }
}

pub fn provider_display_name(provider: &str) -> &'static str {
    match provider {
        "hexide" => "Hexide",
        "eide" => "eide.pro",
        "coarena" => "CoArena",
        _ => "Custom provider",
    }
}

pub fn keyring_user_for_provider(provider: &str) -> &'static str {
    match provider {
        "hexide" => KEYRING_USER_HEXIDE,
        "eide" => KEYRING_USER_EIDE,
        "coarena" => KEYRING_USER_COARENA,
        _ => KEYRING_USER_CUSTOM,
    }
}

pub fn normalize_reasoning_effort(value: &str) -> String {
    match value.trim().to_ascii_lowercase().as_str() {
        "none" => "none".into(),
        "minimal" => "minimal".into(),
        "low" => "low".into(),
        "medium" => "medium".into(),
        "high" => "high".into(),
        "xhigh" => "xhigh".into(),
        "max" => "max".into(),
        "ultra" => "ultra".into(),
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
    let Ok(val) = serde_json::from_str::<serde_json::Value>(&raw) else {
        return Settings::default();
    };
    let has_provider = val
        .as_object()
        .map(|o| o.contains_key("provider"))
        .unwrap_or(false);
    let mut parsed: Settings = serde_json::from_value(val).unwrap_or_default();
    parsed.provider = if has_provider {
        normalize_provider(&parsed.provider)
    } else {
        infer_provider_from_url(&parsed.base_url)
    };
    parsed.opacity = clamp_opacity(parsed.opacity);
    parsed.reasoning_effort = normalize_reasoning_effort(&parsed.reasoning_effort);
    parsed
}

pub fn save_to_path(path: &Path, settings: &Settings) -> Result<Settings, String> {
    let mut normalized = settings.clone();
    normalized.provider = normalize_provider(&normalized.provider);
    let (def_url, def_model) = provider_defaults(&normalized.provider);
    normalized.opacity = clamp_opacity(normalized.opacity);
    normalized.reasoning_effort = normalize_reasoning_effort(&normalized.reasoning_effort);
    normalized.base_url = normalized.base_url.trim().trim_end_matches('/').to_string();
    if normalized.base_url.is_empty() {
        normalized.base_url = def_url.into();
    }
    if normalized.model.trim().is_empty() {
        normalized.model = def_model.into();
    } else {
        normalized.model = normalized.model.trim().to_string();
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

pub fn get_api_key_for_provider(provider: &str) -> Result<String, String> {
    let entry = Entry::new(KEYRING_SERVICE, keyring_user_for_provider(provider))
        .map_err(|e| format!("keyring init failed: {e}"))?;
    match entry.get_password() {
        Ok(secret) => Ok(secret),
        Err(KeyringError::NoEntry) => Ok(String::new()),
        Err(e) => Err(format!("keyring read failed: {e}")),
    }
}

pub fn save_api_key_for_provider(provider: &str, key: &str) -> Result<(), String> {
    let entry = Entry::new(KEYRING_SERVICE, keyring_user_for_provider(provider))
        .map_err(|e| format!("keyring init failed: {e}"))?;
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
            provider: "eide".into(),
            base_url: "https://api.eide.pro/v1/".into(),
            model: "deepseek-v4.1-flash-1214-uncensored".into(),
            reasoning_effort: "XHIGH".into(),
            system_prompt: "Short".into(),
            opacity: 0.1,
            hotkeys: HotkeyConfig::default(),
        };
        let saved = save_to_path(&path, &input).unwrap();
        assert_eq!(saved.provider, "eide");
        assert_eq!(saved.opacity, 0.40);
        assert_eq!(saved.base_url, "https://api.eide.pro/v1");
        assert_eq!(saved.reasoning_effort, "xhigh");
        assert_eq!(saved.hotkeys.toggle_tray, "Ctrl+Alt+T");
        assert!(!dir.join("settings.json.tmp").exists());

        let loaded = load_from_path(&path);
        assert_eq!(loaded, saved);

        let mut custom_hk = saved.hotkeys.clone();
        custom_hk.toggle_tray = "Ctrl+Alt+Y".into();
        let custom_saved = save_to_path(
            &path,
            &Settings {
                hotkeys: custom_hk,
                ..saved.clone()
            },
        )
        .unwrap();
        assert_eq!(custom_saved.hotkeys.toggle_tray, "Ctrl+Alt+Y");
        assert_eq!(load_from_path(&path).hotkeys.toggle_tray, "Ctrl+Alt+Y");

        for effort in ["none", "minimal", "low", "medium", "high", "xhigh", "max", "ultra"] {
            assert_eq!(normalize_reasoning_effort(&effort.to_ascii_uppercase()), effort);
        }

        let coarena = save_to_path(
            &path,
            &Settings {
                provider: "coarena".into(),
                base_url: String::new(),
                model: String::new(),
                opacity: 1.5,
                reasoning_effort: "invalid".into(),
                ..saved
            },
        )
        .unwrap();
        assert_eq!(coarena.provider, "coarena");
        assert_eq!(coarena.base_url, COARENA_BASE_URL);
        assert_eq!(coarena.model, COARENA_DEFAULT_MODEL);
        assert_eq!(coarena.opacity, 0.95);
        assert_eq!(coarena.reasoning_effort, "default");

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn partial_json_falls_back_to_defaults() {
        let dir = temp_dir("partial");
        let path = dir.join("settings.json");
        fs::write(&path, r#"{"opacity": 0.65}"#).unwrap();
        let loaded = load_from_path(&path);
        assert_eq!(loaded.opacity, 0.65);
        assert_eq!(loaded.provider, "hexide");
        assert_eq!(loaded.base_url, "https://gateway.hexide.fun/v1");
        assert_eq!(loaded.model, "deepseek-v4.1-flash-1214");
        assert_eq!(loaded.reasoning_effort, "default");
        assert_eq!(loaded.hotkeys.capture_full, "Ctrl+Alt+S");
        assert_eq!(loaded.hotkeys.toggle_tray, "Ctrl+Alt+T");

        let legacy_hk_path = dir.join("legacy_hk.json");
        fs::write(
            &legacy_hk_path,
            r#"{"hotkeys": {"captureFull": "Ctrl+Alt+S", "cancelClear": "Ctrl+Alt+X"}}"#,
        )
        .unwrap();
        let legacy_hk = load_from_path(&legacy_hk_path);
        assert_eq!(legacy_hk.hotkeys.capture_full, "Ctrl+Alt+S");
        assert_eq!(legacy_hk.hotkeys.cancel_clear, "Ctrl+Alt+X");
        assert_eq!(legacy_hk.hotkeys.toggle_tray, "Ctrl+Alt+T");

        let legacy_path = dir.join("legacy.json");
        fs::write(&legacy_path, r#"{"baseUrl": "https://coarena.ai/api/v1"}"#).unwrap();
        let legacy = load_from_path(&legacy_path);
        assert_eq!(legacy.provider, "coarena");

        let eide_path = dir.join("eide.json");
        fs::write(&eide_path, r#"{"baseUrl": "https://api.eide.pro/v1"}"#).unwrap();
        let eide = load_from_path(&eide_path);
        assert_eq!(eide.provider, "eide");

        let _ = fs::remove_dir_all(&dir);
    }
}
