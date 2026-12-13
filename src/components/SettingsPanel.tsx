import { Eye, EyeOff } from "lucide-react";
import { useEffect, useState, type FormEvent } from "react";
import { getApiKey, saveApiKey, saveSettings } from "../ipc";
import { DEFAULT_BASE_URL, DEFAULT_MODEL, type HotkeyConfig, type ReasoningEffort, type Settings } from "../types";

interface SettingsPanelProps {
  settings: Settings;
  onSaved: (next: Settings) => void;
  onCancel: () => void;
  onPreviewOpacity: (opacity: number) => void;
}

const HOTKEY_FIELDS: Array<{ key: keyof HotkeyConfig; label: string }> = [
  { key: "captureFull", label: "Full Monitor Capture" },
  { key: "captureSnip", label: "Region Snip" },
  { key: "toggleVisibility", label: "Show / Hide" },
  { key: "toggleMode", label: "Toggle Mode" },
  { key: "scrollUp", label: "Scroll Up" },
  { key: "scrollDown", label: "Scroll Down" },
  { key: "cancelClear", label: "Cancel / Clear" },
];

export function SettingsPanel({
  settings,
  onSaved,
  onCancel,
  onPreviewOpacity,
}: SettingsPanelProps) {
  const [draft, setDraft] = useState<Settings>(settings);
  const [apiKey, setApiKey] = useState("");
  const [showKey, setShowKey] = useState(false);
  const [saving, setSaving] = useState(false);
  const [status, setStatus] = useState<{ kind: "ok" | "err"; text: string } | null>(
    null,
  );

  useEffect(() => {
    setDraft(settings);
  }, [settings]);

  useEffect(() => {
    getApiKey()
      .then((k) => setApiKey(k))
      .catch((err) => setStatus({ kind: "err", text: String(err) }));
  }, []);

  async function handleSubmit(e: FormEvent) {
    e.preventDefault();
    setSaving(true);
    setStatus(null);
    try {
      await saveApiKey(apiKey);
      const saved = await saveSettings(draft);
      onSaved(saved);
      setStatus({ kind: "ok", text: "Saved" });
    } catch (err) {
      setStatus({ kind: "err", text: String(err) });
    } finally {
      setSaving(false);
    }
  }

  return (
    <form onSubmit={handleSubmit} className="space-y-3 text-xs text-slate-200">
      <div>
        <label htmlFor="api-key" className="mb-1 block font-medium text-slate-300">
          Coarena API Key (Windows Credential Manager)
        </label>
        <div className="flex gap-1.5">
          <input
            id="api-key"
            type={showKey ? "text" : "password"}
            value={apiKey}
            onChange={(e) => setApiKey(e.target.value)}
            placeholder="coa_..."
            autoComplete="off"
            className="w-full rounded-md border border-white/15 bg-slate-950/75 px-2.5 py-1.5 text-slate-100 placeholder:text-slate-500"
          />
          <button
            type="button"
            onClick={() => setShowKey((v) => !v)}
            aria-label={showKey ? "Hide API key" : "Show API key"}
            className="inline-flex min-w-8 items-center justify-center rounded-md border border-white/15 bg-slate-900/80 px-2 text-slate-300 hover:bg-slate-800 hover:text-white cursor-pointer"
          >
            {showKey ? <EyeOff className="h-3.5 w-3.5" /> : <Eye className="h-3.5 w-3.5" />}
          </button>
        </div>
      </div>

      <div>
        <div className="mb-1 flex items-center justify-between">
          <label htmlFor="base-url" className="font-medium text-slate-300">
            Base URL
          </label>
          <button
            type="button"
            onClick={() =>
              setDraft((d) => ({
                ...d,
                baseUrl: DEFAULT_BASE_URL,
                model: DEFAULT_MODEL,
              }))
            }
            className="text-[11px] text-sky-400 hover:text-sky-300 cursor-pointer"
          >
            Use Coarena DeepSeek preset
          </button>
        </div>
        <input
          id="base-url"
          type="url"
          value={draft.baseUrl}
          onChange={(e) => setDraft((d) => ({ ...d, baseUrl: e.target.value }))}
          className="w-full rounded-md border border-white/15 bg-slate-950/75 px-2.5 py-1.5 text-slate-100"
        />
      </div>

      <div>
        <label htmlFor="model" className="mb-1 block font-medium text-slate-300">
          Model
        </label>
        <input
          id="model"
          type="text"
          value={draft.model}
          onChange={(e) => setDraft((d) => ({ ...d, model: e.target.value }))}
          className="w-full rounded-md border border-white/15 bg-slate-950/75 px-2.5 py-1.5 text-slate-100"
        />
      </div>

      <div>
        <label
          htmlFor="reasoning-effort"
          className="mb-1 block font-medium text-slate-300"
        >
          Reasoning Effort
        </label>
        <select
          id="reasoning-effort"
          value={draft.reasoningEffort}
          onChange={(e) =>
            setDraft((d) => ({
              ...d,
              reasoningEffort: e.target.value as ReasoningEffort,
            }))
          }
          className="w-full rounded-md border border-white/15 bg-slate-950/75 px-2.5 py-1.5 text-slate-100"
        >
          <option value="default">Default (server/model default)</option>
          <option value="low">Low</option>
          <option value="medium">Medium</option>
          <option value="high">High</option>
        </select>
      </div>

      <div>
        <label htmlFor="system-prompt" className="mb-1 block font-medium text-slate-300">
          System Prompt
        </label>
        <textarea
          id="system-prompt"
          rows={3}
          value={draft.systemPrompt}
          onChange={(e) => setDraft((d) => ({ ...d, systemPrompt: e.target.value }))}
          className="overlay-scroll w-full rounded-md border border-white/15 bg-slate-950/75 px-2.5 py-1.5 text-slate-100"
        />
      </div>

      <div>
        <div className="mb-1 flex items-center justify-between">
          <label htmlFor="opacity-slider" className="font-medium text-slate-300">
            Opacity
          </label>
          <span className="tabular-nums text-slate-300">
            {Math.round(draft.opacity * 100)}%
          </span>
        </div>
        <input
          id="opacity-slider"
          type="range"
          min="0.40"
          max="0.95"
          step="0.01"
          value={draft.opacity}
          aria-valuetext={`${Math.round(draft.opacity * 100)}%`}
          onChange={(e) => {
            const val = Number(e.target.value);
            setDraft((d) => ({ ...d, opacity: val }));
            onPreviewOpacity(val);
          }}
          className="w-full cursor-pointer"
        />
      </div>

      <fieldset className="rounded-lg border border-white/10 bg-slate-950/45 p-2.5">
        <legend className="px-1 text-[11px] font-medium text-slate-300">
          Global Hotkeys
        </legend>
        <div className="grid grid-cols-2 gap-2">
          {HOTKEY_FIELDS.map(({ key, label }) => (
            <div key={key}>
              <label
                htmlFor={`hk-${key}`}
                className="mb-0.5 block text-[11px] text-slate-400"
              >
                {label}
              </label>
              <input
                id={`hk-${key}`}
                type="text"
                value={draft.hotkeys[key]}
                onChange={(e) =>
                  setDraft((d) => ({
                    ...d,
                    hotkeys: { ...d.hotkeys, [key]: e.target.value },
                  }))
                }
                className="w-full rounded border border-white/12 bg-slate-900/80 px-2 py-1 font-mono text-[11px] text-slate-100"
              />
            </div>
          ))}
        </div>
      </fieldset>

      {status && (
        <p
          role="status"
          className={`rounded border px-2 py-1 text-[11px] ${
            status.kind === "err"
              ? "border-rose-400/40 bg-rose-950/60 text-rose-200"
              : "border-emerald-400/40 bg-emerald-950/60 text-emerald-200"
          }`}
        >
          {status.text}
        </p>
      )}

      <div className="flex items-center justify-end gap-2 pt-1">
        <button
          type="button"
          onClick={() => {
            onPreviewOpacity(settings.opacity);
            onCancel();
          }}
          className="rounded-md border border-white/15 bg-slate-900/80 px-3 py-1.5 text-slate-300 hover:bg-slate-800 cursor-pointer"
        >
          Cancel
        </button>
        <button
          type="submit"
          disabled={saving}
          className="rounded-md bg-sky-500 px-3 py-1.5 font-medium text-slate-950 hover:bg-sky-400 disabled:opacity-60 cursor-pointer"
        >
          {saving ? "Saving..." : "Save"}
        </button>
      </div>
    </form>
  );
}
