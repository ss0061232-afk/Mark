import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";
import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { App } from "./App";
import { SnipOverlay } from "./components/SnipOverlay";
import "./index.css";

const isSnip =
  window.location.hash === "#snip" ||
  getCurrentWebviewWindow().label === "snip";

createRoot(document.getElementById("root")!).render(
  <StrictMode>{isSnip ? <SnipOverlay /> : <App />}</StrictMode>,
);
