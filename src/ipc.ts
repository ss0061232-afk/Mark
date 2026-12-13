import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type { OverlayMode, ScrollDirection, Settings } from "./types";

export const loadSettings = (): Promise<Settings> => invoke("load_settings");
export const saveSettings = (settings: Settings): Promise<Settings> =>
  invoke("save_settings", { settings });
export const getApiKey = (): Promise<string> => invoke("get_api_key");
export const saveApiKey = (key: string): Promise<void> =>
  invoke("save_api_key", { key });
export const cancelStream = (): Promise<void> => invoke("cancel_stream");
export const submitSnipRegion = (
  x: number,
  y: number,
  width: number,
  height: number,
): Promise<void> => invoke("submit_snip_region", { x, y, width, height });
export const cancelSnip = (): Promise<void> => invoke("cancel_snip");
export const toggleInteractiveMode = (): Promise<OverlayMode> =>
  invoke("toggle_interactive_mode");

export const onAiStart = (cb: () => void): Promise<UnlistenFn> =>
  listen("ai-start", () => cb());
export const onAiChunk = (cb: (chunk: string) => void): Promise<UnlistenFn> =>
  listen<string>("ai-chunk", (e) => cb(e.payload));
export const onAiDone = (cb: () => void): Promise<UnlistenFn> =>
  listen("ai-done", () => cb());
export const onAiError = (cb: (err: string) => void): Promise<UnlistenFn> =>
  listen<string>("ai-error", (e) => cb(e.payload));
export const onModeChanged = (
  cb: (mode: OverlayMode) => void,
): Promise<UnlistenFn> => listen<OverlayMode>("mode-changed", (e) => cb(e.payload));
export const onScrollOverlay = (
  cb: (dir: ScrollDirection) => void,
): Promise<UnlistenFn> =>
  listen<ScrollDirection>("scroll-overlay", (e) => cb(e.payload));
export const onSnipReset = (cb: () => void): Promise<UnlistenFn> =>
  listen("snip-reset", () => cb());
