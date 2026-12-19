# Mark — Agent Handoff Guide

Portable Windows stealth AI visual overlay (`C:\Mark`). Single-binary Tauri v2 + native Win32 Rust app with static embedded UI (zero Node, npm, TypeScript, or Vite).

## Architecture

- **Entry & App State**: [src-tauri/src/main.rs](src-tauri/src/main.rs) -> [src-tauri/src/lib.rs](src-tauri/src/lib.rs)
  - `AppState`: `settings` (`Mutex<Settings>`), `interactive` (`AtomicBool`, starts `false` = Stealth), `active_stream` (`AbortHandle`), `stream_gen` (`AtomicU64`), `snip_escape_registered` (`AtomicBool`), `tray_visible` (`AtomicBool`, starts `true`), `discovered_efforts` (`Mutex<HashMap<String, Vec<String>>>`), `sync_gen` (`AtomicU64`), `ui` (`Mutex<ui::UiState>`), `has_api_key` (`AtomicBool`).
  - Global hotkeys (`Ctrl+Alt+S` full capture, `Ctrl+Alt+A` region snip, `Ctrl+Alt+H` show/hide, `Ctrl+Alt+I` stealth/interactive mode, `Ctrl+Alt+Up/Down` scroll, `Ctrl+Alt+X` cancel/clear, `Ctrl+Alt+T` show/hide tray icon) + tray icon (`Show / Hide`, `Toggle Stealth / Interactive`, `Hide Tray Icon`, `Quit`).
  - `validate_hotkeys` rejects invalid syntax and duplicate shortcuts before `unregister_all()`, `register_shortcuts_startup` isolates startup conflicts into `ui.error` without aborting valid hotkeys, and `ui_save_settings` validates non-empty `base_url` and rolls back disk/hotkeys on failure.
  - IPC commands: `ui_bootstrap`, `ui_open_settings`, `ui_close_settings`, `ui_dismiss_error`, `ui_select_provider`, `ui_resolve_efforts`, `ui_sync_models`, `ui_save_settings`, `copy_text`, `copy_last_response`, `trigger_capture_full`, `trigger_capture_snip`, `default_hotkeys`, `cancel_stream`, `toggle_interactive_mode`, `open_external_url`.
  - Events emitted to `"main"`: `ui-state`, `models-synced`, `ai-start`, `ai-html`, `ai-done`, `ai-clear`, `mode-changed`, `scroll-overlay`.
- **Rust UI Engine & Stylesheet**: [src-tauri/src/ui.rs](src-tauri/src/ui.rs), [src-tauri/src/ui_style.rs](src-tauri/src/ui_style.rs)
  - Owns the UI state machine (`UiState`, `UiSnapshot`), Settings/provider/sync ViewModels, HTML shell & fragment rendering (escaped via `markdown::escape_html`), hotkey error detection, and the full CSS stylesheet (`ui_style::render_css()`) with one canonical `[hidden] { display: none !important; }` rule.
- **Win32 Stealth Window**: [src-tauri/src/stealth.rs](src-tauri/src/stealth.rs)
  - Manages `"main"` via direct Win32 calls (`GWL_EXSTYLE`, `ShowWindow(SW_HIDE / SW_SHOWNOACTIVATE)`, `SetForegroundWindow`, `SetWindowDisplayAffinity(..., 0x11)` = `WDA_EXCLUDEFROMCAPTURE`) and native UTF-16 Win32 clipboard writes (`copy_text_to_clipboard`).
  - Stealth mode sets `WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_LAYERED | WS_EX_TRANSPARENT` and clears `WS_EX_APPWINDOW`.
- **Native Win32 Region Snip**: [src-tauri/src/snip.rs](src-tauri/src/snip.rs)
  - Spawns a dedicated OS thread (`mark-snip`) running a raw Win32 GDI `WS_POPUP` overlay (`MarkNativeSnipOverlay`) with `WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE` and `WDA_EXCLUDEFROMCAPTURE`.
  - Writes bright + dimmed 32bpp DIBs directly (`write_bgra_pair_into`), uses cached `IDC_ARROW` cursor and GDI brushes/pens (including crisp corner brackets and edge-clamped dimensions badge via `place_badge_origin`), hides the top hint while dragging, uses `SW_SHOWNOACTIVATE`, ignores `WM_DPICHANGED` resize, registers temporary global `Escape` while active, and cancels on `Esc` or right-click.
- **Multi-Monitor Capture & Crop**: [src-tauri/src/capture.rs](src-tauri/src/capture.rs)
  - Active monitor lookup via `Monitor::from_point` with `i64` `point_in_rect` fallback (safe for negative coordinates on secondary monitors left/above primary).
  - Crops directly from RGBA to RGB (`rgba_rect_to_rgb`), resizes max width to `1600`px, encodes JPEG (`quality = 85`) -> base64 in RAM.
- **Stateless AI Streaming & SSE**: [src-tauri/src/ai.rs](src-tauri/src/ai.rs)
  - Reuses shared pooled `reqwest` clients (`models_http_client`, `stream_http_client`) for single-turn OpenAI-compatible `POST {base_url}/chat/completions` (`stream: true`) with system prompt + user `[text, image_url]` (no history retained).
  - Adds `"reasoning_effort"` (`none` / `minimal` / `low` / `medium` / `high` / `xhigh` / `max` / `ultra`) only when not `"default"`.
  - `SseByteParser` parses buffered lines in `O(N)` per chunk while preserving split multi-byte UTF-8 sequences; throttles `markdown::render_markdown_to_html` emits (`ai-html`) every `40 ms` plus deduplicated final emit.
- **Rust Markdown & Syntax Highlighting**: [src-tauri/src/markdown.rs](src-tauri/src/markdown.rs)
  - `pulldown-cmark` 0.13 (`ENABLE_TABLES | ENABLE_STRIKETHROUGH | ENABLE_TASKLISTS | ENABLE_MATH`) + `syntect` 5 (`base16-ocean.dark`), warmed up in a background thread at startup (`warm_up`).
  - Converts `\(...\)` / `\[...\]` outside code spans/fences to `$...$` / `$$...$$`, renders code blocks with a top language header bar + Copy button (`.code-header`, `.code-lang`), emits `<span class="math-inline" data-tex="...">` / `<div class="math-display" data-tex="...">`, escapes raw HTML (`Event::Text`), and strips unsafe link schemes (`javascript:` -> `#`).
- **Settings & Secrets**: [src-tauri/src/settings.rs](src-tauri/src/settings.rs)
  - Portable `settings.json` next to the running `.exe` (atomic `.tmp` write + rename). Provider presets (`Hexide` / `eide.pro` / `CoArena` / `Custom`), effort label/option resolution, and hotkey UI specs live in `settings.rs`; defaults: `https://gateway.hexide.fun/v1`, model `deepseek-v4.1-flash-1214`, `reasoningEffort: "default"`, `opacity: 0.82` (`0.40..=0.95`).
  - API keys stored only in Windows Credential Manager via `keyring` (`service: "mark-ai-overlay"`, per-provider user entries: `hexide-api-key`, `eide-api-key`, `coarena-api-key`, `custom-api-key`).
- **Static Embedded UI Shell**: [ui/index.html](ui/index.html), [ui/app.js](ui/app.js), [ui/vendor/katex/](ui/vendor/katex/)
  - Bundled directly via `tauri` `custom-protocol` (`frontendDist: "../ui"` in [src-tauri/tauri.conf.json](src-tauri/tauri.conf.json)). `ui/index.html` is a minimal 14-line host shell (zero `ui/style.css`, zero inline `<style>` tags so release CSP never gets a `style-src` nonce that disables `'unsafe-inline'`); `ui/app.js` injects Rust CSS via constructable `CSSStyleSheet` / `document.adoptedStyleSheets` (with `<style>` fallback), injects HTML from `ui_bootstrap`, mechanically applies Rust `UiSnapshot` state, manages browser-only mechanics (`setSvgHidden`, `#sr-announcer`, `:user-invalid` ARIA sync, `command="--copy"`, rAF-coalesced `setHTML(MARKDOWN_SANITIZER)` + offline KaTeX, scroll pinning, and `select:open` Escape guard).
- **Capabilities & Release Gating**: [src-tauri/build.rs](src-tauri/build.rs), [src-tauri/capabilities/default.json](src-tauri/capabilities/default.json), [src-tauri/capabilities/dev/mcp-bridge.json](src-tauri/capabilities/dev/mcp-bridge.json)
  - Release profile enables thin LTO, `codegen-units = 1`, symbol stripping, `panic = "abort"`, and resolves only `./capabilities/*.json` (`core:default` + `core:window:allow-start-dragging`); debug includes `capabilities/dev/mcp-bridge.json` (`tauri-plugin-mcp-bridge` on port `9223`).

## Commands (PowerShell)

Ensure `$env:USERPROFILE\.cargo\bin` is in `PATH`:

```powershell
# Type/compile check (expect 0 errors, 0 warnings)
cargo check --manifest-path C:\Mark\src-tauri\Cargo.toml

# Unit tests (capture, ai, markdown, snip, settings, stealth, hotkeys)
cargo test --manifest-path C:\Mark\src-tauri\Cargo.toml

# Run debug build with tauri-plugin-mcp-bridge (port 9223)
cargo run --manifest-path C:\Mark\src-tauri\Cargo.toml

# Build standalone release .exe (expect 1 manifest warning for debug-only tauri-plugin-mcp-bridge) and update C:\Mark\Mark.exe
cargo build --release --manifest-path C:\Mark\src-tauri\Cargo.toml
Copy-Item -Force C:\Mark\src-tauri\target\release\mark.exe C:\Mark\Mark.exe
```

## Non-Negotiable Invariants

1. **Do NOT use Tauri's `.set_ignore_cursor_events()`, `.hide()`, `.show()`, or `.set_focus()` on Windows `"main"`** — `tao` asynchronously overwrites `GWL_EXSTYLE` (stripping `WS_EX_TOOLWINDOW` and `WS_EX_NOACTIVATE`) and calls `SW_SHOW` (stealing focus). Always go through `stealth.rs`.
2. **Re-apply stealth & `WDA_EXCLUDEFROMCAPTURE` around every show/DPI transition** — `"main"` starts `"visible": false`, applies `0x11` + styles before `SW_SHOWNOACTIVATE` and immediately after, and re-applies on `WindowEvent::ScaleFactorChanged`.
3. **Keep `tauri-plugin-mcp-bridge` debug-only** — must stay under `#[cfg(debug_assertions)]` in `lib.rs` and inside `capabilities/dev/`; release `Mark.exe` must contain zero `mcp-bridge` code or ACLs.
4. **Never persist screenshots or API keys to disk** — captures live strictly in RAM; API key lives only in Windows Credential Manager; `settings.json`, `*.exe`, and `src-tauri/target/` are `.gitignore`d.
5. **Never add inline `<style>` tags to `ui/index.html`** — in release builds Tauri injects a `style-src` nonce that disables `'unsafe-inline'`, breaking dynamic `<style>` fallbacks; keep CSS in `src-tauri/src/ui_style.rs` and inject via `adoptedStyleSheets`.
