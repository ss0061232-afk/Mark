(() => {
  const { invoke } = window.__TAURI__.core;
  const { listen } = window.__TAURI__.event;

  const DEFAULT_BASE_URL = "https://coarena.ai/api/v1";
  const DEFAULT_MODEL = "deepseek-v4-1-flash-1017";
  const HOTKEY_KEYS = [
    "captureFull",
    "captureSnip",
    "toggleVisibility",
    "toggleMode",
    "scrollUp",
    "scrollDown",
    "cancelClear",
  ];

  let settings = {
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

  let showSettings = false;
  let streaming = false;
  let hasOutput = false;
  let hasError = false;
  let pinned = true;
  const copyTimers = new WeakMap();

  const shell = document.getElementById("app-shell");
  const modeBtn = document.getElementById("mode-btn");
  const streamingBadge = document.getElementById("streaming-badge");
  const stopBtn = document.getElementById("stop-btn");
  const settingsBtn = document.getElementById("settings-btn");
  const iconGear = document.getElementById("icon-gear");
  const iconClose = document.getElementById("icon-close");
  const scrollArea = document.getElementById("scroll-area");
  const settingsPanel = document.getElementById("settings-panel");
  const errorBox = document.getElementById("error-box");
  const outputEl = document.getElementById("output");
  const emptyState = document.getElementById("empty-state");

  const apiKeyInput = document.getElementById("api-key");
  const toggleKeyBtn = document.getElementById("toggle-key");
  const iconEye = document.getElementById("icon-eye");
  const iconEyeOff = document.getElementById("icon-eye-off");
  const baseUrlInput = document.getElementById("base-url");
  const presetBtn = document.getElementById("preset-btn");
  const modelInput = document.getElementById("model");
  const effortSelect = document.getElementById("reasoning-effort");
  const promptInput = document.getElementById("system-prompt");
  const opacitySlider = document.getElementById("opacity-slider");
  const opacityValue = document.getElementById("opacity-value");
  const settingsStatus = document.getElementById("settings-status");
  const cancelSettingsBtn = document.getElementById("cancel-settings");
  const saveSettingsBtn = document.getElementById("save-settings");

  function setShellOpacity(val) {
    shell.style.backgroundColor = `rgba(13, 16, 23, ${val})`;
  }

  function applyHotkeyLabels() {
    const hk = settings.hotkeys;
    document.getElementById("hint-full").textContent = hk.captureFull;
    document.getElementById("hint-snip").textContent = hk.captureSnip;
    document.getElementById("hint-mode").textContent = hk.toggleMode;
    document.getElementById("foot-full").textContent = `${hk.captureFull} Full`;
    document.getElementById("foot-snip").textContent = `${hk.captureSnip} Snip`;
    document.getElementById("foot-mode").textContent = `${hk.toggleMode} Mode`;
    document.getElementById("foot-hide").textContent = `${hk.toggleVisibility} Hide`;
    document.getElementById("foot-clear").textContent = `${hk.cancelClear} Clear`;
  }

  function setMode(mode) {
    const interactive = mode === "interactive";
    modeBtn.textContent = interactive ? "INTERACTIVE" : "STEALTH";
    modeBtn.className = `mode-pill ${interactive ? "mode-interactive" : "mode-stealth"}`;
  }

  function setStreaming(active) {
    streaming = active;
    streamingBadge.hidden = !active;
    stopBtn.hidden = !active;
  }

  function syncView() {
    settingsPanel.hidden = !showSettings;
    iconGear.hidden = showSettings;
    iconClose.hidden = !showSettings;
    settingsBtn.setAttribute("aria-label", showSettings ? "Close settings" : "Open settings");

    if (showSettings) {
      errorBox.hidden = true;
      outputEl.hidden = true;
      emptyState.hidden = true;
      return;
    }

    if (hasError) {
      errorBox.hidden = false;
      outputEl.hidden = true;
      emptyState.hidden = true;
    } else if (hasOutput) {
      errorBox.hidden = true;
      outputEl.hidden = false;
      emptyState.hidden = true;
    } else {
      errorBox.hidden = true;
      outputEl.hidden = true;
      emptyState.hidden = streaming;
    }
  }

  function populateSettingsForm() {
    baseUrlInput.value = settings.baseUrl;
    modelInput.value = settings.model;
    effortSelect.value = settings.reasoningEffort || "default";
    promptInput.value = settings.systemPrompt;
    opacitySlider.value = String(settings.opacity);
    opacitySlider.setAttribute("aria-valuetext", `${Math.round(settings.opacity * 100)}%`);
    opacityValue.textContent = `${Math.round(settings.opacity * 100)}%`;
    for (const key of HOTKEY_KEYS) {
      document.getElementById(`hk-${key}`).value = settings.hotkeys[key] || "";
    }
    settingsStatus.hidden = true;
  }

  function openSettingsPanel(open) {
    showSettings = open;
    setShellOpacity(settings.opacity);
    if (open) {
      populateSettingsForm();
      invoke("get_api_key")
        .then((key) => {
          apiKeyInput.value = key || "";
        })
        .catch((err) => {
          settingsStatus.textContent = String(err);
          settingsStatus.className = "status-msg status-err";
          settingsStatus.hidden = false;
        });
    }
    syncView();
  }

  function renderMath(root) {
    if (!window.katex || typeof window.katex.render !== "function") return;
    const nodes = root.querySelectorAll(".math-inline, .math-display");
    for (const el of nodes) {
      const tex = el.getAttribute("data-tex") || "";
      const displayMode = el.classList.contains("math-display");
      window.katex.render(tex, el, { displayMode, throwOnError: false });
    }
  }

  function legacyCopy(text) {
    const prev = document.activeElement;
    const area = document.createElement("textarea");
    area.value = text;
    area.setAttribute("readonly", "");
    area.style.cssText = "position:fixed;inset-block-start:0;opacity:0";
    document.body.append(area);
    area.select();
    try {
      return document.execCommand("copy");
    } finally {
      area.remove();
      if (prev && typeof prev.focus === "function") {
        prev.focus({ preventScroll: true });
      }
    }
  }

  outputEl.addEventListener("click", async (e) => {
    const btn = e.target.closest(".copy-btn");
    if (!btn) return;
    const block = btn.closest(".code-block");
    const pre = block ? block.querySelector("pre") : null;
    const raw = pre ? pre.innerText.trim() : "";
    if (!raw) return;

    let ok = false;
    try {
      await navigator.clipboard.writeText(raw);
      ok = true;
    } catch {
      ok = legacyCopy(raw);
    }

    const status = block.querySelector(".copy-status");
    if (!status) return;
    const prevTimer = copyTimers.get(status);
    if (prevTimer) window.clearTimeout(prevTimer);

    status.textContent = ok ? "Copied" : "Copy failed";
    status.className = `copy-status ${ok ? "is-ok" : "is-err"}`;
    btn.textContent = ok ? "Copied" : "Copy";
    copyTimers.set(
      status,
      window.setTimeout(() => {
        status.textContent = "";
        status.className = "copy-status";
        btn.textContent = "Copy";
      }, 2000),
    );
  });

  scrollArea.addEventListener("scroll", () => {
    const dist = scrollArea.scrollHeight - scrollArea.scrollTop - scrollArea.clientHeight;
    pinned = dist <= 40;
  });

  modeBtn.addEventListener("click", () => {
    void invoke("toggle_interactive_mode").catch(() => {});
  });

  stopBtn.addEventListener("click", () => {
    void invoke("cancel_stream").catch(() => {});
  });

  settingsBtn.addEventListener("click", () => {
    openSettingsPanel(!showSettings);
  });

  cancelSettingsBtn.addEventListener("click", () => {
    openSettingsPanel(false);
  });

  toggleKeyBtn.addEventListener("click", () => {
    const reveal = apiKeyInput.type === "password";
    apiKeyInput.type = reveal ? "text" : "password";
    iconEye.hidden = reveal;
    iconEyeOff.hidden = !reveal;
    toggleKeyBtn.setAttribute("aria-label", reveal ? "Hide API key" : "Show API key");
  });

  presetBtn.addEventListener("click", () => {
    baseUrlInput.value = DEFAULT_BASE_URL;
    modelInput.value = DEFAULT_MODEL;
  });

  opacitySlider.addEventListener("input", () => {
    const val = Number(opacitySlider.value);
    const pct = `${Math.round(val * 100)}%`;
    opacityValue.textContent = pct;
    opacitySlider.setAttribute("aria-valuetext", pct);
    setShellOpacity(val);
  });

  settingsPanel.addEventListener("submit", async (e) => {
    e.preventDefault();
    saveSettingsBtn.disabled = true;
    saveSettingsBtn.textContent = "Saving...";
    settingsStatus.hidden = true;

    const hotkeys = {};
    for (const key of HOTKEY_KEYS) {
      hotkeys[key] = document.getElementById(`hk-${key}`).value;
    }

    const nextDraft = {
      baseUrl: baseUrlInput.value,
      model: modelInput.value,
      reasoningEffort: effortSelect.value,
      systemPrompt: promptInput.value,
      opacity: Number(opacitySlider.value),
      hotkeys,
    };

    try {
      await invoke("save_api_key", { key: apiKeyInput.value });
      settings = await invoke("save_settings", { settings: nextDraft });
      applyHotkeyLabels();
      setShellOpacity(settings.opacity);
      openSettingsPanel(false);
    } catch (err) {
      settingsStatus.textContent = String(err);
      settingsStatus.className = "status-msg status-err";
      settingsStatus.hidden = false;
    } finally {
      saveSettingsBtn.disabled = false;
      saveSettingsBtn.textContent = "Save";
    }
  });

  invoke("load_settings")
    .then((loaded) => {
      settings = loaded;
      applyHotkeyLabels();
      setShellOpacity(settings.opacity);
    })
    .catch(() => {});

  void Promise.all([
    listen("ai-start", () => {
      showSettings = false;
      hasError = false;
      hasOutput = false;
      pinned = true;
      errorBox.textContent = "";
      outputEl.innerHTML = "";
      setStreaming(true);
      syncView();
    }),
    listen("ai-html", (e) => {
      const html = e.payload || "";
      hasOutput = html.length > 0;
      outputEl.innerHTML = html;
      renderMath(outputEl);
      syncView();
      if (pinned) {
        scrollArea.scrollTop = scrollArea.scrollHeight;
      }
    }),
    listen("ai-done", () => {
      setStreaming(false);
      syncView();
    }),
    listen("ai-error", (e) => {
      setStreaming(false);
      hasError = true;
      errorBox.textContent = e.payload || "Unknown error";
      syncView();
    }),
    listen("mode-changed", (e) => {
      setMode(e.payload);
    }),
    listen("scroll-overlay", (e) => {
      scrollArea.scrollBy({
        top: e.payload === "up" ? -160 : 160,
        behavior: "smooth",
      });
    }),
  ]);
})();
