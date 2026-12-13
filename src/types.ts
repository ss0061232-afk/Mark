export interface HotkeyConfig {
  captureFull: string;
  captureSnip: string;
  toggleVisibility: string;
  toggleMode: string;
  scrollUp: string;
  scrollDown: string;
  cancelClear: string;
}

export interface Settings {
  baseUrl: string;
  model: string;
  systemPrompt: string;
  opacity: number;
  hotkeys: HotkeyConfig;
}

export type OverlayMode = "stealth" | "interactive";
export type ScrollDirection = "up" | "down";

export const DEFAULT_BASE_URL = "https://coarena.ai/api/v1";
