mod ai;
mod capture;
mod markdown;
mod settings;
mod snip;
mod stealth;
mod ui;
mod ui_style;

use settings::{HotkeyConfig, Settings};
use std::collections::HashMap;
use std::str::FromStr;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Mutex;
use tauri::menu::{MenuBuilder, MenuItemBuilder};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};
use tokio::task::AbortHandle;

const TRAY_ID: &str = "mark-tray";

pub struct AppState {
    pub settings: Mutex<Settings>,
    pub interactive: AtomicBool,
    pub active_stream: Mutex<Option<AbortHandle>>,
    pub stream_gen: AtomicU64,
    pub snip_escape_registered: AtomicBool,
    pub tray_visible: AtomicBool,
    pub discovered_efforts: Mutex<HashMap<String, Vec<String>>>,
    pub sync_gen: AtomicU64,
    pub ui: Mutex<ui::UiState>,
    pub has_api_key: AtomicBool,
}

pub(crate) fn current_ui_snapshot(app: &AppHandle) -> ui::UiSnapshot {
    let state = app.state::<AppState>();
    let settings = state
        .settings
        .lock()
        .map(|s| s.clone())
        .unwrap_or_default();
    let interactive = state.interactive.load(Ordering::SeqCst);
    let has_api_key = state.has_api_key.load(Ordering::SeqCst);
    let ui_guard = state.ui.lock();
    match ui_guard {
        Ok(u) => ui::build_snapshot(&u, &settings, interactive, has_api_key),
        Err(_) => ui::build_snapshot(&ui::UiState::default(), &settings, interactive, has_api_key),
    }
}

pub(crate) fn emit_ui_state(app: &AppHandle) {
    let _ = app.emit("ui-state", current_ui_snapshot(app));
}

pub(crate) fn set_ui_error(app: &AppHandle, err: String) {
    let state = app.state::<AppState>();
    if let Ok(mut u) = state.ui.lock() {
        u.streaming = false;
        u.error = Some(err);
    }
    emit_ui_state(app);
}

pub(crate) fn set_stream_started(app: &AppHandle) {
    let state = app.state::<AppState>();
    if let Ok(mut u) = state.ui.lock() {
        u.show_settings = false;
        u.streaming = true;
        u.has_output = false;
        u.error = None;
        u.last_markdown.clear();
    }
    let _ = app.emit("ai-start", ());
    emit_ui_state(app);
}

pub(crate) fn set_stream_markdown(app: &AppHandle, full_md: &str, html: String) {
    let state = app.state::<AppState>();
    let became_non_empty = if let Ok(mut u) = state.ui.lock() {
        let was_empty = !u.has_output;
        u.last_markdown.clear();
        u.last_markdown.push_str(full_md);
        u.has_output = !html.is_empty();
        was_empty && u.has_output
    } else {
        false
    };
    let _ = app.emit("ai-html", html);
    if became_non_empty {
        emit_ui_state(app);
    }
}

pub(crate) fn set_stream_finished(app: &AppHandle) {
    let state = app.state::<AppState>();
    if let Ok(mut u) = state.ui.lock() {
        u.streaming = false;
    }
    let _ = app.emit("ai-done", ());
    emit_ui_state(app);
}

pub(crate) fn set_stream_cleared(app: &AppHandle) {
    let state = app.state::<AppState>();
    if let Ok(mut u) = state.ui.lock() {
        u.streaming = false;
        u.has_output = false;
        u.error = None;
        u.last_markdown.clear();
    }
    let _ = app.emit("ai-clear", ());
    emit_ui_state(app);
}

pub fn normalize_shortcut(raw: &str) -> String {
    raw.split('+')
        .map(|part| match part.trim() {
            "Up" | "up" => "ArrowUp".to_string(),
            "Down" | "down" => "ArrowDown".to_string(),
            "Left" | "left" => "ArrowLeft".to_string(),
            "Right" | "right" => "ArrowRight".to_string(),
            "Esc" | "esc" => "Escape".to_string(),
            other => other.to_string(),
        })
        .collect::<Vec<_>>()
        .join("+")
}

fn parse_shortcut(raw: &str, label: &str) -> Result<Shortcut, String> {
    let normalized = normalize_shortcut(raw);
    Shortcut::from_str(&normalized)
        .map_err(|e| format!("invalid shortcut for {label} ('{raw}'): {e}"))
}

pub(crate) fn register_snip_escape(app: &AppHandle) {
    let Ok(esc) = Shortcut::from_str("Escape") else {
        return;
    };
    let gs = app.global_shortcut();
    if gs.is_registered(esc) {
        return;
    }
    if gs
        .on_shortcut(esc, |_app, _, event| {
            if event.state == ShortcutState::Pressed {
                snip::cancel_active_snip();
            }
        })
        .is_ok()
    {
        app.state::<AppState>()
            .snip_escape_registered
            .store(true, Ordering::SeqCst);
    }
}

pub(crate) fn unregister_snip_escape(app: &AppHandle) {
    let state = app.state::<AppState>();
    if !state.snip_escape_registered.swap(false, Ordering::SeqCst) {
        return;
    }
    if let Ok(esc) = Shortcut::from_str("Escape") {
        let _ = app.global_shortcut().unregister(esc);
    }
}

fn toggle_main_visibility(app: &AppHandle) {
    let state = app.state::<AppState>();
    let Some(main_win) = app.get_webview_window("main") else {
        return;
    };
    if main_win.is_visible().unwrap_or(false) {
        let _ = stealth::hide_window(&main_win);
    } else {
        let interactive = state.interactive.load(Ordering::SeqCst);
        let _ = stealth::show_window_no_activate(&main_win, interactive);
    }
}

fn set_tray_visibility(app: &AppHandle, visible: bool) -> Result<bool, String> {
    let tray = app
        .tray_by_id(TRAY_ID)
        .ok_or_else(|| "tray icon not found".to_string())?;
    tray.set_visible(visible)
        .map_err(|e| format!("set tray visibility failed: {e}"))?;
    app.state::<AppState>()
        .tray_visible
        .store(visible, Ordering::SeqCst);
    Ok(visible)
}

fn toggle_tray_visibility(app: &AppHandle) -> Result<bool, String> {
    let next = !app.state::<AppState>().tray_visible.load(Ordering::SeqCst);
    set_tray_visibility(app, next)
}

fn toggle_mode_inner(app: &AppHandle) -> Result<String, String> {
    let state = app.state::<AppState>();
    let next = !state.interactive.load(Ordering::SeqCst);

    if let Some(main_win) = app.get_webview_window("main") {
        stealth::apply_mode(&main_win, next)?;
        if next {
            let _ = stealth::focus_window(&main_win);
        }
    }
    state.interactive.store(next, Ordering::SeqCst);
    let label = if next { "interactive" } else { "stealth" }.to_string();
    let _ = app.emit("mode-changed", &label);
    emit_ui_state(app);
    Ok(label)
}

fn trigger_full_capture(app: &AppHandle) {
    let app_handle = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        match capture::capture_full_active_monitor_base64() {
            Ok(b64) => ai::start_stateless_stream(app_handle, b64),
            Err(err) => set_ui_error(&app_handle, err),
        }
    });
}

fn trigger_region_snip(app: &AppHandle) {
    let app_handle = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        match capture::capture_active_monitor_raw() {
            Ok(pending) => {
                if let Err(err) = snip::open_snip_overlay(app_handle.clone(), pending) {
                    set_ui_error(&app_handle, err);
                }
            }
            Err(err) => set_ui_error(&app_handle, err),
        }
    });
}

#[derive(Clone, Copy)]
enum ShortcutAction {
    FullCapture,
    RegionSnip,
    ToggleVisibility,
    ToggleMode,
    ScrollUp,
    ScrollDown,
    CancelClear,
    ToggleTray,
}

fn hotkey_entries(hotkeys: &HotkeyConfig) -> [(ShortcutAction, &'static str, &str); 8] {
    [
        (ShortcutAction::FullCapture, "Full Capture", &hotkeys.capture_full),
        (ShortcutAction::RegionSnip, "Region Snip", &hotkeys.capture_snip),
        (
            ShortcutAction::ToggleVisibility,
            "Show / Hide",
            &hotkeys.toggle_visibility,
        ),
        (ShortcutAction::ToggleMode, "Toggle Mode", &hotkeys.toggle_mode),
        (ShortcutAction::ScrollUp, "Scroll Up", &hotkeys.scroll_up),
        (ShortcutAction::ScrollDown, "Scroll Down", &hotkeys.scroll_down),
        (ShortcutAction::CancelClear, "Cancel / Clear", &hotkeys.cancel_clear),
        (ShortcutAction::ToggleTray, "Show / Hide Tray", &hotkeys.toggle_tray),
    ]
}

fn validate_hotkeys(
    hotkeys: &HotkeyConfig,
) -> Result<Vec<(ShortcutAction, &'static str, Shortcut)>, String> {
    let mut parsed = Vec::with_capacity(8);
    let mut seen: HashMap<u32, &'static str> = HashMap::with_capacity(8);
    for (action, label, raw) in hotkey_entries(hotkeys) {
        let shortcut = parse_shortcut(raw, label)?;
        if let Some(prev) = seen.insert(shortcut.id(), label) {
            return Err(format!("duplicate shortcut '{raw}' for {label} and {prev}"));
        }
        parsed.push((action, label, shortcut));
    }
    Ok(parsed)
}

fn register_one_shortcut(
    app: &AppHandle,
    action: ShortcutAction,
    label: &str,
    shortcut: Shortcut,
) -> Result<(), String> {
    let gs = app.global_shortcut();
    let res = match action {
        ShortcutAction::FullCapture => gs.on_shortcut(shortcut, |app, _, event| {
            if event.state == ShortcutState::Pressed {
                trigger_full_capture(app);
            }
        }),
        ShortcutAction::RegionSnip => gs.on_shortcut(shortcut, |app, _, event| {
            if event.state == ShortcutState::Pressed {
                trigger_region_snip(app);
            }
        }),
        ShortcutAction::ToggleVisibility => gs.on_shortcut(shortcut, |app, _, event| {
            if event.state == ShortcutState::Pressed {
                toggle_main_visibility(app);
            }
        }),
        ShortcutAction::ToggleMode => gs.on_shortcut(shortcut, |app, _, event| {
            if event.state == ShortcutState::Pressed {
                let _ = toggle_mode_inner(app);
            }
        }),
        ShortcutAction::ScrollUp => gs.on_shortcut(shortcut, |app, _, event| {
            if event.state == ShortcutState::Pressed {
                let _ = app.emit("scroll-overlay", "up");
            }
        }),
        ShortcutAction::ScrollDown => gs.on_shortcut(shortcut, |app, _, event| {
            if event.state == ShortcutState::Pressed {
                let _ = app.emit("scroll-overlay", "down");
            }
        }),
        ShortcutAction::CancelClear => gs.on_shortcut(shortcut, |app, _, event| {
            if event.state == ShortcutState::Pressed {
                snip::cancel_active_snip();
                ai::cancel_active_stream(app, true);
            }
        }),
        ShortcutAction::ToggleTray => gs.on_shortcut(shortcut, |app, _, event| {
            if event.state == ShortcutState::Pressed {
                let _ = toggle_tray_visibility(app);
            }
        }),
    };
    res.map_err(|e| format!("register {label} failed: {e}"))
}

fn register_shortcuts(app: &AppHandle, hotkeys: &HotkeyConfig) -> Result<(), String> {
    let parsed = validate_hotkeys(hotkeys)?;

    let gs = app.global_shortcut();
    gs.unregister_all()
        .map_err(|e| format!("unregister_all shortcuts failed: {e}"))?;
    app.state::<AppState>()
        .snip_escape_registered
        .store(false, Ordering::SeqCst);

    for (action, label, shortcut) in parsed {
        register_one_shortcut(app, action, label, shortcut)?;
    }

    Ok(())
}

fn register_shortcuts_startup(app: &AppHandle, hotkeys: &HotkeyConfig) -> Option<String> {
    let mut errors = Vec::new();
    let gs = app.global_shortcut();
    if let Err(e) = gs.unregister_all() {
        errors.push(format!("unregister_all shortcuts failed: {e}"));
    }
    app.state::<AppState>()
        .snip_escape_registered
        .store(false, Ordering::SeqCst);

    let mut seen: HashMap<u32, &'static str> = HashMap::with_capacity(8);
    for (action, label, raw) in hotkey_entries(hotkeys) {
        match parse_shortcut(raw, label) {
            Ok(shortcut) => {
                if let Some(prev) = seen.insert(shortcut.id(), label) {
                    errors.push(format!("duplicate shortcut '{raw}' for {label} and {prev}"));
                } else if let Err(e) = register_one_shortcut(app, action, label, shortcut) {
                    errors.push(e);
                }
            }
            Err(e) => errors.push(e),
        }
    }

    (!errors.is_empty()).then(|| errors.join("; "))
}

async fn run_models_sync(
    app: &AppHandle,
    base_url: String,
    provider: String,
    model: String,
    preferred_effort: String,
    quiet: bool,
    api_key: Option<String>,
) -> ui::ModelsSyncPayload {
    let state = app.state::<AppState>();
    let my_gen = state.sync_gen.fetch_add(1, Ordering::SeqCst) + 1;
    let Ok(valid_url) = validate_external_url(&base_url) else {
        if state.sync_gen.load(Ordering::SeqCst) == my_gen {
            if let Ok(mut guard) = state.discovered_efforts.lock() {
                guard.clear();
            }
        }
        let efforts = settings::resolve_effort_options(
            &provider,
            &model,
            &preferred_effort,
            &HashMap::new(),
        );
        return ui::ModelsSyncPayload {
            stale: false,
            datalist_html: String::new(),
            effort_options_html: ui::render_effort_options_html(&efforts),
            selected_effort: efforts.selected,
            hint: String::new(),
        };
    };
    let valid_url = valid_url.to_string();
    let resolved_key = match api_key {
        Some(k) if !k.trim().is_empty() => k,
        _ => settings::get_api_key_for_provider(&provider).unwrap_or_default(),
    };

    let fetch_res = ai::fetch_provider_models(&valid_url, &resolved_key).await;
    if state.sync_gen.load(Ordering::SeqCst) != my_gen {
        return ui::ModelsSyncPayload {
            stale: true,
            datalist_html: String::new(),
            effort_options_html: String::new(),
            selected_effort: String::new(),
            hint: String::new(),
        };
    }

    match fetch_res {
        Ok(info) => {
            let efforts = settings::resolve_effort_options(
                &provider,
                &model,
                &preferred_effort,
                &info.model_efforts,
            );
            let hint = ai::format_models_sync_hint(
                info.models.len(),
                &model,
                efforts.from_api,
                quiet,
                false,
            );
            let datalist_html = ui::render_model_datalist_html(&info.models);
            if let Ok(mut guard) = state.discovered_efforts.lock() {
                *guard = info.model_efforts;
            }
            ui::ModelsSyncPayload {
                stale: false,
                datalist_html,
                effort_options_html: ui::render_effort_options_html(&efforts),
                selected_effort: efforts.selected,
                hint,
            }
        }
        Err(_) => {
            let efforts = match state.discovered_efforts.lock() {
                Ok(guard) => {
                    settings::resolve_effort_options(&provider, &model, &preferred_effort, &guard)
                }
                Err(_) => settings::resolve_effort_options(
                    &provider,
                    &model,
                    &preferred_effort,
                    &HashMap::new(),
                ),
            };
            let hint = ai::format_models_sync_hint(0, &model, false, quiet, true);
            ui::ModelsSyncPayload {
                stale: false,
                datalist_html: String::new(),
                effort_options_html: ui::render_effort_options_html(&efforts),
                selected_effort: efforts.selected,
                hint,
            }
        }
    }
}

fn spawn_quiet_models_sync(
    app: AppHandle,
    base_url: String,
    provider: String,
    model: String,
    preferred_effort: String,
    api_key: Option<String>,
) {
    tauri::async_runtime::spawn(async move {
        let payload = run_models_sync(
            &app,
            base_url,
            provider,
            model,
            preferred_effort,
            true,
            api_key,
        )
        .await;
        if !payload.stale {
            let _ = app.emit("models-synced", payload);
        }
    });
}

#[tauri::command]
fn ui_bootstrap(app: AppHandle, state: tauri::State<'_, AppState>) -> ui::UiBootstrapPayload {
    let settings = state
        .settings
        .lock()
        .map(|s| s.clone())
        .unwrap_or_default();
    ui::UiBootstrapPayload {
        css: ui_style::render_css(),
        shell_html: ui::render_shell_html(&settings),
        state: current_ui_snapshot(&app),
    }
}

#[tauri::command]
fn ui_open_settings(
    app: AppHandle,
    state: tauri::State<'_, AppState>,
) -> ui::SettingsOpenPayload {
    let settings = state
        .settings
        .lock()
        .map(|s| s.clone())
        .unwrap_or_default();
    let active_provider = settings::normalize_provider(&settings.provider);
    let spec = settings::provider_spec(&active_provider);

    state.sync_gen.fetch_add(1, Ordering::SeqCst);
    if let Ok(mut guard) = state.discovered_efforts.lock() {
        guard.clear();
    }
    if let Ok(mut u) = state.ui.lock() {
        u.show_settings = true;
    }

    let api_key = settings::get_api_key_for_provider(&active_provider).unwrap_or_default();
    let resolved = settings::resolve_effort_options(
        &active_provider,
        &settings.model,
        &settings.reasoning_effort,
        &HashMap::new(),
    );
    let effort_options_html = ui::render_effort_options_html(&resolved);
    let selected_effort = resolved.selected;
    let opacity = settings::clamp_opacity(settings.opacity);
    let opacity_pct = ui::format_opacity_pct(opacity);
    let hotkey_keys = settings::HOTKEY_SPECS.iter().map(|h| h.key).collect();

    spawn_quiet_models_sync(
        app.clone(),
        settings.base_url.clone(),
        active_provider.clone(),
        settings.model.clone(),
        settings.reasoning_effort.clone(),
        (!api_key.trim().is_empty()).then(|| api_key.clone()),
    );

    ui::SettingsOpenPayload {
        state: current_ui_snapshot(&app),
        provider: active_provider,
        key_label: spec.key_label.to_string(),
        key_placeholder: spec.key_placeholder.to_string(),
        api_key,
        base_url: settings.base_url,
        model: settings.model,
        effort_options_html,
        selected_effort,
        system_prompt: settings.system_prompt,
        opacity,
        opacity_pct,
        hotkeys: settings.hotkeys,
        hotkey_keys,
    }
}

#[tauri::command]
fn ui_close_settings(app: AppHandle, state: tauri::State<'_, AppState>) -> ui::UiSnapshot {
    if let Ok(mut u) = state.ui.lock() {
        u.show_settings = false;
    }
    current_ui_snapshot(&app)
}

#[tauri::command]
fn ui_dismiss_error(app: AppHandle, state: tauri::State<'_, AppState>) -> ui::UiSnapshot {
    if let Ok(mut u) = state.ui.lock() {
        u.error = None;
    }
    current_ui_snapshot(&app)
}

#[tauri::command]
fn ui_select_provider(
    app: AppHandle,
    state: tauri::State<'_, AppState>,
    provider: String,
    current_model: String,
    current_base_url: String,
) -> ui::ProviderSelectionPayload {
    let next_provider = settings::normalize_provider(&provider);
    let spec = settings::provider_spec(&next_provider);
    let (preset_url, preset_model) = if next_provider != "custom" {
        (Some(spec.base_url.to_string()), Some(spec.model.to_string()))
    } else {
        (None, None)
    };
    let effective_url = preset_url.clone().unwrap_or(current_base_url);
    let effective_model = preset_model.clone().unwrap_or(current_model);

    state.sync_gen.fetch_add(1, Ordering::SeqCst);
    if let Ok(mut guard) = state.discovered_efforts.lock() {
        guard.clear();
    }

    let api_key = settings::get_api_key_for_provider(&next_provider).unwrap_or_default();
    let resolved = settings::resolve_effort_options(
        &next_provider,
        &effective_model,
        settings::DEFAULT_REASONING_EFFORT,
        &HashMap::new(),
    );

    spawn_quiet_models_sync(
        app,
        effective_url,
        next_provider.clone(),
        effective_model,
        settings::DEFAULT_REASONING_EFFORT.to_string(),
        (!api_key.trim().is_empty()).then(|| api_key.clone()),
    );

    ui::ProviderSelectionPayload {
        provider: next_provider,
        key_label: spec.key_label.to_string(),
        key_placeholder: spec.key_placeholder.to_string(),
        api_key,
        base_url: preset_url,
        model: preset_model,
        effort_options_html: ui::render_effort_options_html(&resolved),
        selected_effort: resolved.selected,
    }
}

#[tauri::command]
fn ui_resolve_efforts(
    state: tauri::State<'_, AppState>,
    provider: String,
    model: String,
    preferred: String,
) -> ui::EffortHtmlPayload {
    let resolved = match state.discovered_efforts.lock() {
        Ok(map) => settings::resolve_effort_options(&provider, &model, &preferred, &map),
        Err(_) => settings::resolve_effort_options(&provider, &model, &preferred, &HashMap::new()),
    };
    ui::EffortHtmlPayload {
        options_html: ui::render_effort_options_html(&resolved),
        selected: resolved.selected,
    }
}

#[tauri::command]
async fn ui_sync_models(
    app: AppHandle,
    base_url: String,
    provider: String,
    model: String,
    preferred_effort: String,
    api_key: Option<String>,
) -> ui::ModelsSyncPayload {
    run_models_sync(&app, base_url, provider, model, preferred_effort, false, api_key).await
}

#[tauri::command]
fn ui_save_settings(
    app: AppHandle,
    state: tauri::State<'_, AppState>,
    settings: Settings,
    api_key: Option<String>,
) -> ui::SaveSettingsOutcome {
    if !settings.base_url.trim().is_empty() {
        if let Err(err) = validate_external_url(&settings.base_url) {
            return ui::SaveSettingsOutcome {
                ok: false,
                state: None,
                open_hotkeys: ui::is_hotkey_error(&err),
                error: Some(err),
            };
        }
    }

    let old = state
        .settings
        .lock()
        .map(|s| s.clone())
        .unwrap_or_default();

    if let Err(err) = register_shortcuts(&app, &settings.hotkeys) {
        let _ = register_shortcuts(&app, &old.hotkeys);
        return ui::SaveSettingsOutcome {
            ok: false,
            state: None,
            open_hotkeys: ui::is_hotkey_error(&err),
            error: Some(err),
        };
    }

    let saved = match settings::save_settings_disk(&settings) {
        Ok(saved) => saved,
        Err(err) => {
            let _ = register_shortcuts(&app, &old.hotkeys);
            return ui::SaveSettingsOutcome {
                ok: false,
                state: None,
                open_hotkeys: false,
                error: Some(err),
            };
        }
    };

    if let Some(ref key) = api_key {
        if let Err(err) = settings::save_api_key_for_provider(&saved.provider, key) {
            let _ = settings::save_settings_disk(&old);
            let _ = register_shortcuts(&app, &old.hotkeys);
            return ui::SaveSettingsOutcome {
                ok: false,
                state: None,
                open_hotkeys: false,
                error: Some(err),
            };
        }
    }

    let has_key = match api_key {
        Some(key) => !key.trim().is_empty(),
        None => settings::get_api_key_for_provider(&saved.provider)
            .map(|k| !k.trim().is_empty())
            .unwrap_or(false),
    };
    state.has_api_key.store(has_key, Ordering::SeqCst);

    if let Ok(mut guard) = state.settings.lock() {
        *guard = saved;
    }
    if let Ok(mut u) = state.ui.lock() {
        u.show_settings = false;
        u.error = None;
    }
    let snap = current_ui_snapshot(&app);
    let _ = app.emit("ui-state", &snap);
    ui::SaveSettingsOutcome {
        ok: true,
        state: Some(snap),
        error: None,
        open_hotkeys: false,
    }
}

#[tauri::command]
fn copy_text(text: String) -> Result<(), String> {
    stealth::copy_text_to_clipboard(&text)
}

#[tauri::command]
fn copy_last_response(state: tauri::State<'_, AppState>) -> Result<(), String> {
    let md = state
        .ui
        .lock()
        .map(|u| u.last_markdown.clone())
        .map_err(|_| "response buffer unavailable".to_string())?;
    if md.trim().is_empty() {
        return Err("nothing to copy".into());
    }
    stealth::copy_text_to_clipboard(&md)
}

#[tauri::command]
fn trigger_capture_full(app: AppHandle) {
    trigger_full_capture(&app);
}

#[tauri::command]
fn trigger_capture_snip(app: AppHandle) {
    trigger_region_snip(&app);
}

#[tauri::command]
fn default_hotkeys() -> HotkeyConfig {
    HotkeyConfig::default()
}

#[tauri::command]
fn cancel_stream(app: AppHandle, clear: Option<bool>) {
    if clear.unwrap_or(false) {
        ai::cancel_active_stream(&app, true);
    } else {
        ai::cancel_active_stream(&app, false);
        set_stream_finished(&app);
    }
}

#[tauri::command]
fn toggle_interactive_mode(app: AppHandle) -> Result<String, String> {
    toggle_mode_inner(&app)
}

pub fn validate_external_url(raw: &str) -> Result<&str, String> {
    let trimmed = raw.trim();
    if !(trimmed.starts_with("https://") || trimmed.starts_with("http://")) {
        return Err("only http:// and https:// URLs are allowed".into());
    }
    if trimmed.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return Err("URL contains invalid characters".into());
    }
    let after_scheme = trimmed.split_once("://").map(|(_, rest)| rest).unwrap_or("");
    if after_scheme.is_empty() || after_scheme.starts_with('/') {
        return Err("URL missing host".into());
    }
    Ok(trimmed)
}

#[tauri::command]
fn open_external_url(url: String) -> Result<(), String> {
    let valid = validate_external_url(&url)?;
    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("explorer.exe")
            .arg(valid)
            .spawn()
            .map_err(|e| format!("open URL failed: {e}"))?;
        Ok(())
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = valid;
        Err("external URL opening is only supported on Windows".into())
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let initial_settings = settings::load_settings_disk();
    let initial_hotkeys = initial_settings.hotkeys.clone();
    let initial_has_key = settings::get_api_key_for_provider(&initial_settings.provider)
        .map(|k| !k.trim().is_empty())
        .unwrap_or(false);

    let builder = tauri::Builder::default()
        .manage(AppState {
            settings: Mutex::new(initial_settings),
            interactive: AtomicBool::new(false),
            active_stream: Mutex::new(None),
            stream_gen: AtomicU64::new(0),
            snip_escape_registered: AtomicBool::new(false),
            tray_visible: AtomicBool::new(true),
            discovered_efforts: Mutex::new(HashMap::new()),
            sync_gen: AtomicU64::new(0),
            ui: Mutex::new(ui::UiState::default()),
            has_api_key: AtomicBool::new(initial_has_key),
        })
        .plugin(tauri_plugin_global_shortcut::Builder::new().build());

    #[cfg(debug_assertions)]
    let builder = builder.plugin(tauri_plugin_mcp_bridge::init());

    let builder = builder
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::ScaleFactorChanged { .. } = event {
                let app = window.app_handle().clone();
                let label = window.label().to_string();
                let _ = app.clone().run_on_main_thread(move || {
                    if label == "main" {
                        if let Some(win) = app.get_webview_window("main") {
                            let interactive =
                                app.state::<AppState>().interactive.load(Ordering::SeqCst);
                            let _ = stealth::apply_mode(&win, interactive);
                        }
                    }
                });
            }
        })
        .setup(move |app| {
            let handle = app.handle();

            if let Some(main_win) = app.get_webview_window("main") {
                stealth::show_window_no_activate(&main_win, false)?;
            }

            let show_hide =
                MenuItemBuilder::with_id("show_hide", "Show / Hide").build(app)?;
            let toggle_mode =
                MenuItemBuilder::with_id("toggle_mode", "Toggle Stealth / Interactive")
                    .build(app)?;
            let hide_tray =
                MenuItemBuilder::with_id("hide_tray", "Hide Tray Icon").build(app)?;
            let quit = MenuItemBuilder::with_id("quit", "Quit").build(app)?;
            let menu = MenuBuilder::new(app)
                .items(&[&show_hide, &toggle_mode, &hide_tray, &quit])
                .build()?;

            let mut tray_builder = TrayIconBuilder::with_id(TRAY_ID)
                .menu(&menu)
                .tooltip("Mark")
                .show_menu_on_left_click(false)
                .on_menu_event(|app, event| match event.id().as_ref() {
                    "show_hide" => toggle_main_visibility(app),
                    "toggle_mode" => {
                        let _ = toggle_mode_inner(app);
                    }
                    "hide_tray" => {
                        let _ = set_tray_visibility(app, false);
                    }
                    "quit" => app.exit(0),
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        toggle_main_visibility(tray.app_handle());
                    }
                });

            if let Some(icon) = app.default_window_icon() {
                tray_builder = tray_builder.icon(icon.clone());
            }
            tray_builder.build(app)?;

            if let Some(err) = register_shortcuts_startup(handle, &initial_hotkeys) {
                set_ui_error(handle, err);
            }

            std::thread::spawn(markdown::warm_up);

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            ui_bootstrap,
            ui_open_settings,
            ui_close_settings,
            ui_dismiss_error,
            ui_select_provider,
            ui_resolve_efforts,
            ui_sync_models,
            ui_save_settings,
            copy_text,
            copy_last_response,
            trigger_capture_full,
            trigger_capture_snip,
            default_hotkeys,
            cancel_stream,
            toggle_interactive_mode,
            open_external_url,
        ]);

    #[allow(unused_mut)]
    let mut context = tauri::generate_context!();
    #[cfg(debug_assertions)]
    {
        context.config_mut().app.security.csp = None;
    }

    builder
        .run(context)
        .expect("error while running tauri application");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_hotkeys_parse_cleanly() {
        let cfg = HotkeyConfig::default();
        let mut seen = std::collections::HashSet::new();
        for (name, key) in [
            ("capture_full", &cfg.capture_full),
            ("capture_snip", &cfg.capture_snip),
            ("toggle_visibility", &cfg.toggle_visibility),
            ("toggle_mode", &cfg.toggle_mode),
            ("scroll_up", &cfg.scroll_up),
            ("scroll_down", &cfg.scroll_down),
            ("cancel_clear", &cfg.cancel_clear),
            ("toggle_tray", &cfg.toggle_tray),
        ] {
            let parsed = parse_shortcut(key, name).unwrap();
            seen.insert(parsed.id());
        }
        assert_eq!(seen.len(), 8);
    }

    #[test]
    fn external_url_validation_allows_only_http_https() {
        assert_eq!(
            validate_external_url(" https://example.com/path?a=1 ").unwrap(),
            "https://example.com/path?a=1"
        );
        assert_eq!(
            validate_external_url("http://localhost:8080").unwrap(),
            "http://localhost:8080"
        );
        assert!(validate_external_url("javascript:alert(1)").is_err());
        assert!(validate_external_url("file:///C:/Windows/System32").is_err());
        assert!(validate_external_url("https://example.com/bad space").is_err());
        assert!(validate_external_url("https://example.com/\nline").is_err());
        assert!(validate_external_url("https://").is_err());
        assert!(validate_external_url("https:///only-path").is_err());
    }

    #[test]
    fn validate_hotkeys_rejects_duplicates_and_invalid_syntax() {
        let dup = HotkeyConfig {
            toggle_tray: HotkeyConfig::default().capture_full,
            ..Default::default()
        };
        let err = validate_hotkeys(&dup).err().unwrap();
        assert!(err.contains("duplicate shortcut"));
        assert!(err.contains("Show / Hide Tray"));
        assert!(err.contains("Full Capture"));

        let bad = HotkeyConfig {
            cancel_clear: "NotARealKey+++".into(),
            ..Default::default()
        };
        let err_bad = validate_hotkeys(&bad).err().unwrap();
        assert!(err_bad.contains("Cancel / Clear"));
    }
}
