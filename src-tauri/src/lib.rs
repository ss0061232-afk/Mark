mod ai;
mod capture;
mod settings;
mod stealth;

use capture::PendingSnip;
use settings::{HotkeyConfig, Settings};
use std::str::FromStr;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Mutex;
use tauri::menu::{MenuBuilder, MenuItemBuilder};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};
use tokio::task::AbortHandle;

pub struct AppState {
    pub settings: Mutex<Settings>,
    pub interactive: AtomicBool,
    pub active_stream: Mutex<Option<AbortHandle>>,
    pub stream_gen: AtomicU64,
    pub pending_snip: Mutex<Option<PendingSnip>>,
    pub snip_escape_registered: AtomicBool,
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

fn register_snip_escape(app: &AppHandle) {
    let Ok(esc) = Shortcut::from_str("Escape") else {
        return;
    };
    let gs = app.global_shortcut();
    if gs.is_registered(esc) {
        return;
    }
    if gs
        .on_shortcut(esc, |app, _, event| {
            if event.state == ShortcutState::Pressed {
                cancel_snip_inner(app);
            }
        })
        .is_ok()
    {
        app.state::<AppState>()
            .snip_escape_registered
            .store(true, Ordering::SeqCst);
    }
}

fn unregister_snip_escape(app: &AppHandle) {
    let state = app.state::<AppState>();
    if !state.snip_escape_registered.swap(false, Ordering::SeqCst) {
        return;
    }
    if let Ok(esc) = Shortcut::from_str("Escape") {
        let _ = app.global_shortcut().unregister(esc);
    }
}

fn cancel_snip_inner(app: &AppHandle) {
    if let Ok(mut guard) = app.state::<AppState>().pending_snip.lock() {
        *guard = None;
    }
    unregister_snip_escape(app);
    let _ = app.emit("snip-reset", ());
    let app_hide = app.clone();
    let _ = app.run_on_main_thread(move || {
        if let Some(win) = app_hide.get_webview_window("snip") {
            let _ = stealth::hide_window(&win);
        }
    });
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

fn toggle_mode_inner(app: &AppHandle) -> Result<String, String> {
    let state = app.state::<AppState>();
    let prev = state.interactive.load(Ordering::SeqCst);
    let next = !prev;
    state.interactive.store(next, Ordering::SeqCst);

    if let Some(main_win) = app.get_webview_window("main") {
        stealth::apply_mode(&main_win, next)?;
        if next {
            let _ = stealth::focus_window(&main_win);
        }
    }
    let label = if next { "interactive" } else { "stealth" }.to_string();
    let _ = app.emit("mode-changed", &label);
    Ok(label)
}

fn trigger_full_capture(app: &AppHandle) {
    let app_handle = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        match capture::capture_full_active_monitor_base64() {
            Ok(b64) => ai::start_stateless_stream(app_handle, b64),
            Err(err) => {
                let _ = app_handle.emit("ai-error", err);
            }
        }
    });
}

fn trigger_region_snip(app: &AppHandle) {
    let app_handle = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let pending = match capture::capture_active_monitor_raw() {
            Ok(p) => p,
            Err(err) => {
                let _ = app_handle.emit("ai-error", err);
                return;
            }
        };
        let mx = pending.monitor_x;
        let my = pending.monitor_y;
        let mw = pending.monitor_width;
        let mh = pending.monitor_height;

        if let Ok(mut guard) = app_handle.state::<AppState>().pending_snip.lock() {
            *guard = Some(pending);
        }

        let app_for_main = app_handle.clone();
        let _ = app_handle.run_on_main_thread(move || {
            let win = match app_for_main.get_webview_window("snip") {
                Some(existing) => existing,
                None => match WebviewWindowBuilder::new(
                    &app_for_main,
                    "snip",
                    WebviewUrl::App("index.html#snip".into()),
                )
                .title("Mark Snip")
                .decorations(false)
                .transparent(true)
                .always_on_top(true)
                .skip_taskbar(true)
                .resizable(false)
                .shadow(false)
                .focused(false)
                .visible(false)
                .build()
                {
                    Ok(created) => created,
                    Err(err) => {
                        let _ = app_for_main.emit("ai-error", format!("snip window failed: {err}"));
                        return;
                    }
                },
            };

            match stealth::position_snip_window_physical(&win, mx, my, mw, mh) {
                Ok(()) => {
                    let _ = app_for_main.emit("snip-reset", ());
                    register_snip_escape(&app_for_main);
                }
                Err(err) => {
                    if let Ok(mut guard) = app_for_main.state::<AppState>().pending_snip.lock() {
                        *guard = None;
                    }
                    let _ = app_for_main.emit("ai-error", err);
                }
            }
        });
    });
}

fn register_shortcuts(app: &AppHandle, hotkeys: &HotkeyConfig) -> Result<(), String> {
    let s_full = parse_shortcut(&hotkeys.capture_full, "Full Capture")?;
    let s_snip = parse_shortcut(&hotkeys.capture_snip, "Region Snip")?;
    let s_vis = parse_shortcut(&hotkeys.toggle_visibility, "Show / Hide")?;
    let s_mode = parse_shortcut(&hotkeys.toggle_mode, "Toggle Mode")?;
    let s_up = parse_shortcut(&hotkeys.scroll_up, "Scroll Up")?;
    let s_down = parse_shortcut(&hotkeys.scroll_down, "Scroll Down")?;
    let s_cancel = parse_shortcut(&hotkeys.cancel_clear, "Cancel / Clear")?;

    let gs = app.global_shortcut();
    gs.unregister_all()
        .map_err(|e| format!("unregister_all shortcuts failed: {e}"))?;
    app.state::<AppState>()
        .snip_escape_registered
        .store(false, Ordering::SeqCst);

    gs.on_shortcut(s_full, |app, _, event| {
        if event.state == ShortcutState::Pressed {
            trigger_full_capture(app);
        }
    })
    .map_err(|e| format!("register Full Capture failed: {e}"))?;

    gs.on_shortcut(s_snip, |app, _, event| {
        if event.state == ShortcutState::Pressed {
            trigger_region_snip(app);
        }
    })
    .map_err(|e| format!("register Region Snip failed: {e}"))?;

    gs.on_shortcut(s_vis, |app, _, event| {
        if event.state == ShortcutState::Pressed {
            toggle_main_visibility(app);
        }
    })
    .map_err(|e| format!("register Show / Hide failed: {e}"))?;

    gs.on_shortcut(s_mode, |app, _, event| {
        if event.state == ShortcutState::Pressed {
            let _ = toggle_mode_inner(app);
        }
    })
    .map_err(|e| format!("register Toggle Mode failed: {e}"))?;

    gs.on_shortcut(s_up, |app, _, event| {
        if event.state == ShortcutState::Pressed {
            let _ = app.emit("scroll-overlay", "up");
        }
    })
    .map_err(|e| format!("register Scroll Up failed: {e}"))?;

    gs.on_shortcut(s_down, |app, _, event| {
        if event.state == ShortcutState::Pressed {
            let _ = app.emit("scroll-overlay", "down");
        }
    })
    .map_err(|e| format!("register Scroll Down failed: {e}"))?;

    gs.on_shortcut(s_cancel, |app, _, event| {
        if event.state == ShortcutState::Pressed {
            cancel_snip_inner(app);
            ai::cancel_active_stream(app, true);
        }
    })
    .map_err(|e| format!("register Cancel / Clear failed: {e}"))?;

    Ok(())
}

#[tauri::command]
fn load_settings(state: tauri::State<'_, AppState>) -> Settings {
    state
        .settings
        .lock()
        .map(|s| s.clone())
        .unwrap_or_default()
}

#[tauri::command]
fn save_settings(
    app: AppHandle,
    state: tauri::State<'_, AppState>,
    settings: Settings,
) -> Result<Settings, String> {
    let old = state
        .settings
        .lock()
        .map(|s| s.clone())
        .unwrap_or_default();

    if let Err(err) = register_shortcuts(&app, &settings.hotkeys) {
        let _ = register_shortcuts(&app, &old.hotkeys);
        return Err(err);
    }

    let saved = settings::save_settings_disk(&settings)?;
    if let Ok(mut guard) = state.settings.lock() {
        *guard = saved.clone();
    }
    Ok(saved)
}

#[tauri::command]
fn get_api_key() -> Result<String, String> {
    settings::get_api_key_keyring()
}

#[tauri::command]
fn save_api_key(key: String) -> Result<(), String> {
    settings::save_api_key_keyring(&key)
}

#[tauri::command]
fn cancel_stream(app: AppHandle) {
    ai::cancel_active_stream(&app, false);
    let _ = app.emit("ai-done", ());
}

#[tauri::command]
fn submit_snip_region(
    app: AppHandle,
    state: tauri::State<'_, AppState>,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
) -> Result<(), String> {
    unregister_snip_escape(&app);
    let win_scale = app
        .get_webview_window("snip")
        .and_then(|w| w.scale_factor().ok());
    let app_hide = app.clone();
    let _ = app.run_on_main_thread(move || {
        if let Some(w) = app_hide.get_webview_window("snip") {
            let _ = stealth::hide_window(&w);
        }
    });

    let pending = state
        .pending_snip
        .lock()
        .map_err(|_| "pending_snip lock poisoned".to_string())?
        .take()
        .ok_or_else(|| "no active snip capture in RAM".to_string())?;

    let b64 = capture::crop_pending_snip_to_base64(&pending, x, y, width, height, win_scale)?;
    ai::start_stateless_stream(app, b64);
    Ok(())
}

#[tauri::command]
fn cancel_snip(app: AppHandle) -> Result<(), String> {
    cancel_snip_inner(&app);
    Ok(())
}

#[tauri::command]
fn toggle_interactive_mode(app: AppHandle) -> Result<String, String> {
    toggle_mode_inner(&app)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let initial_settings = settings::load_settings_disk();
    let initial_hotkeys = initial_settings.hotkeys.clone();

    let builder = tauri::Builder::default()
        .manage(AppState {
            settings: Mutex::new(initial_settings),
            interactive: AtomicBool::new(false),
            active_stream: Mutex::new(None),
            stream_gen: AtomicU64::new(0),
            pending_snip: Mutex::new(None),
            snip_escape_registered: AtomicBool::new(false),
        })
        .plugin(tauri_plugin_global_shortcut::Builder::new().build());

    #[cfg(debug_assertions)]
    let builder = builder.plugin(tauri_plugin_mcp_bridge::init());

    builder
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::ScaleFactorChanged { .. } = event {
                let app = window.app_handle().clone();
                let label = window.label().to_string();
                let _ = app.clone().run_on_main_thread(move || {
                    if let Some(win) = app.get_webview_window(&label) {
                        if label == "main" {
                            let interactive =
                                app.state::<AppState>().interactive.load(Ordering::SeqCst);
                            let _ = stealth::apply_mode(&win, interactive);
                        } else if label == "snip" {
                            let _ = stealth::apply_snip_stealth(&win);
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
            let quit = MenuItemBuilder::with_id("quit", "Quit").build(app)?;
            let menu = MenuBuilder::new(app)
                .items(&[&show_hide, &toggle_mode, &quit])
                .build()?;

            let mut tray_builder = TrayIconBuilder::with_id("mark-tray")
                .menu(&menu)
                .tooltip("Mark")
                .show_menu_on_left_click(false)
                .on_menu_event(|app, event| match event.id().as_ref() {
                    "show_hide" => toggle_main_visibility(app),
                    "toggle_mode" => {
                        let _ = toggle_mode_inner(app);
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

            if let Err(err) = register_shortcuts(handle, &initial_hotkeys) {
                let _ = handle.emit("ai-error", err);
            }

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            load_settings,
            save_settings,
            get_api_key,
            save_api_key,
            cancel_stream,
            submit_snip_region,
            cancel_snip,
            toggle_interactive_mode,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_hotkeys_parse_cleanly() {
        let cfg = HotkeyConfig::default();
        for (name, key) in [
            ("capture_full", &cfg.capture_full),
            ("capture_snip", &cfg.capture_snip),
            ("toggle_visibility", &cfg.toggle_visibility),
            ("toggle_mode", &cfg.toggle_mode),
            ("scroll_up", &cfg.scroll_up),
            ("scroll_down", &cfg.scroll_down),
            ("cancel_clear", &cfg.cancel_clear),
        ] {
            parse_shortcut(key, name).unwrap();
        }
    }
}
