//! Rust-owned UI state machine, ViewModels, and HTML template renderer.
//! Keeps markup, CSS delivery, state transitions, and escaping in Rust so the
//! embedded WebView layer (`ui/app.js`) stays a minimal DOM/event bridge.

use crate::markdown::escape_html;
use crate::settings::{self, HotkeyConfig, ResolvedEfforts, Settings};
use serde::Serialize;

#[derive(Debug, Clone, Default)]
pub struct UiState {
    pub show_settings: bool,
    pub streaming: bool,
    pub has_output: bool,
    pub error: Option<String>,
    pub last_markdown: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UiSnapshot {
    pub mode: &'static str,
    pub mode_label: &'static str,
    pub interactive: bool,
    pub streaming: bool,
    pub view: &'static str,
    pub show_copy_all: bool,
    pub show_clear: bool,
    pub show_stop: bool,
    pub model_chip: String,
    pub key_warning: Option<String>,
    pub mode_hint_html: String,
    pub opacity: f64,
    pub opacity_pct: String,
    pub hotkeys: HotkeyConfig,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UiBootstrapPayload {
    pub css: String,
    pub shell_html: String,
    pub state: UiSnapshot,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsOpenPayload {
    pub state: UiSnapshot,
    pub provider: String,
    pub key_label: String,
    pub key_placeholder: String,
    pub api_key: String,
    pub base_url: String,
    pub model: String,
    pub effort_options_html: String,
    pub selected_effort: String,
    pub system_prompt: String,
    pub opacity: f64,
    pub opacity_pct: String,
    pub hotkeys: HotkeyConfig,
    pub hotkey_keys: Vec<&'static str>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderSelectionPayload {
    pub provider: String,
    pub key_label: String,
    pub key_placeholder: String,
    pub api_key: String,
    pub base_url: Option<String>,
    pub model: Option<String>,
    pub effort_options_html: String,
    pub selected_effort: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EffortHtmlPayload {
    pub options_html: String,
    pub selected: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelsSyncPayload {
    pub stale: bool,
    pub datalist_html: String,
    pub effort_options_html: String,
    pub selected_effort: String,
    pub hint: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveSettingsOutcome {
    pub ok: bool,
    pub state: Option<UiSnapshot>,
    pub error: Option<String>,
    pub open_hotkeys: bool,
}

pub fn format_opacity_pct(opacity: f64) -> String {
    format!("{}%", (settings::clamp_opacity(opacity) * 100.0).round() as i64)
}

pub fn format_model_chip(model: &str, effort: &str) -> String {
    let m = model.trim();
    if m.is_empty() {
        return String::new();
    }
    let e = effort.trim();
    if !e.is_empty() && e != settings::DEFAULT_REASONING_EFFORT {
        format!("{m} · {e}")
    } else {
        m.to_string()
    }
}

pub fn render_mode_hint_html(interactive: bool, toggle_mode: &str) -> String {
    if interactive {
        "Interactive mode active · Drag header or click an action above.".to_string()
    } else {
        let key = if toggle_mode.trim().is_empty() {
            "Ctrl+Alt+I"
        } else {
            toggle_mode.trim()
        };
        format!(
            "Press <kbd>{}</kbd> for Interactive mode to drag, copy, or open Settings.",
            escape_html(key)
        )
    }
}

pub fn build_snapshot(
    ui: &UiState,
    settings: &Settings,
    interactive: bool,
    has_api_key: bool,
) -> UiSnapshot {
    let (mode, mode_label) = if interactive {
        ("interactive", "Interactive")
    } else {
        ("stealth", "Stealth")
    };

    let view = if ui.show_settings {
        "settings"
    } else if ui.error.is_some() {
        "error"
    } else if ui.has_output {
        "output"
    } else if ui.streaming {
        "loading"
    } else {
        "empty"
    };

    let key_warning = (!has_api_key).then(|| {
        format!(
            "No API key saved for {}",
            settings::provider_spec(&settings.provider).label
        )
    });

    UiSnapshot {
        mode,
        mode_label,
        interactive,
        streaming: ui.streaming,
        view,
        show_copy_all: !ui.show_settings && ui.has_output,
        show_clear: !ui.show_settings && !ui.streaming && (ui.has_output || ui.error.is_some()),
        show_stop: ui.streaming,
        model_chip: format_model_chip(&settings.model, &settings.reasoning_effort),
        key_warning,
        mode_hint_html: render_mode_hint_html(interactive, &settings.hotkeys.toggle_mode),
        opacity: settings::clamp_opacity(settings.opacity),
        opacity_pct: format_opacity_pct(settings.opacity),
        hotkeys: settings.hotkeys.clone(),
        error: ui.error.clone(),
    }
}

pub fn render_effort_options_html(resolved: &ResolvedEfforts) -> String {
    let mut out = String::with_capacity(resolved.options.len() * 48);
    for opt in &resolved.options {
        out.push_str(r#"<option value=""#);
        out.push_str(&escape_html(&opt.value));
        out.push_str(r#"">"#);
        out.push_str(&escape_html(&opt.label));
        out.push_str("</option>");
    }
    out
}

pub fn render_model_datalist_html(models: &[String]) -> String {
    let mut out = String::with_capacity(models.len() * 36);
    for id in models {
        out.push_str(r#"<option value=""#);
        out.push_str(&escape_html(id));
        out.push_str(r#""></option>"#);
    }
    out
}

pub fn is_hotkey_error(msg: &str) -> bool {
    let lower = msg.to_ascii_lowercase();
    lower.contains("shortcut") || lower.contains("register")
}

fn render_provider_options_html() -> String {
    let mut out = String::with_capacity(settings::PROVIDERS.len() * 48);
    for p in settings::PROVIDERS {
        out.push_str(r#"<option value=""#);
        out.push_str(&escape_html(p.id));
        out.push_str(r#"">"#);
        out.push_str(&escape_html(p.option_label));
        out.push_str("</option>");
    }
    out
}

fn render_hotkey_fields_html() -> String {
    let mut out = String::with_capacity(settings::HOTKEY_SPECS.len() * 180);
    for spec in settings::HOTKEY_SPECS {
        out.push_str(r#"<div><label for="hk-"#);
        out.push_str(spec.key);
        out.push_str(r#"">"#);
        out.push_str(&escape_html(spec.label));
        out.push_str(r#"</label><input id="hk-"#);
        out.push_str(spec.key);
        out.push_str(r#"" name=""#);
        out.push_str(spec.key);
        out.push_str(
            r#"" type="text" spellcheck="false" autocapitalize="none" autocorrect="off" /></div>"#,
        );
    }
    out
}

pub fn render_shell_html(initial: &Settings) -> String {
    let spec = settings::provider_spec(&initial.provider);
    let provider_options = render_provider_options_html();
    let hotkey_fields = render_hotkey_fields_html();
    let hk = &initial.hotkeys;
    let hk_full = escape_html(&hk.capture_full);
    let hk_snip = escape_html(&hk.capture_snip);
    let hk_mode = escape_html(&hk.toggle_mode);
    let hk_hide = escape_html(&hk.toggle_visibility);
    let hk_tray = escape_html(&hk.toggle_tray);
    let hk_clear = escape_html(&hk.cancel_clear);
    let opacity_pct = format_opacity_pct(initial.opacity);
    let key_label = escape_html(spec.key_label);
    let key_placeholder = escape_html(spec.key_placeholder);

    format!(
        r#"<div id="sr-announcer" class="visually-hidden" role="status" aria-live="polite" aria-atomic="true"></div>
<header data-tauri-drag-region class="app-header">
  <div data-tauri-drag-region class="header-left">
    <svg data-tauri-drag-region class="app-mark" viewBox="0 0 16 16" fill="none" aria-hidden="true">
      <rect x="2" y="2" width="12" height="12" rx="3" stroke="currentColor" stroke-width="1.5" stroke-opacity="0.55" />
      <path d="M5.5 8h5M8 5.5v5" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" />
    </svg>
    <span data-tauri-drag-region class="app-title">Mark</span>
    <button id="mode-btn" type="button" aria-pressed="false" aria-description="Switch between Stealth click-through and Interactive mode" class="mode-pill mode-stealth">
      <span class="mode-dot" aria-hidden="true"></span>
      <span id="mode-label">Stealth</span>
    </button>
    <span id="model-chip" data-tauri-drag-region class="model-chip" hidden></span>
  </div>
  <div class="header-actions">
    <span id="streaming-badge" class="streaming-badge" hidden>
      <span class="pulse-dot" aria-hidden="true"></span>
      Live
    </span>
    <button id="stop-btn" type="button" aria-label="Stop stream" class="icon-btn icon-btn-stop" hidden>
      <svg viewBox="0 0 24 24" fill="currentColor" aria-hidden="true"><rect x="6" y="6" width="12" height="12" rx="2"></rect></svg>
    </button>
    <button id="copy-all-btn" type="button" aria-label="Copy answer as Markdown" class="icon-btn" hidden>
      <svg id="icon-copy" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
        <rect x="9" y="9" width="13" height="13" rx="2" ry="2"></rect>
        <path d="M5 15H4a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h9a2 2 0 0 1 2 2v1"></path>
      </svg>
      <svg id="icon-check" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.25" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true" hidden>
        <polyline points="20 6 9 17 4 12"></polyline>
      </svg>
    </button>
    <button id="clear-btn" type="button" aria-label="Clear output" class="icon-btn" hidden>
      <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
        <polyline points="3 6 5 6 21 6"></polyline>
        <path d="M19 6l-1 14a2 2 0 0 1-2 2H8a2 2 0 0 1-2-2L5 6"></path>
        <path d="M10 11v6"></path>
        <path d="M14 11v6"></path>
        <path d="M9 6V4a1 1 0 0 1 1-1h4a1 1 0 0 1 1 1v2"></path>
      </svg>
    </button>
    <button id="settings-btn" type="button" aria-label="Open settings" aria-expanded="false" aria-controls="settings-panel" class="icon-btn">
      <svg id="icon-gear" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
        <circle cx="12" cy="12" r="3"></circle>
        <path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 1 1-4 0v-.09A1.65 1.65 0 0 0 9 19.4a1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 1 1 0-4h.09A1.65 1.65 0 0 0 4.6 9a1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06a1.65 1.65 0 0 0 1.82.33H9a1.65 1.65 0 0 0 1-1.51V3a2 2 0 1 1 4 0v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82V9c.26.6.77 1 1.42 1H21a2 2 0 1 1 0 4h-.09a1.65 1.65 0 0 0-1.51 1z"></path>
      </svg>
      <svg id="icon-close" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" aria-hidden="true" hidden>
        <line x1="18" y1="6" x2="6" y2="18"></line>
        <line x1="6" y1="6" x2="18" y2="18"></line>
      </svg>
    </button>
  </div>
</header>
<div class="main-wrap">
  <main id="scroll-area" class="overlay-scroll app-main">
    <form id="settings-panel" class="settings-form" aria-labelledby="settings-heading" hidden>
      <div class="settings-head">
        <h1 id="settings-heading" class="settings-title" tabindex="-1">Settings</h1>
        <p class="settings-sub">Portable config · keys stored in Credential Manager</p>
      </div>
      <section class="settings-card" aria-labelledby="sec-provider">
        <h2 id="sec-provider" class="section-heading">Provider &amp; Model</h2>
        <div class="field">
          <label for="provider">Provider</label>
          <select id="provider" name="provider" class="brand-select">{provider_options}</select>
        </div>
        <div class="field">
          <label id="api-key-label" for="api-key">{key_label}</label>
          <div class="input-row">
            <input id="api-key" name="apiKey" type="password" placeholder="{key_placeholder}" aria-describedby="api-key-hint" autocomplete="off" spellcheck="false" autocapitalize="none" autocorrect="off" />
            <button id="toggle-key" type="button" aria-label="Show API key" aria-pressed="false" class="eye-btn">
              <svg id="icon-eye" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                <path d="M1 12s4-8 11-8 11 8 11 8-4 8-11 8-11-8-11-8z"></path>
                <circle cx="12" cy="12" r="3"></circle>
              </svg>
              <svg id="icon-eye-off" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true" hidden>
                <path d="M17.94 17.94A10.07 10.07 0 0 1 12 20c-7 0-11-8-11-8a18.45 18.45 0 0 1 5.06-5.94M9.9 4.24A9.12 9.12 0 0 1 12 4c7 0 11 8 11 8a18.5 18.5 0 0 1-2.16 3.19m-6.72-1.07a3 3 0 1 1-4.24-4.24"></path>
                <line x1="1" y1="1" x2="23" y2="23"></line>
              </svg>
            </button>
          </div>
          <p id="api-key-hint" class="field-hint">Stored only in Windows Credential Manager for this provider.</p>
        </div>
        <div class="field">
          <label for="base-url">Base URL <span class="req-mark" aria-hidden="true">*</span></label>
          <input id="base-url" name="baseUrl" type="url" required data-error="base-url-error" spellcheck="false" autocapitalize="none" autocorrect="off" />
          <p id="base-url-error" class="field-error">Enter a valid http:// or https:// URL.</p>
        </div>
        <div class="field">
          <div class="label-row">
            <label for="model">Model <span class="req-mark" aria-hidden="true">*</span></label>
            <button id="sync-efforts-btn" type="button" class="link-btn">Sync models</button>
          </div>
          <input id="model" name="model" type="text" list="model-list" required data-error="model-error" spellcheck="false" autocapitalize="none" autocorrect="off" />
          <datalist id="model-list"></datalist>
          <p id="model-error" class="field-error">Model ID is required.</p>
        </div>
        <div class="field">
          <label for="reasoning-effort">Reasoning Effort</label>
          <select id="reasoning-effort" name="reasoningEffort" class="brand-select"></select>
          <p id="effort-hint" role="status" class="field-hint" hidden></p>
        </div>
      </section>
      <section class="settings-card" aria-labelledby="sec-appearance">
        <h2 id="sec-appearance" class="section-heading">Behavior &amp; Appearance</h2>
        <div class="field">
          <label for="system-prompt">System Prompt</label>
          <textarea id="system-prompt" name="systemPrompt" rows="3" class="overlay-scroll auto-grow"></textarea>
        </div>
        <div class="field">
          <div class="label-row">
            <label for="opacity-slider">Window Opacity</label>
            <span id="opacity-value" class="value-badge tabular-nums">{opacity_pct}</span>
          </div>
          <input id="opacity-slider" name="opacity" type="range" min="0.40" max="0.95" step="0.01" value="0.82" class="brand-slider" />
        </div>
      </section>
      <details id="hotkeys-details" class="settings-card disclosure-card">
        <summary class="disclosure-summary">
          <span class="disclosure-chevron" aria-hidden="true"></span>
          <span>Global Hotkeys</span>
          <span class="summary-meta">{hotkey_count} shortcuts</span>
        </summary>
        <div class="disclosure-body">
          <div class="label-row disclosure-meta-row">
            <span class="field-hint">Format: Ctrl+Alt+Key</span>
            <button id="reset-hotkeys-btn" type="button" class="link-btn">Reset defaults</button>
          </div>
          <div id="hotkeys-grid" class="hotkeys-grid">{hotkey_fields}</div>
        </div>
      </details>
      <p id="settings-status" role="alert" class="status-msg" hidden></p>
      <div class="form-actions">
        <button id="cancel-settings" type="button" class="btn-secondary">Cancel</button>
        <button id="save-settings" type="submit" class="btn-primary">Save changes</button>
      </div>
    </form>
    <div id="error-box" role="alert" class="error-box" hidden>
      <div class="error-head">
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
          <path d="M10.29 3.86 1.82 18a2 2 0 0 0 1.71 3h16.94a2 2 0 0 0 1.71-3L13.71 3.86a2 2 0 0 0-3.42 0z"></path>
          <line x1="12" y1="9" x2="12" y2="13"></line>
          <line x1="12" y1="17" x2="12.01" y2="17"></line>
        </svg>
        <span>Error</span>
      </div>
      <p id="error-text" class="error-text"></p>
      <div class="error-actions">
        <button id="error-settings-btn" type="button" class="btn-secondary btn-sm">Open Settings</button>
        <button id="error-dismiss-btn" type="button" class="btn-ghost btn-sm">Dismiss</button>
      </div>
    </div>
    <div id="loading-state" class="loading-state" hidden>
      <progress class="loading-spinner" aria-label="Analyzing screenshot"></progress>
      <span class="loading-title">Analyzing screenshot…</span>
      <span id="loading-model" class="loading-sub" hidden></span>
    </div>
    <article id="output" class="markdown-body" aria-label="AI response" hidden></article>
    <section id="empty-state" class="empty-state" aria-labelledby="empty-title">
      <div class="empty-emblem" aria-hidden="true">
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
          <path d="M4 8V6a2 2 0 0 1 2-2h2"></path>
          <path d="M16 4h2a2 2 0 0 1 2 2v2"></path>
          <path d="M20 16v2a2 2 0 0 1-2 2h-2"></path>
          <path d="M8 20H6a2 2 0 0 1-2-2v-2"></path>
          <circle cx="12" cy="12" r="2.5"></circle>
        </svg>
      </div>
      <h1 id="empty-title" class="empty-title">Ready to capture</h1>
      <div id="key-warning" class="setup-banner" hidden>
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
          <circle cx="12" cy="12" r="10"></circle>
          <line x1="12" y1="8" x2="12" y2="12"></line>
          <line x1="12" y1="16" x2="12.01" y2="16"></line>
        </svg>
        <span id="key-warning-text">No API key saved</span>
        <button id="setup-key-btn" type="button" class="btn-inline-accent">Add key</button>
      </div>
      <div class="quick-actions">
        <button id="action-full" type="button" class="quick-card">
          <span class="quick-card-head">
            <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
              <rect x="2" y="3" width="20" height="14" rx="2"></rect>
              <line x1="8" y1="21" x2="16" y2="21"></line>
              <line x1="12" y1="17" x2="12" y2="21"></line>
            </svg>
            <span class="quick-card-title">Full Monitor</span>
          </span>
          <kbd id="hint-full">{hk_full}</kbd>
        </button>
        <button id="action-snip" type="button" class="quick-card">
          <span class="quick-card-head">
            <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
              <path d="M6 2v14a2 2 0 0 0 2 2h14"></path>
              <path d="M18 22V8a2 2 0 0 0-2-2H2"></path>
            </svg>
            <span class="quick-card-title">Region Snip</span>
          </span>
          <kbd id="hint-snip">{hk_snip}</kbd>
        </button>
      </div>
      <p id="empty-mode-hint" class="empty-sub">Press <kbd id="hint-mode">{hk_mode}</kbd> for Interactive mode to drag, copy, or open Settings.</p>
    </section>
  </main>
  <button id="jump-bottom-btn" type="button" class="jump-bottom-btn" aria-label="Jump to latest output" hidden>
    <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
      <polyline points="6 9 12 15 18 9"></polyline>
    </svg>
    <span>Latest</span>
  </button>
</div>
<footer class="app-footer">
  <span class="foot-item"><kbd id="foot-full-key">{hk_full}</kbd><span class="foot-label">Full</span></span>
  <span class="foot-item"><kbd id="foot-snip-key">{hk_snip}</kbd><span class="foot-label">Snip</span></span>
  <span class="foot-item"><kbd id="foot-mode-key">{hk_mode}</kbd><span class="foot-label">Mode</span></span>
  <span class="foot-item"><kbd id="foot-hide-key">{hk_hide}</kbd><span class="foot-label">Hide</span></span>
  <span class="foot-item"><kbd id="foot-tray-key">{hk_tray}</kbd><span class="foot-label">Tray</span></span>
  <span class="foot-item"><kbd id="foot-clear-key">{hk_clear}</kbd><span class="foot-label">Clear</span></span>
</footer>"#,
        hotkey_count = settings::HOTKEY_SPECS.len(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::EffortOption;

    #[test]
    fn snapshot_view_precedence_and_action_flags() {
        let s = Settings {
            reasoning_effort: "high".into(),
            ..Default::default()
        };
        let mut ui = UiState::default();

        let empty = build_snapshot(&ui, &s, false, false);
        assert_eq!(empty.view, "empty");
        assert_eq!(empty.mode, "stealth");
        assert_eq!(empty.mode_label, "Stealth");
        assert!(!empty.show_copy_all);
        assert!(!empty.show_clear);
        assert!(!empty.show_stop);
        assert_eq!(empty.model_chip, "deepseek-v4.1-flash-1214 · high");
        assert_eq!(empty.key_warning.as_deref(), Some("No API key saved for Hexide"));
        assert!(empty.mode_hint_html.contains("<kbd>Ctrl+Alt+I</kbd>"));

        ui.streaming = true;
        let loading = build_snapshot(&ui, &s, true, true);
        assert_eq!(loading.view, "loading");
        assert_eq!(loading.mode, "interactive");
        assert!(loading.show_stop);
        assert!(!loading.show_clear);
        assert!(loading.key_warning.is_none());
        assert!(loading.mode_hint_html.starts_with("Interactive mode active"));

        ui.has_output = true;
        let out = build_snapshot(&ui, &s, true, true);
        assert_eq!(out.view, "output");
        assert!(out.show_copy_all);
        assert!(!out.show_clear);

        ui.streaming = false;
        let done = build_snapshot(&ui, &s, true, true);
        assert!(done.show_clear);

        ui.error = Some("boom".into());
        let err = build_snapshot(&ui, &s, true, true);
        assert_eq!(err.view, "error");
        assert!(err.show_clear);

        ui.show_settings = true;
        let cfg = build_snapshot(&ui, &s, true, true);
        assert_eq!(cfg.view, "settings");
        assert!(!cfg.show_copy_all);
        assert!(!cfg.show_clear);
    }

    #[test]
    fn render_shell_html_contains_all_providers_hotkeys_and_escapes_values() {
        let mut s = Settings::default();
        s.hotkeys.capture_full = r#"<script>"x"</script>"#.into();
        let html = render_shell_html(&s);

        for p in settings::PROVIDERS {
            assert!(html.contains(&format!(r#"<option value="{}">"#, p.id)));
        }
        for spec in settings::HOTKEY_SPECS {
            assert!(html.contains(&format!(r#"id="hk-{}""#, spec.key)));
        }
        assert!(!html.contains("<script>"));
        assert!(html.contains("&lt;script&gt;&quot;x&quot;&lt;/script&gt;"));
        assert!(html.contains(r#"id="settings-panel""#));
        assert!(html.contains(r#"class="app-footer""#));
    }

    #[test]
    fn render_fragments_escape_html_and_detect_hotkey_errors() {
        let efforts = ResolvedEfforts {
            options: vec![EffortOption {
                value: r#"a"b"#.into(),
                label: "<b>High</b>".into(),
            }],
            selected: r#"a"b"#.into(),
            from_api: true,
        };
        let eff_html = render_effort_options_html(&efforts);
        assert_eq!(
            eff_html,
            r#"<option value="a&quot;b">&lt;b&gt;High&lt;/b&gt;</option>"#
        );

        let dl_html = render_model_datalist_html(&[r#"m"1<x>"#.into()]);
        assert_eq!(dl_html, r#"<option value="m&quot;1&lt;x&gt;"></option>"#);

        assert!(is_hotkey_error("duplicate shortcut 'Ctrl+Alt+S'"));
        assert!(is_hotkey_error("Register Full Capture failed"));
        assert!(!is_hotkey_error("HTTP 502: bad gateway"));
    }

    #[test]
    fn release_index_html_and_csp_preserve_stylesheet_injection() {
        let html = include_str!("../../ui/index.html");
        let lower = html.to_ascii_lowercase();
        assert!(
            !lower.contains("<style"),
            "ui/index.html must not contain inline <style> tags; Tauri injects a style-src nonce that disables 'unsafe-inline'"
        );
        for seg in lower.split("<script").skip(1) {
            let (attrs, rest) = seg.split_once('>').expect("unclosed <script tag");
            let body = rest
                .split_once("</script>")
                .map(|(b, _)| b.trim())
                .expect("missing </script>");
            assert!(
                attrs.contains("src=") && body.is_empty(),
                "ui/index.html must only use external scripts without inline bodies"
            );
        }

        let conf = include_str!("../tauri.conf.json");
        assert!(conf.contains("style-src 'self' 'unsafe-inline'"));
        assert!(conf.contains("style-src-attr 'unsafe-inline'"));
        assert!(conf.contains("script-src 'self'"));
    }
}
