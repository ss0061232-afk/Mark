# Mark

**Portable Windows stealth AI visual overlay built with Tauri v2 and native Win32 Rust.**

[![Rust 2021](https://img.shields.io/badge/Rust-2021-orange.svg)](https://www.rust-lang.org/)
[![Tauri v2](https://img.shields.io/badge/Tauri-v2-24C8DB.svg)](https://v2.tauri.app/)
[![Platform](https://img.shields.io/badge/Windows-10%20%2F%2011%20x64-0078D6.svg)](#requirements)
[![Frontend](https://img.shields.io/badge/Node%20%2F%20npm-Zero-2ea44f.svg)](#architecture)
[![Portable Binary](https://img.shields.io/badge/Single%20Binary-~8.7%20MiB-1f6feb.svg)](#quick-start)

Mark captures your active monitor or a selected screen region directly into RAM, streams a single-turn Markdown + KaTeX answer from an OpenAI-compatible vision API, and renders it inside an always-on-top overlay excluded from screen capture (`WDA_EXCLUDEFROMCAPTURE`).

---

## Key Features

- **Win32 Stealth Overlay** — Applies `WDA_EXCLUDEFROMCAPTURE`, `WS_EX_TOOLWINDOW`, `WS_EX_NOACTIVATE`, and click-through `WS_EX_LAYERED | WS_EX_TRANSPARENT` directly via Win32 (`stealth.rs`), keeping the window invisible to screen recorders, off the taskbar/Alt-Tab, and free from stealing focus.
- **Hideable System Tray** — Toggle both the overlay (`Ctrl+Alt+H`) and the notification-area tray icon (`Ctrl+Alt+T`, or via tray menu **Hide Tray Icon**) without unregistering global hotkeys.
- **Native Win32 Region Snip** — Dedicated `mark-snip` GDI thread renders bright/dimmed 32bpp DIBs directly (`MarkNativeSnipOverlay`) with a standard arrow cursor (`IDC_ARROW`), multi-monitor negative-coordinate & mixed-DPI handling, and instant `Esc` / right-click cancellation.
- **Stateless Vision Streaming** — Captures stay strictly in memory (resized max width `1600`px, JPEG quality `85`) and stream over shared pooled `reqwest` HTTP clients with an `O(N)` UTF-8-safe SSE parser and `requestAnimationFrame`-coalesced UI updates.
- **Multi-Provider & Reasoning Effort Control** — Built-in presets for **Hexide**, **eide.pro**, **CoArena**, and **Custom** OpenAI-compatible endpoints, `/models` discovery, and per-model `reasoning_effort` selection (`none`, `minimal`, `low`, `medium`, `high`, `xhigh`, `max`, `ultra`, or server `default`).
- **Rust Markdown, Syntax Highlighting & Offline KaTeX** — Parses Markdown/GFM tables in Rust (`pulldown-cmark` + background-warmed `syntect` `base16-ocean.dark`), renders math offline with bundled KaTeX fonts, and copies code blocks via native Win32 UTF-16 clipboard calls.
- **Portable & Zero Runtime Bloat** — Compiles into a single standalone `Mark.exe` (thin LTO, stripped symbols, zero Node/npm/Vite). `settings.json` stays portable next to the executable while API keys live exclusively in Windows Credential Manager.

---

## Default Global Hotkeys

All hotkeys can be customized in **Settings** (validated for syntax and duplicates before saving):

| Shortcut | Action |
|---|---|
| `Ctrl+Alt+S` | Capture full active monitor and ask AI |
| `Ctrl+Alt+A` | Open native Win32 region snip overlay |
| `Ctrl+Alt+H` | Show / Hide overlay window |
| `Ctrl+Alt+I` | Toggle **Stealth** (click-through) / **Interactive** mode |
| `Ctrl+Alt+T` | Show / Hide system tray icon |
| `Ctrl+Alt+Up` / `Down` | Scroll overlay content up / down |
| `Ctrl+Alt+X` | Cancel active snip or AI stream and clear output |

---

## Quick Start

### Requirements

- **OS:** Windows 10 / Windows 11 (x64)
- **Runtime:** Microsoft Edge WebView2 Runtime (pre-installed on Windows 11 and modern Windows 10)
- **API Key:** An API key for Hexide, eide.pro, CoArena, or any OpenAI-compatible vision endpoint

### Usage

1. Download `Mark.exe` from the [GitHub Releases](../../releases) page and place it in any folder (for example, `C:\Mark\Mark.exe`).
2. Run `Mark.exe`. The overlay starts in **Stealth** mode (click-through, hidden from taskbar and screen capture).
3. Press `Ctrl+Alt+I` to switch to **Interactive** mode, click the gear icon to open **Settings**, pick your provider, paste your API key, and click **Save** (stored in Windows Credential Manager).
4. Press `Ctrl+Alt+I` to return to **Stealth** mode, then press `Ctrl+Alt+S` (full monitor) or `Ctrl+Alt+A` (region snip) to analyze what is on your screen.

---

## Build from Source

Requires the [Rust toolchain](https://rustup.rs/) (MSVC target on Windows):

```powershell
# Ensure Cargo is on PATH
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH"

# Type and lint check (0 errors, 0 warnings)
cargo check --manifest-path C:\Mark\src-tauri\Cargo.toml

# Run unit tests (31 tests across ai, capture, markdown, settings, snip, stealth, ui, ui_style, hotkeys)
cargo test --manifest-path C:\Mark\src-tauri\Cargo.toml

# Build optimized standalone release binary
cargo build --release --manifest-path C:\Mark\src-tauri\Cargo.toml
Copy-Item -Force C:\Mark\src-tauri\target\release\mark.exe C:\Mark\Mark.exe
```

---

## Architecture

```text
C:\Mark
├── ui/
│   ├── index.html          # Minimal 14-line WebView host shell
│   ├── app.js              # Thin DOM/event bridge (setHTML sanitizer, rAF, KaTeX, ARIA sync)
│   └── vendor/katex/       # Offline KaTeX JS, CSS, and 20 .woff2 fonts
└── src-tauri/
    ├── Cargo.toml          # Tauri v2, Win32 APIs, thin LTO release profile
    ├── tauri.conf.json     # Window config + hardened production CSP
    ├── build.rs            # Release vs. dev capability ACL gating
    └── src/
        ├── main.rs         # Windows GUI subsystem entrypoint
        ├── lib.rs          # AppState, tray icon, global shortcuts, consolidated UI IPC
        ├── ui.rs           # Rust UI state machine, ViewModels, and HTML template renderer
        ├── ui_style.rs     # Modular Rust CSS generator (zero standalone style.css)
        ├── stealth.rs      # Win32 stealth styles, WDA_EXCLUDEFROMCAPTURE, UTF-16 clipboard
        ├── snip.rs         # Native GDI region snip overlay (MarkNativeSnipOverlay)
        ├── capture.rs      # Multi-monitor capture, clamp crop, RGBA->RGB, JPEG->base64
        ├── ai.rs           # Pooled HTTP clients, O(N) SSE parser, /models discovery
        ├── markdown.rs     # pulldown-cmark + syntect highlighting + LaTeX delimiter pass
        └── settings.rs     # Portable settings.json, provider catalog, Credential Manager
```

### Security & Privacy Invariants

- **RAM-only captures:** Screenshots are never written to disk; only transient JPEG base64 buffers are sent to your configured endpoint.
- **Credential isolation:** API keys are stored per provider in Windows Credential Manager (`mark-ai-overlay`) and never written to `settings.json`.
- **Hardened WebView:** Markdown HTML is escaped/sanitized in Rust (`markdown.rs`), re-sanitized in the DOM via `setHTML(MARKDOWN_SANITIZER)`, external links are restricted to `http://`/`https://`, and `tauri-plugin-mcp-bridge` is strictly gated to debug builds.
