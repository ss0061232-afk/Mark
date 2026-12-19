//! Stylesheet builder for the embedded Mark overlay.
//! Every visual token, layout rule, and fallback is emitted directly from Rust
//! so the static WebView ships zero standalone CSS files.

const BRAND_COLOR: &str = "#38bdf8";
const BRAND_STRONG: &str = "#0ea5e9";
const BRAND_SOFT: &str = "#7dd3fc";
const STEALTH_COLOR: &str = "#34d399";
const STEALTH_SOFT: &str = "#6ee7b7";
const DANGER_COLOR: &str = "#fb7185";
const DANGER_SOFT: &str = "#fecdd3";
const WARN_COLOR: &str = "#fbbf24";
const WARN_SOFT: &str = "#fde68a";
const SURFACE_CONTROL: &str = "rgba(2, 6, 23, 0.78)";
const SURFACE_CARD: &str = "rgba(15, 23, 42, 0.56)";
const SURFACE_ELEVATED: &str = "#0f172a";
const TEXT_PRIMARY: &str = "#f1f5f9";
const TEXT_BODY: &str = "#e2e8f0";
const TEXT_MUTED: &str = "#b8c5d6";
const BORDER_SUBTLE: &str = "rgba(148, 163, 184, 0.24)";
const BORDER_HAIRLINE: &str = "rgba(255, 255, 255, 0.08)";
const BORDER_CONTROL: &str = "rgba(148, 163, 184, 0.52)";
const SCROLLBAR_THUMB: &str = "rgba(148, 163, 184, 0.55)";

fn tokens_and_base() -> String {
    format!(
        r#":root {{
  color-scheme: dark;
  --in-oklab: ;
  --target-size: 24px;
  --brand-color: {BRAND_COLOR};
  --brand-strong: {BRAND_STRONG};
  --brand-soft: {BRAND_SOFT};
  --stealth-color: {STEALTH_COLOR};
  --stealth-soft: {STEALTH_SOFT};
  --danger-color: {DANGER_COLOR};
  --danger-soft: {DANGER_SOFT};
  --warn-color: {WARN_COLOR};
  --warn-soft: {WARN_SOFT};
  --shell-opacity: 0.82;
  --surface-control: {SURFACE_CONTROL};
  --surface-card: {SURFACE_CARD};
  --surface-elevated: {SURFACE_ELEVATED};
  --text-primary: {TEXT_PRIMARY};
  --text-body: {TEXT_BODY};
  --text-muted: {TEXT_MUTED};
  --border-subtle: {BORDER_SUBTLE};
  --border-hairline: {BORDER_HAIRLINE};
  --border-control: {BORDER_CONTROL};
  --scrollbar-thumb: {SCROLLBAR_THUMB};
  --scrollbar-track: transparent;
}}

@supports (background: linear-gradient(in oklab, white, black)) {{
  :root {{
    --in-oklab: in oklab;
  }}
}}

@media (pointer: coarse) {{
  :root {{
    --target-size: 44px;
  }}
}}

*,
*::before,
*::after {{
  box-sizing: border-box;
}}

html,
body {{
  background: transparent;
  color: var(--text-primary);
  margin: 0;
  height: 100%;
  overflow: hidden;
  font-family: "Segoe UI", system-ui, -apple-system, sans-serif;
  -webkit-font-smoothing: antialiased;
}}

::selection {{
  background: rgba(56, 189, 248, 0.34);
  color: #ffffff;
}}

[hidden] {{
  display: none !important;
}}

.visually-hidden:where(:not(:focus-within, :active)) {{
  position: absolute !important;
  clip-path: inset(50%) !important;
  overflow: hidden !important;
  width: 1px !important;
  height: 1px !important;
  margin: -1px !important;
  padding: 0 !important;
  border: 0 !important;
  white-space: nowrap !important;
}}
"#
    )
}

fn shell_and_header() -> &'static str {
    r#"#app-shell {
  container: shell / inline-size;
  display: flex;
  flex-direction: column;
  width: 100%;
  height: 100%;
  overflow: hidden;
  border-radius: 0.75rem;
  border: 1px solid var(--border-subtle);
  background-color: rgb(11 15 24 / var(--shell-opacity, 0.82));
  background-image: linear-gradient(
    180deg var(--in-oklab),
    rgba(148, 163, 184, 0.08),
    transparent 34%
  );
  backdrop-filter: blur(22px) saturate(1.15);
  box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.10);
  transition: border-color 180ms ease, box-shadow 180ms ease;
}

#app-shell[data-mode="interactive"] {
  border-color: rgba(56, 189, 248, 0.50);
  box-shadow:
    inset 0 1px 0 rgba(125, 211, 252, 0.24),
    inset 0 0 0 1px rgba(56, 189, 248, 0.10);
}

#app-shell[data-mode="interactive"] [data-tauri-drag-region] {
  cursor: grab;
}

#app-shell[data-mode="interactive"] [data-tauri-drag-region]:active {
  cursor: grabbing;
}

.app-header {
  position: relative;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 0.5rem;
  padding: 0.45rem 0.65rem 0.45rem 0.7rem;
  border-bottom: 1px solid var(--border-hairline);
  background: linear-gradient(
    180deg var(--in-oklab),
    rgba(255, 255, 255, 0.04),
    transparent
  );
  user-select: none;
  flex-shrink: 0;
}

#app-shell[data-streaming="true"] .app-header::after {
  content: "";
  position: absolute;
  inset-inline: 0;
  inset-block-end: -1px;
  block-size: 2px;
  pointer-events: none;
  background: linear-gradient(
    90deg var(--in-oklab),
    transparent,
    var(--brand-color),
    var(--brand-soft),
    transparent
  );
}

@media (prefers-reduced-motion: no-preference) {
  #app-shell[data-streaming="true"] .app-header::after {
    inline-size: 45%;
    animation: stream-sweep 1.4s ease-in-out infinite;
  }
}

@keyframes stream-sweep {
  0% {
    translate: -100% 0;
  }
  100% {
    translate: 240% 0;
  }
}

.header-left {
  display: flex;
  align-items: center;
  gap: 0.45rem;
  min-inline-size: 0;
}

.app-mark {
  width: 0.9375rem;
  height: 0.9375rem;
  flex: none;
  color: var(--brand-soft);
}

.app-title {
  font-size: 0.78rem;
  font-weight: 600;
  letter-spacing: 0.015em;
  color: var(--text-primary);
  flex: none;
}

.mode-pill {
  display: inline-flex;
  align-items: center;
  gap: 0.3rem;
  min-block-size: var(--target-size);
  min-inline-size: var(--target-size);
  border-radius: 9999px;
  padding: 0.1rem 0.5rem;
  font: inherit;
  font-size: 0.6875rem;
  font-weight: 600;
  letter-spacing: 0.02em;
  cursor: pointer;
  flex: none;
  transition: background-color 140ms ease, border-color 140ms ease, color 140ms ease;
}

.mode-dot {
  width: 0.375rem;
  height: 0.375rem;
  border-radius: 9999px;
  background: currentColor;
  flex: none;
}

.mode-stealth {
  border: 1px solid rgba(52, 211, 153, 0.55);
  background: rgba(16, 185, 129, 0.14);
  color: var(--stealth-soft);
}

.mode-stealth:hover {
  background: rgba(16, 185, 129, 0.22);
  border-color: rgba(52, 211, 153, 0.8);
}

.mode-interactive {
  border: 1px solid rgba(56, 189, 248, 0.62);
  background: rgba(14, 165, 233, 0.18);
  color: var(--brand-soft);
}

.mode-interactive:hover {
  background: rgba(14, 165, 233, 0.28);
  border-color: rgba(56, 189, 248, 0.88);
}

.model-chip {
  min-inline-size: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-family: ui-monospace, SFMono-Regular, Consolas, monospace;
  font-size: 0.65rem;
  color: var(--text-muted);
  padding: 0.1rem 0.4rem;
  border-radius: 0.25rem;
  background: rgba(255, 255, 255, 0.05);
  border: 1px solid rgba(255, 255, 255, 0.07);
}

.header-actions {
  display: flex;
  align-items: center;
  gap: 0.25rem;
  flex: none;
}

.streaming-badge {
  display: inline-flex;
  align-items: center;
  gap: 0.28rem;
  margin-inline-end: 0.15rem;
  font-size: 0.6875rem;
  font-weight: 500;
  color: var(--brand-soft);
}

.pulse-dot {
  width: 0.375rem;
  height: 0.375rem;
  border-radius: 9999px;
  background: var(--brand-color);
}

@media (prefers-reduced-motion: no-preference) {
  .pulse-dot {
    animation: pulse 1.6s cubic-bezier(0.4, 0, 0.6, 1) infinite;
  }
}

@keyframes pulse {
  50% {
    opacity: 0.32;
  }
}

.icon-btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  min-inline-size: var(--target-size);
  min-block-size: var(--target-size);
  padding: 0.28rem;
  border-radius: 0.375rem;
  border: 1px solid rgba(148, 163, 184, 0.34);
  background: rgba(255, 255, 255, 0.05);
  color: var(--text-muted);
  cursor: pointer;
  transition: background-color 140ms ease, border-color 140ms ease, color 140ms ease;
}

.icon-btn:hover:not(:disabled) {
  background: rgba(255, 255, 255, 0.12);
  border-color: var(--border-control);
  color: #ffffff;
}

.icon-btn[data-copied] {
  border-color: rgba(52, 211, 153, 0.72);
  background: rgba(16, 185, 129, 0.16);
  color: var(--stealth-soft);
}

.icon-btn[data-failed] {
  border-color: rgba(251, 113, 133, 0.72);
  background: rgba(244, 63, 94, 0.16);
  color: var(--danger-soft);
}

.icon-btn svg {
  width: 0.875rem;
  height: 0.875rem;
}

.icon-btn-stop {
  border-color: rgba(251, 113, 133, 0.62);
  background: rgba(244, 63, 94, 0.16);
  color: var(--danger-soft);
}

.icon-btn-stop:hover:not(:disabled) {
  background: rgba(244, 63, 94, 0.28);
  border-color: rgba(251, 113, 133, 0.9);
}

.icon-btn-stop svg {
  width: 0.72rem;
  height: 0.72rem;
}
"#
}

fn scroller_and_footer() -> &'static str {
    r#".main-wrap {
  position: relative;
  flex: 1 1 0%;
  min-block-size: 0;
  display: flex;
  flex-direction: column;
}

.app-main {
  flex: 1 1 0%;
  min-block-size: 0;
  overflow-y: auto;
  overflow-x: hidden;
  padding: 0.75rem 0.875rem;
  overscroll-behavior: contain;
  scroll-padding-block: 0.75rem 4.5rem;
  container-type: scroll-state;
}

.app-main::before,
.app-main::after {
  content: "";
  display: block;
  position: sticky;
  block-size: 0.85rem;
  margin-inline: -0.875rem;
  z-index: 4;
  pointer-events: none;
  opacity: 0;
  transition: opacity 180ms ease;
}

.app-main::before {
  inset-block-start: -0.75rem;
  margin-block-end: -0.85rem;
  background: radial-gradient(farthest-side at 50% 0, rgba(0, 0, 0, 0.42), transparent);
}

.app-main::after {
  inset-block-end: -0.75rem;
  margin-block-start: -0.85rem;
  background: radial-gradient(farthest-side at 50% 100%, rgba(0, 0, 0, 0.42), transparent);
}

@container scroll-state(scrollable: block-start) {
  .app-main::before {
    opacity: 1;
  }
}

@container scroll-state(scrollable: block-end) {
  .app-main::after {
    opacity: 1;
  }
}

@supports not (container-type: scroll-state) {
  .app-main::before,
  .app-main::after {
    animation: show-scroll-shadow linear both;
    animation-timeline: scroll();
  }
  .app-main::before {
    animation-range: 0 2rem;
  }
  .app-main::after {
    animation-direction: reverse;
    animation-range: calc(100% - 2rem) 100%;
  }
}

@keyframes show-scroll-shadow {
  to {
    opacity: 1;
  }
}

.jump-bottom-btn {
  position: absolute;
  inset-block-end: 0.65rem;
  inset-inline-end: 0.85rem;
  z-index: 12;
  display: inline-flex;
  align-items: center;
  gap: 0.25rem;
  min-block-size: 1.65rem;
  padding: 0.2rem 0.6rem;
  border-radius: 9999px;
  border: 1px solid rgba(56, 189, 248, 0.58);
  background: rgba(11, 15, 24, 0.92);
  color: var(--brand-soft);
  font: inherit;
  font-size: 0.6875rem;
  font-weight: 500;
  backdrop-filter: blur(12px);
  box-shadow: 0 8px 20px rgba(0, 0, 0, 0.45);
  cursor: pointer;
  transition: background-color 140ms ease, border-color 140ms ease, color 140ms ease;
}

.jump-bottom-btn:hover {
  background: rgba(14, 165, 233, 0.22);
  border-color: var(--brand-color);
  color: #ffffff;
}

.jump-bottom-btn svg {
  width: 0.75rem;
  height: 0.75rem;
}

.app-footer {
  display: grid;
  grid-template-columns: repeat(3, minmax(0, 1fr));
  align-items: center;
  justify-items: start;
  gap: 0.22rem 0.5rem;
  padding: 0.38rem 0.7rem;
  border-top: 1px solid var(--border-hairline);
  background: rgba(2, 6, 23, 0.32);
  font-size: 0.65rem;
  color: var(--text-muted);
  user-select: none;
  flex-shrink: 0;
}

.foot-item {
  display: inline-flex;
  align-items: center;
  gap: 0.25rem;
  white-space: nowrap;
}

.foot-label {
  color: var(--text-muted);
}

kbd {
  display: inline-block;
  border-radius: 0.25rem;
  border: 1px solid rgba(148, 163, 184, 0.26);
  background: rgba(255, 255, 255, 0.08);
  padding: 0.06rem 0.3rem;
  font-family: ui-monospace, SFMono-Regular, Consolas, monospace;
  font-size: 0.625rem;
  line-height: 1.35;
  color: var(--text-primary);
}
"#
}

fn views() -> &'static str {
    r#".empty-state {
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  min-block-size: 100%;
  text-align: center;
  font-size: 0.75rem;
  color: var(--text-muted);
  padding: 0.75rem 0.5rem;
  gap: 0.85rem;
}

.empty-state p {
  margin: 0;
}

.empty-emblem {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 2.75rem;
  height: 2.75rem;
  border-radius: 0.75rem;
  border: 1px solid rgba(56, 189, 248, 0.32);
  background: linear-gradient(
    135deg var(--in-oklab),
    rgba(56, 189, 248, 0.14),
    rgba(15, 23, 42, 0.6)
  );
  color: var(--brand-soft);
  box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.12);
}

.empty-emblem svg {
  width: 1.35rem;
  height: 1.35rem;
}

.empty-title {
  margin: 0;
  font-size: 0.95rem;
  font-weight: 600;
  letter-spacing: -0.01em;
  color: #f8fafc;
  text-wrap: balance;
}

.setup-banner {
  display: flex;
  align-items: center;
  gap: 0.4rem;
  width: 100%;
  max-inline-size: 22rem;
  padding: 0.45rem 0.65rem;
  border-radius: 0.5rem;
  border: 1px solid rgba(251, 191, 36, 0.42);
  background: rgba(120, 53, 15, 0.34);
  color: var(--warn-soft);
  font-size: 0.72rem;
  text-align: start;
}

.setup-banner svg {
  width: 0.9rem;
  height: 0.9rem;
  flex: none;
  color: var(--warn-color);
}

.setup-banner span {
  flex: 1 1 auto;
  min-inline-size: 0;
}

.btn-inline-accent {
  flex: none;
  min-block-size: var(--target-size);
  padding: 0.15rem 0.5rem;
  border-radius: 0.35rem;
  border: 1px solid rgba(251, 191, 36, 0.55);
  background: rgba(251, 191, 36, 0.16);
  color: #fef3c7;
  font: inherit;
  font-size: 0.6875rem;
  font-weight: 600;
  cursor: pointer;
  transition: background-color 140ms ease, border-color 140ms ease;
}

.btn-inline-accent:hover {
  background: rgba(251, 191, 36, 0.28);
  border-color: var(--warn-color);
}

.quick-actions {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 0.55rem;
  width: 100%;
  max-inline-size: 22rem;
}

.quick-card {
  display: flex;
  flex-direction: column;
  align-items: flex-start;
  gap: 0.55rem;
  min-block-size: 4.25rem;
  padding: 0.65rem 0.7rem;
  border-radius: 0.625rem;
  border: 1px solid var(--border-subtle);
  background: var(--surface-card);
  color: var(--text-primary);
  font: inherit;
  text-align: start;
  cursor: pointer;
  box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.06);
  transition: background-color 140ms ease, border-color 140ms ease;
}

.quick-card:hover {
  border-color: rgba(56, 189, 248, 0.55);
  background: rgba(30, 41, 59, 0.72);
}

.quick-card-head {
  display: flex;
  align-items: center;
  gap: 0.4rem;
}

.quick-card-head svg {
  width: 0.95rem;
  height: 0.95rem;
  color: var(--brand-soft);
  flex: none;
}

.quick-card-title {
  font-size: 0.75rem;
  font-weight: 600;
  color: var(--text-primary);
}

.empty-sub {
  max-inline-size: 22rem;
  font-size: 0.72rem;
  line-height: 1.5;
  color: var(--text-muted);
  text-wrap: pretty;
}

.error-box {
  border-radius: 0.625rem;
  border: 1px solid rgba(251, 113, 133, 0.42);
  background: rgba(76, 5, 25, 0.58);
  padding: 0.8rem;
  font-size: 0.75rem;
  color: var(--danger-soft);
  overflow-wrap: break-word;
}

.error-head {
  display: flex;
  align-items: center;
  gap: 0.4rem;
  font-weight: 600;
  color: #ffe4e6;
  margin-block-end: 0.4rem;
}

.error-head svg {
  width: 0.95rem;
  height: 0.95rem;
  flex: none;
  color: var(--danger-color);
}

.error-text {
  margin: 0;
  white-space: pre-wrap;
  overflow-wrap: anywhere;
  line-height: 1.5;
}

.error-actions {
  display: flex;
  flex-wrap: wrap;
  gap: 0.45rem;
  margin-block-start: 0.7rem;
}

.loading-state {
  min-block-size: 100%;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 0.55rem;
  padding: 1rem;
  text-align: center;
}

.loading-title {
  font-size: 0.84rem;
  font-weight: 500;
  color: var(--text-primary);
}

.loading-sub {
  font-family: ui-monospace, SFMono-Regular, Consolas, monospace;
  font-size: 0.68rem;
  color: var(--text-muted);
}

@property --arc-start {
  syntax: "<angle>";
  inherits: false;
  initial-value: 0deg;
}

@property --arc-end {
  syntax: "<angle>";
  inherits: false;
  initial-value: 0deg;
}

@property --progress-dash-animation {
  syntax: "*";
  inherits: false;
  initial-value: , progress-dash 2.6s ease-in-out infinite;
}

progress.loading-spinner:indeterminate::-webkit-progress-bar {
  display: none;
  background: none;
}

progress.loading-spinner:indeterminate::-webkit-progress-value {
  display: none;
  background: none;
}

progress.loading-spinner:indeterminate::-moz-progress-bar {
  display: none;
  background: none;
}

progress.loading-spinner:indeterminate::slider-fill {
  display: none;
  background: none;
}

progress.loading-spinner:indeterminate {
  --_from: calc(90deg + var(--arc-start, 0deg));
  --_to: calc(90deg + var(--arc-end, 158deg));
  --size: 1.85rem;
  --thickness: 2.5px;
  --spinner-color: var(--brand-color);
  --track-color: rgba(148, 163, 184, 0.24);
  --spinner-duration: 1.1s;
  --_used-spinner-duration: var(--spinner-duration);

  display: block;
  inline-size: var(--size);
  block-size: var(--size);
  border-radius: 50%;
  appearance: none;
  background: conic-gradient(
      from var(--_from),
      var(--spinner-color) calc(var(--_to) - var(--_from)),
      transparent 0
    )
    var(--track-color);
  animation:
    progress-spin var(--_used-spinner-duration) linear infinite
    var(--progress-dash-animation, );
}

@supports (background-clip: border-area) {
  progress.loading-spinner:indeterminate {
    background-clip: border-area;
    border: var(--thickness) solid transparent;
    background-origin: border-box;
  }
}

@supports not (background-clip: border-area) {
  progress.loading-spinner:indeterminate {
    --clip-boundary: calc(100% - var(--thickness));
    mask-image: radial-gradient(
      farthest-side,
      transparent var(--clip-boundary),
      black var(--clip-boundary)
    );
    border: 0;
  }
}

@media (prefers-reduced-motion: reduce) {
  progress.loading-spinner:indeterminate {
    --_used-spinner-duration: 6s;
    --progress-dash-animation: ;
    --arc-end: 158deg;
  }
}

@keyframes progress-spin {
  to {
    rotate: 1turn;
  }
}

@keyframes progress-dash {
  from {
    --arc-start: 0deg;
    --arc-end: 12deg;
  }
  50% {
    --arc-start: 100deg;
    --arc-end: 345deg;
  }
  to {
    --arc-start: 360deg;
    --arc-end: 372deg;
  }
}
"#
}

fn settings_and_controls() -> &'static str {
    r#".settings-form {
  display: flex;
  flex-direction: column;
  gap: 0.7rem;
  font-size: 0.75rem;
  color: var(--text-body);
}

.settings-head {
  display: flex;
  flex-direction: column;
  gap: 0.12rem;
}

.settings-title {
  margin: 0;
  font-size: 0.95rem;
  font-weight: 600;
  letter-spacing: -0.01em;
  color: #f8fafc;
  text-wrap: balance;
}

.settings-sub {
  margin: 0;
  font-size: 0.6875rem;
  color: var(--text-muted);
}

.settings-card {
  display: flex;
  flex-direction: column;
  gap: 0.65rem;
  padding: 0.7rem;
  border-radius: 0.625rem;
  border: 1px solid var(--border-subtle);
  background: var(--surface-card);
  box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.05);
}

.section-heading {
  margin: 0;
  font-size: 0.7rem;
  font-weight: 600;
  letter-spacing: 0.04em;
  text-transform: uppercase;
  color: var(--brand-soft);
}

.field {
  display: flex;
  flex-direction: column;
  gap: 0.25rem;
}

.field label {
  display: block;
  font-weight: 500;
  color: var(--text-body);
}

.req-mark {
  color: var(--danger-color);
  font-weight: 600;
}

.label-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 0.5rem;
}

.input-row {
  display: flex;
  gap: 0.375rem;
}

.settings-form input[type="text"],
.settings-form input[type="password"],
.settings-form input[type="url"],
.settings-form select,
.settings-form textarea {
  width: 100%;
  min-block-size: 1.95rem;
  border-radius: 0.4rem;
  border: 1px solid var(--border-control);
  background: var(--surface-control);
  padding: 0.36rem 0.6rem;
  font: inherit;
  color: var(--text-primary);
  transition: border-color 140ms ease, background-color 140ms ease;
}

.settings-form input:not([type="range"]):hover,
.settings-form select:hover,
.settings-form textarea:hover {
  border-color: rgba(203, 213, 225, 0.72);
}

.settings-form textarea {
  resize: vertical;
  min-block-size: 3.75rem;
  line-height: 1.45;
}

.auto-grow {
  field-sizing: content;
  width: 100%;
  height: auto;
  min-block-size: 3.5lh;
  max-block-size: 9lh;
}

.settings-form :is(input:not([type="range"]), select, textarea):user-invalid {
  border-color: var(--danger-color);
}

.settings-form input::placeholder {
  color: #94a3b8;
}

.field-error {
  display: none;
  margin: 0;
  font-size: 0.6875rem;
  color: var(--danger-soft);
}

.settings-form :is(input, select, textarea):is(:user-invalid, [aria-invalid="true"]) ~ .field-error {
  display: block;
}

.brand-select option {
  background: var(--surface-elevated);
  color: var(--text-primary);
}

.brand-select,
.brand-select::picker(select) {
  appearance: base-select;
}

.brand-select {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 0.5rem;
  width: 100%;
  cursor: pointer;
}

.brand-select::picker-icon {
  color: var(--text-muted);
  transition: rotate 150ms ease;
}

.brand-select:open::picker-icon {
  rotate: 180deg;
}

.brand-select::picker(select) {
  background: var(--surface-elevated);
  color: var(--text-primary);
  border: 1px solid var(--border-control);
  border-radius: 0.5rem;
  padding: 0.25rem;
  margin-block-start: 0.25rem;
  max-block-size: 13.5rem;
  overflow-y: auto;
  box-shadow: 0 14px 32px rgba(0, 0, 0, 0.55);
}

.brand-select option {
  padding: 0.4rem 0.55rem;
  border-radius: 0.35rem;
  color: var(--text-body);
  cursor: pointer;
}

.brand-select option:hover,
.brand-select option:focus-visible {
  background: rgba(56, 189, 248, 0.16);
  color: #ffffff;
}

.brand-select option:checked {
  background: rgba(56, 189, 248, 0.12);
  color: var(--brand-soft);
  font-weight: 500;
}

.brand-select option::checkmark {
  color: var(--brand-color);
}

.brand-slider {
  --slider-track-size: 0.375rem;
  --slider-thumb-size: 0.95rem;
  --slider-track-radius: 999px;
  --slider-thumb-radius: 50%;
  --slider-track-color: rgba(148, 163, 184, 0.38);
  --slider-fill-color: var(--brand-color);
  --slider-thumb-color: #f8fafc;
  --slider-direction: to right;
  --attr-min: attr(min type(<number>), 0.4);
  --attr-max: attr(max type(<number>), 0.95);
  --control-value: attr(value type(<number>), 0.82);
  --slider-progress: calc(
    progress(var(--control-value), var(--attr-min), var(--attr-max)) * 100%
  );

  appearance: none;
  inline-size: 100%;
  block-size: 1.5rem;
  margin: 0;
  padding: 0;
  border: 0;
  background: transparent;
  cursor: pointer;
}

@supports not (opacity: progress(1, 0, 100)) {
  .brand-slider {
    --slider-progress: calc(
      (var(--control-value) - var(--attr-min)) /
      (var(--attr-max) - var(--attr-min)) * 100%
    );
  }
}

.brand-slider::-webkit-slider-runnable-track {
  block-size: var(--slider-track-size);
  border: 0;
  border-radius: var(--slider-track-radius);
  background: linear-gradient(
    var(--slider-direction),
    var(--slider-fill-color) var(--slider-progress),
    var(--slider-track-color) var(--slider-progress)
  );
}

.brand-slider::-webkit-slider-thumb {
  -webkit-appearance: none;
  appearance: none;
  inline-size: var(--slider-thumb-size);
  block-size: var(--slider-thumb-size);
  margin-block-start: calc((var(--slider-track-size) - var(--slider-thumb-size)) / 2);
  border: 2px solid var(--brand-color);
  border-radius: var(--slider-thumb-radius);
  background: var(--slider-thumb-color);
  box-shadow: 0 2px 6px rgba(0, 0, 0, 0.45);
}

.brand-slider::-moz-range-track {
  block-size: var(--slider-track-size);
  border: 0;
  border-radius: var(--slider-track-radius);
  background: var(--slider-track-color);
}

.brand-slider::-moz-range-progress {
  block-size: var(--slider-track-size);
  border-radius: var(--slider-track-radius);
  background: var(--slider-fill-color);
}

.brand-slider::-moz-range-thumb {
  inline-size: var(--slider-thumb-size);
  block-size: var(--slider-thumb-size);
  border: 2px solid var(--brand-color);
  border-radius: var(--slider-thumb-radius);
  background: var(--slider-thumb-color);
  box-shadow: 0 2px 6px rgba(0, 0, 0, 0.45);
}

.value-badge {
  display: inline-block;
  padding: 0.08rem 0.4rem;
  border-radius: 0.25rem;
  background: rgba(56, 189, 248, 0.14);
  border: 1px solid rgba(56, 189, 248, 0.34);
  font-size: 0.6875rem;
  font-weight: 600;
  color: var(--brand-soft);
}

.tabular-nums {
  font-variant-numeric: tabular-nums;
}

.eye-btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  min-width: 2.1rem;
  min-block-size: 1.95rem;
  padding: 0 0.45rem;
  border-radius: 0.4rem;
  border: 1px solid var(--border-control);
  background: rgba(15, 23, 42, 0.85);
  color: var(--text-muted);
  cursor: pointer;
  flex: none;
  transition: background-color 140ms ease, color 140ms ease;
}

.eye-btn:hover:not(:disabled) {
  background: #1e293b;
  color: #ffffff;
}

.eye-btn svg {
  width: 0.9rem;
  height: 0.9rem;
}

.link-btn {
  display: inline-flex;
  align-items: center;
  min-block-size: var(--target-size);
  border: none;
  background: none;
  padding: 0.1rem 0.25rem;
  font: inherit;
  font-size: 0.7rem;
  font-weight: 500;
  color: var(--brand-color);
  cursor: pointer;
  transition: color 140ms ease;
}

.link-btn:hover:not(:disabled) {
  color: var(--brand-soft);
  text-decoration: underline;
  text-underline-offset: 2px;
}

.link-btn:disabled {
  opacity: 0.58;
  cursor: default;
}

.field-hint {
  margin: 0;
  font-size: 0.67rem;
  line-height: 1.4;
  color: var(--text-muted);
}

.disclosure-card {
  gap: 0;
  padding: 0;
  overflow: hidden;
}

.disclosure-summary {
  list-style: none;
  display: flex;
  align-items: center;
  gap: 0.45rem;
  min-block-size: 2.35rem;
  padding: 0.5rem 0.7rem;
  font-size: 0.72rem;
  font-weight: 600;
  color: var(--text-primary);
  cursor: pointer;
  user-select: none;
  transition: background-color 140ms ease;
}

.disclosure-summary::-webkit-details-marker {
  display: none;
}

.disclosure-summary:hover {
  background: rgba(255, 255, 255, 0.04);
}

.disclosure-chevron {
  inline-size: 0.45rem;
  block-size: 0.45rem;
  flex: none;
  border-inline-end: 1.75px solid var(--brand-soft);
  border-block-end: 1.75px solid var(--brand-soft);
  rotate: -45deg;
  translate: -1px 0;
}

details[open] > .disclosure-summary > .disclosure-chevron {
  rotate: 45deg;
  translate: 0 -1px;
}

@media (prefers-reduced-motion: no-preference) {
  .disclosure-chevron {
    transition: rotate 180ms ease, translate 180ms ease;
  }
}

.summary-meta {
  margin-inline-start: auto;
  font-size: 0.67rem;
  font-weight: 400;
  color: var(--text-muted);
}

.disclosure-body {
  display: flex;
  flex-direction: column;
  gap: 0.55rem;
  padding: 0 0.7rem 0.7rem;
  border-top: 1px solid var(--border-hairline);
}

.disclosure-meta-row {
  padding-block-start: 0.45rem;
}

.disclosure-card::details-content {
  interpolate-size: allow-keywords;
  overflow: clip;
  contain: layout;
}

.disclosure-card:not([open])::details-content {
  block-size: 0;
}

@media (prefers-reduced-motion: no-preference) {
  .disclosure-card::details-content {
    transition: block-size, content-visibility, display;
    transition-duration: 240ms;
    transition-timing-function: ease-in-out;
    transition-behavior: allow-discrete;
  }
}

.hotkeys-grid {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(9.25rem, 1fr));
  gap: 0.45rem;
}

.hotkeys-grid > div {
  display: flex;
  flex-direction: column;
  gap: 0.18rem;
}

.hotkeys-grid label {
  font-size: 0.67rem;
  font-weight: 400;
  color: var(--text-muted);
}

.hotkeys-grid input {
  min-block-size: 1.75rem;
  padding: 0.24rem 0.48rem;
  border-radius: 0.35rem;
  border-color: var(--border-control);
  background: rgba(15, 23, 42, 0.85);
  font-family: ui-monospace, SFMono-Regular, Consolas, monospace;
  font-size: 0.7rem;
}

.status-msg {
  margin: 0;
  border-radius: 0.45rem;
  padding: 0.4rem 0.6rem;
  font-size: 0.72rem;
}

.status-err {
  border: 1px solid rgba(251, 113, 133, 0.45);
  background: rgba(76, 5, 25, 0.62);
  color: var(--danger-soft);
}

.form-actions {
  position: sticky;
  inset-block-end: -0.75rem;
  z-index: 6;
  display: flex;
  align-items: center;
  justify-content: flex-end;
  gap: 0.5rem;
  margin: 0.2rem -0.875rem -0.75rem;
  padding: 0.6rem 0.875rem;
  border-top: 1px solid var(--border-hairline);
  background: rgba(11, 15, 24, 0.96);
  backdrop-filter: blur(14px);
}

.btn-secondary,
.btn-primary,
.btn-ghost {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  min-block-size: 1.9rem;
  border-radius: 0.4rem;
  padding: 0.34rem 0.78rem;
  font: inherit;
  font-size: 0.75rem;
  cursor: pointer;
  transition: background-color 140ms ease, border-color 140ms ease, color 140ms ease;
}

.btn-sm {
  min-block-size: 1.7rem;
  padding: 0.24rem 0.6rem;
  font-size: 0.7rem;
}

.btn-secondary {
  border: 1px solid var(--border-control);
  background: rgba(15, 23, 42, 0.85);
  color: var(--text-body);
}

.btn-secondary:hover:not(:disabled) {
  background: #1e293b;
  color: #ffffff;
}

.btn-ghost {
  border: 1px solid transparent;
  background: transparent;
  color: var(--text-muted);
}

.btn-ghost:hover:not(:disabled) {
  background: rgba(255, 255, 255, 0.08);
  color: #ffffff;
}

.btn-primary {
  border: none;
  background: var(--brand-strong);
  font-weight: 600;
  color: #020617;
}

.btn-primary:hover:not(:disabled) {
  background: var(--brand-color);
}

.btn-primary:disabled {
  opacity: 0.6;
  cursor: default;
}

.overlay-scroll {
  scrollbar-width: auto;
  scrollbar-color: var(--scrollbar-thumb) var(--scrollbar-track);
}

@supports not (scrollbar-color: auto) {
  .overlay-scroll::-webkit-scrollbar {
    width: 8px;
    height: 8px;
  }
  .overlay-scroll::-webkit-scrollbar-thumb {
    background: var(--scrollbar-thumb);
    border-radius: 999px;
  }
  .overlay-scroll::-webkit-scrollbar-track {
    background: var(--scrollbar-track);
  }
}

:is(a, button, input, select, textarea, summary, [tabindex]):focus-visible {
  outline: 2px solid var(--brand-color);
  outline-offset: 2px;
}

@media (prefers-reduced-motion: no-preference) {
  button {
    transition-property: background-color, border-color, color, scale;
    transition-duration: 140ms;
    transition-timing-function: ease-out;
  }
  button:active:not(:disabled) {
    scale: 0.97;
  }
}
"#
}

fn markdown() -> &'static str {
    r#".markdown-body {
  font-size: 0.875rem;
  line-height: 1.6;
  color: var(--text-body);
  overflow-wrap: break-word;
}

.markdown-body :where(a, code) {
  overflow-wrap: anywhere;
}

.markdown-body :is(h1, h2, h3, h4),
.markdown-body th {
  text-wrap: balance;
}

.markdown-body :is(p, blockquote, li) {
  text-wrap: pretty;
}

.markdown-body > *:first-child {
  margin-top: 0;
}

.markdown-body > *:last-child {
  margin-bottom: 0;
}

.markdown-body h1,
.markdown-body h2,
.markdown-body h3,
.markdown-body h4 {
  color: #f8fafc;
  font-weight: 600;
  letter-spacing: -0.01em;
  margin: 0.95rem 0 0.42rem;
  line-height: 1.3;
}

.markdown-body h1 {
  font-size: 1.125rem;
  padding-bottom: 0.25rem;
  border-bottom: 1px solid var(--border-hairline);
}

.markdown-body h2 {
  font-size: 1rem;
}

.markdown-body h3 {
  font-size: 0.92rem;
}

.markdown-body p,
.markdown-body ul,
.markdown-body ol,
.markdown-body blockquote {
  margin: 0.48rem 0;
}

.markdown-body ul,
.markdown-body ol {
  padding-left: 1.35rem;
}

.markdown-body ul {
  list-style: disc;
}

.markdown-body ul ul {
  list-style: circle;
}

.markdown-body ol {
  list-style: decimal;
}

.markdown-body li > input[type="checkbox"] {
  accent-color: var(--brand-color);
  margin-inline-end: 0.35rem;
  vertical-align: middle;
}

.markdown-body hr {
  border: 0;
  border-top: 1px solid var(--border-subtle);
  margin: 0.9rem 0;
}

.markdown-body strong {
  color: #f8fafc;
  font-weight: 600;
}

.markdown-body del {
  color: var(--text-muted);
}

.markdown-body blockquote {
  border-inline-start: 2.5px solid rgba(56, 189, 248, 0.62);
  background: rgba(56, 189, 248, 0.06);
  border-radius: 0 0.35rem 0.35rem 0;
  padding: 0.4rem 0.7rem;
  color: #cbd5e1;
}

.markdown-body blockquote > *:first-child {
  margin-top: 0;
}

.markdown-body blockquote > *:last-child {
  margin-bottom: 0;
}

.markdown-body a {
  color: var(--brand-soft);
  text-decoration-thickness: 1px;
  text-underline-offset: 2px;
}

.markdown-body a:hover {
  color: #bae6fd;
  text-decoration-thickness: 2px;
}

.markdown-body :not(pre) > code {
  background: rgba(15, 23, 42, 0.85);
  border: 1px solid rgba(148, 163, 184, 0.28);
  border-radius: 0.25rem;
  padding: 0.08rem 0.32rem;
  font-family: ui-monospace, SFMono-Regular, Consolas, monospace;
  font-size: 0.82em;
  color: var(--brand-soft);
}

.code-block {
  margin: 0.7rem 0;
  border-radius: 0.5rem;
  border: 1px solid var(--border-subtle);
  background: rgba(2, 6, 23, 0.9);
  overflow: hidden;
}

.code-header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 0.5rem;
  padding: 0.28rem 0.45rem 0.28rem 0.68rem;
  border-bottom: 1px solid var(--border-hairline);
  background: rgba(30, 41, 59, 0.52);
}

.code-lang {
  font-family: ui-monospace, SFMono-Regular, Consolas, monospace;
  font-size: 0.65rem;
  font-weight: 500;
  letter-spacing: 0.03em;
  color: var(--text-muted);
  text-transform: lowercase;
}

.code-actions {
  display: flex;
  align-items: center;
  gap: 0.25rem;
}

.code-block pre {
  margin: 0;
  overflow-x: auto;
  padding: 0.65rem 0.75rem;
  font-family: ui-monospace, SFMono-Regular, Consolas, monospace;
  font-size: 0.76rem;
  line-height: 1.58;
}

.copy-btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  min-inline-size: var(--target-size);
  min-block-size: var(--target-size);
  padding: 0.1rem 0.45rem;
  border-radius: 0.3rem;
  border: 1px solid rgba(148, 163, 184, 0.38);
  background: rgba(15, 23, 42, 0.88);
  font: inherit;
  font-size: 0.68rem;
  font-weight: 500;
  color: var(--text-body);
  cursor: pointer;
}

.copy-btn:hover:not(:disabled) {
  background: #1e293b;
  border-color: var(--border-control);
  color: #ffffff;
}

.copy-btn[data-copied] {
  border-color: rgba(52, 211, 153, 0.7);
  background: rgba(16, 185, 129, 0.16);
  color: var(--stealth-soft);
}

.copy-btn[data-failed] {
  border-color: rgba(251, 113, 133, 0.7);
  background: rgba(244, 63, 94, 0.16);
  color: var(--danger-soft);
}

.table-wrap {
  overflow-x: auto;
  max-inline-size: 100%;
  margin: 0.7rem 0;
  border-radius: 0.5rem;
  border: 1px solid var(--border-subtle);
}

.markdown-body table {
  width: 100%;
  border-collapse: collapse;
  margin: 0;
  font-size: 0.8rem;
}

.markdown-body th,
.markdown-body td {
  padding: 0.38rem 0.58rem;
  text-align: start;
  border-bottom: 1px solid rgba(148, 163, 184, 0.18);
}

.markdown-body th + th,
.markdown-body td + td {
  border-inline-start: 1px solid rgba(148, 163, 184, 0.14);
}

.markdown-body tbody tr:last-child td {
  border-bottom: 0;
}

.markdown-body th {
  background: rgba(30, 41, 59, 0.82);
  color: #f8fafc;
  font-weight: 600;
}

.markdown-body tbody tr:nth-child(even) {
  background: rgba(255, 255, 255, 0.03);
}

.markdown-body .katex-display {
  overflow-x: auto;
  overflow-y: hidden;
  padding: 0.35rem 0.15rem;
  margin: 0.6rem 0;
}
"#
}

fn responsive_and_a11y() -> &'static str {
    r#"@container shell (inline-size < 24rem) {
  .model-chip {
    display: none;
  }
}

@container shell (inline-size < 21.5rem) {
  .quick-actions {
    grid-template-columns: 1fr;
  }
  .app-footer {
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 0.18rem 0.4rem;
  }
}

@media (prefers-contrast: more) {
  :root {
    --border-subtle: rgba(226, 232, 240, 0.55);
    --border-control: rgba(226, 232, 240, 0.85);
    --scrollbar-thumb: rgba(226, 232, 240, 0.9);
    --text-muted: #e2e8f0;
  }
}

@media (forced-colors: active) {
  #app-shell,
  .icon-btn,
  .mode-pill,
  .copy-btn,
  .btn-secondary,
  .btn-primary,
  .btn-inline-accent,
  .error-box,
  .code-block,
  .settings-card,
  .quick-card,
  .setup-banner,
  .jump-bottom-btn,
  .table-wrap {
    border-color: CanvasText;
  }

  .brand-slider::-webkit-slider-runnable-track {
    background: CanvasText;
  }

  .brand-slider::-webkit-slider-thumb {
    background: Highlight;
    border-color: CanvasText;
  }

  .brand-slider::-moz-range-track {
    background: CanvasText;
  }

  .brand-slider::-moz-range-progress,
  .brand-slider::-moz-range-thumb {
    background: Highlight;
  }

  progress.loading-spinner:indeterminate {
    forced-color-adjust: none;
    --spinner-color: CanvasText;
    --track-color: Canvas;
  }

  :is(a, button, input, select, textarea, summary, [tabindex]):focus-visible {
    outline-color: Highlight;
  }

  .code-block pre code {
    forced-color-adjust: none;
    background: #020617;
    color: #e2e8f0;
  }
}
"#
}

pub fn render_css() -> String {
    let base = tokens_and_base();
    let sections = [
        base.as_str(),
        shell_and_header(),
        scroller_and_footer(),
        views(),
        settings_and_controls(),
        markdown(),
        responsive_and_a11y(),
    ];
    let total_len: usize = sections.iter().map(|s| s.len()).sum();
    let mut out = String::with_capacity(total_len);
    for section in sections {
        out.push_str(section);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rendered_css_has_balanced_braces_and_required_rules() {
        let css = render_css();
        let opens = css.bytes().filter(|&b| b == b'{').count();
        let closes = css.bytes().filter(|&b| b == b'}').count();
        assert_eq!(opens, closes, "unbalanced CSS braces");
        assert!(opens > 100);

        assert_eq!(css.matches("[hidden]").count(), 1);
        assert!(css.contains("[hidden] {\n  display: none !important;\n}"));
        for needle in [
            "#app-shell",
            ".brand-select",
            ".brand-slider",
            ".code-header",
            ".app-footer",
            "progress.loading-spinner:indeterminate",
            "@supports not (container-type: scroll-state)",
            "@supports not (opacity: progress(1, 0, 100))",
            "@supports not (background-clip: border-area)",
            "@container shell (inline-size < 24rem)",
            "@media (forced-colors: active)",
        ] {
            assert!(css.contains(needle), "missing CSS rule: {needle}");
        }
    }
}
