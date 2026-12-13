import { Settings as SettingsIcon, Square, X } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { MarkdownView } from "./components/MarkdownView";
import { SettingsPanel } from "./components/SettingsPanel";
import {
  cancelStream,
  loadSettings,
  onAiChunk,
  onAiDone,
  onAiError,
  onAiStart,
  onModeChanged,
  onScrollOverlay,
  toggleInteractiveMode,
} from "./ipc";
import { DEFAULT_BASE_URL, DEFAULT_MODEL, type OverlayMode, type Settings } from "./types";

const FALLBACK_SETTINGS: Settings = {
  baseUrl: DEFAULT_BASE_URL,
  model: DEFAULT_MODEL,
  reasoningEffort: "default",
  systemPrompt: "",
  opacity: 0.82,
  hotkeys: {
    captureFull: "Ctrl+Alt+S",
    captureSnip: "Ctrl+Alt+A",
    toggleVisibility: "Ctrl+Alt+H",
    toggleMode: "Ctrl+Alt+I",
    scrollUp: "Ctrl+Alt+Up",
    scrollDown: "Ctrl+Alt+Down",
    cancelClear: "Ctrl+Alt+X",
  },
};

export function App() {
  const [settings, setSettings] = useState<Settings>(FALLBACK_SETTINGS);
  const [previewOpacity, setPreviewOpacity] = useState<number | null>(null);
  const [mode, setMode] = useState<OverlayMode>("stealth");
  const [showSettings, setShowSettings] = useState(false);
  const [streaming, setStreaming] = useState(false);
  const [output, setOutput] = useState("");
  const [error, setError] = useState<string | null>(null);

  const scrollRef = useRef<HTMLDivElement>(null);
  const pinnedRef = useRef(true);

  useEffect(() => {
    loadSettings()
      .then((s) => setSettings(s))
      .catch(() => {});

    const cleanups: Array<() => void> = [];
    let cancelled = false;

    Promise.all([
      onAiStart(() => {
        setShowSettings(false);
        setError(null);
        setOutput("");
        setStreaming(true);
        pinnedRef.current = true;
      }),
      onAiChunk((chunk) => {
        setOutput((prev) => prev + chunk);
      }),
      onAiDone(() => {
        setStreaming(false);
      }),
      onAiError((msg) => {
        setStreaming(false);
        setError(msg);
      }),
      onModeChanged((nextMode) => {
        setMode(nextMode);
      }),
      onScrollOverlay((dir) => {
        const el = scrollRef.current;
        if (!el) return;
        el.scrollBy({ top: dir === "up" ? -160 : 160, behavior: "smooth" });
      }),
    ]).then((unsubs) => {
      if (cancelled) {
        unsubs.forEach((u) => u());
      } else {
        cleanups.push(...unsubs);
      }
    });

    return () => {
      cancelled = true;
      cleanups.forEach((u) => u());
    };
  }, []);

  useEffect(() => {
    const el = scrollRef.current;
    if (!el || !pinnedRef.current) return;
    el.scrollTop = el.scrollHeight;
  }, [output]);

  function handleScroll() {
    const el = scrollRef.current;
    if (!el) return;
    const distanceFromBottom = el.scrollHeight - el.scrollTop - el.clientHeight;
    pinnedRef.current = distanceFromBottom <= 40;
  }

  const effectiveOpacity = previewOpacity ?? settings.opacity;

  return (
    <div
      style={{ backgroundColor: `rgba(13, 16, 23, ${effectiveOpacity})` }}
      className="flex h-full w-full flex-col overflow-hidden rounded-xl border border-white/15 backdrop-blur-xl shadow-2xl"
    >
      <header
        data-tauri-drag-region
        className="flex items-center justify-between gap-2 border-b border-white/10 px-3 py-2 select-none"
      >
        <div data-tauri-drag-region className="flex items-center gap-2">
          <span className="text-xs font-semibold tracking-wide text-slate-100">
            Mark
          </span>
          <button
            type="button"
            onClick={() => void toggleInteractiveMode()}
            title="Toggle Stealth / Interactive"
            className={`rounded-full border px-2 py-0.5 text-[10px] font-semibold tracking-wider cursor-pointer ${
              mode === "interactive"
                ? "border-sky-400/50 bg-sky-500/20 text-sky-300"
                : "border-emerald-400/40 bg-emerald-500/15 text-emerald-300"
            }`}
          >
            {mode === "interactive" ? "INTERACTIVE" : "STEALTH"}
          </button>
          {streaming && (
            <span className="inline-flex items-center gap-1 text-[10px] text-sky-300">
              <span className="h-1.5 w-1.5 rounded-full bg-sky-400 animate-pulse" />
              Streaming
            </span>
          )}
        </div>

        <div className="flex items-center gap-1">
          {streaming && (
            <button
              type="button"
              onClick={() => void cancelStream()}
              aria-label="Stop stream"
              className="inline-flex min-w-6 min-h-6 items-center justify-center rounded border border-rose-400/35 bg-rose-500/15 px-1.5 text-[11px] text-rose-200 hover:bg-rose-500/25 cursor-pointer"
            >
              <Square className="h-3 w-3" aria-hidden="true" />
            </button>
          )}
          <button
            type="button"
            onClick={() => {
              setPreviewOpacity(null);
              setShowSettings((v) => !v);
            }}
            aria-label={showSettings ? "Close settings" : "Open settings"}
            className="inline-flex min-w-6 min-h-6 items-center justify-center rounded border border-white/12 bg-white/5 p-1 text-slate-300 hover:bg-white/12 hover:text-white cursor-pointer"
          >
            {showSettings ? (
              <X className="h-3.5 w-3.5" aria-hidden="true" />
            ) : (
              <SettingsIcon className="h-3.5 w-3.5" aria-hidden="true" />
            )}
          </button>
        </div>
      </header>

      <main
        ref={scrollRef}
        onScroll={handleScroll}
        className="overlay-scroll flex-1 overflow-y-auto px-3.5 py-3"
      >
        {showSettings ? (
          <SettingsPanel
            settings={settings}
            onPreviewOpacity={setPreviewOpacity}
            onSaved={(next) => {
              setSettings(next);
              setPreviewOpacity(null);
              setShowSettings(false);
            }}
            onCancel={() => {
              setPreviewOpacity(null);
              setShowSettings(false);
            }}
          />
        ) : error ? (
          <div
            role="alert"
            className="rounded-lg border border-rose-400/35 bg-rose-950/60 p-3 text-xs text-rose-200 whitespace-pre-wrap"
          >
            {error}
          </div>
        ) : output ? (
          <MarkdownView content={output} />
        ) : (
          <div className="flex h-full flex-col items-center justify-center text-center text-xs text-slate-400 space-y-2 px-4">
            <p className="text-sm font-medium text-slate-200">
              Stateless Visual Overlay Ready
            </p>
            <p className="leading-relaxed">
              Press <kbd className="rounded bg-white/10 px-1.5 py-0.5 font-mono text-slate-200">{settings.hotkeys.captureFull}</kbd> for full monitor or{" "}
              <kbd className="rounded bg-white/10 px-1.5 py-0.5 font-mono text-slate-200">{settings.hotkeys.captureSnip}</kbd> to snip a region.
            </p>
            <p className="text-[11px] text-slate-500">
              Press <kbd className="rounded bg-white/10 px-1 py-0.5 font-mono text-slate-300">{settings.hotkeys.toggleMode}</kbd> to toggle Interactive mode for dragging, copying, and Settings.
            </p>
          </div>
        )}
      </main>

      <footer className="flex flex-wrap items-center justify-between gap-x-2 gap-y-0.5 border-t border-white/10 px-3 py-1.5 text-[10px] text-slate-400">
        <span>{settings.hotkeys.captureFull} Full</span>
        <span>{settings.hotkeys.captureSnip} Snip</span>
        <span>{settings.hotkeys.toggleMode} Mode</span>
        <span>{settings.hotkeys.toggleVisibility} Hide</span>
        <span>{settings.hotkeys.cancelClear} Clear</span>
      </footer>
    </div>
  );
}
