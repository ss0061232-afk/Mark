(() => {
  const { invoke } = window.__TAURI__.core;
  const { listen } = window.__TAURI__.event;

  const PROVIDERS = {
    hexide: {
      label: "Hexide",
      baseUrl: "https://gateway.hexide.fun/v1",
      model: "deepseek-v4.1-flash-1214",
      keyPlaceholder: "sk-hex-...",
      efforts: ["none", "minimal", "low", "medium", "high", "xhigh", "max"],
    },
    eide: {
      label: "eide.pro",
      baseUrl: "https://api.eide.pro/v1",
      model: "deepseek-v4.1-flash-1214-uncensored",
      keyPlaceholder: "prm_...",
      efforts: ["none", "minimal", "low", "medium", "high", "xhigh", "max"],
    },
    coarena: {
      label: "CoArena",
      baseUrl: "https://coarena.ai/api/v1",
      model: "deepseek-v4-1-flash-1017",
      keyPlaceholder: "coa_...",
      efforts: ["none", "low", "medium", "high", "max"],
    },
    custom: {
      label: "Custom",
      baseUrl: "",
      model: "",
      keyPlaceholder: "sk-...",
      efforts: ["none", "minimal", "low", "medium", "high", "xhigh", "max"],
    },
  };
  const EFFORT_LABELS = {
    default: "Default (server/model default)",
    none: "None (no thinking)",
    minimal: "Minimal",
    low: "Low",
    medium: "Medium",
    high: "High",
    xhigh: "Extra High (xhigh)",
    max: "Max",
    ultra: "Ultra",
  };
  const HOTKEY_KEYS = [
    "captureFull",
    "captureSnip",
    "toggleVisibility",
    "toggleMode",
    "scrollUp",
    "scrollDown",
    "cancelClear",
    "toggleTray",
  ];

  let settings = {
    provider: "hexide",
    baseUrl: PROVIDERS.hexide.baseUrl,
    model: PROVIDERS.hexide.model,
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
      toggleTray: "Ctrl+Alt+T",
    },
  };

  let showSettings = false;
  let streaming = false;
  let hasOutput = false;
  let hasError = false;
  let pinned = true;
  let lastCopyMsg = "";
  let discoveredModelEfforts = {};
  let syncGen = 0;
  let keyReqGen = 0;
  const copyTimers = new WeakMap();

  const MARKDOWN_SANITIZER = {
    elements: [
      "h1", "h2", "h3", "h4", "h5", "h6", "p", "br", "hr",
      "ul", "ol", "li", "blockquote", "pre", "code", "span", "div",
      "a", "strong", "em", "del", "s", "table", "thead", "tbody",
      "tfoot", "tr", "th", "td", "input", "button", "sup", "sub",
    ],
    attributes: [
      "class", "id", "href", "target", "rel", "title", "scope",
      "colspan", "rowspan", "type", "disabled", "checked", "role",
      "tabindex", "aria-label", "aria-hidden", "data-tex",
      "command", "commandfor", "style",
    ],
  };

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
  const errorText = document.getElementById("error-text");
  const loadingState = document.getElementById("loading-state");
  const outputEl = document.getElementById("output");
  const emptyState = document.getElementById("empty-state");

  const providerSelect = document.getElementById("provider");
  const apiKeyLabel = document.getElementById("api-key-label");
  const apiKeyInput = document.getElementById("api-key");
  const toggleKeyBtn = document.getElementById("toggle-key");
  const iconEye = document.getElementById("icon-eye");
  const iconEyeOff = document.getElementById("icon-eye-off");
  const baseUrlInput = document.getElementById("base-url");
  const modelInput = document.getElementById("model");
  const modelList = document.getElementById("model-list");
  const effortSelect = document.getElementById("reasoning-effort");
  const syncEffortsBtn = document.getElementById("sync-efforts-btn");
  const effortHint = document.getElementById("effort-hint");
  const promptInput = document.getElementById("system-prompt");
  const opacitySlider = document.getElementById("opacity-slider");
  const opacityValue = document.getElementById("opacity-value");
  const settingsStatus = document.getElementById("settings-status");
  const cancelSettingsBtn = document.getElementById("cancel-settings");
  const saveSettingsBtn = document.getElementById("save-settings");

  function setShellOpacity(val) {
    shell.style.setProperty("--shell-opacity", String(val));
  }

  function safeSetHtml(el, html) {
    if ("setHTML" in Element.prototype) {
      el.setHTML(html, { sanitizer: MARKDOWN_SANITIZER });
    } else {
      el.innerHTML = html;
    }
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
    document.getElementById("foot-tray").textContent = `${hk.toggleTray} Tray`;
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
    settingsBtn.setAttribute("aria-expanded", String(showSettings));
    settingsBtn.setAttribute("aria-label", showSettings ? "Close settings" : "Open settings");

    if (showSettings) {
      errorBox.hidden = true;
      loadingState.hidden = true;
      outputEl.hidden = true;
      emptyState.hidden = true;
      return;
    }

    if (hasError) {
      errorBox.hidden = false;
      loadingState.hidden = true;
      outputEl.hidden = true;
      emptyState.hidden = true;
    } else if (hasOutput) {
      errorBox.hidden = true;
      loadingState.hidden = true;
      outputEl.hidden = false;
      emptyState.hidden = true;
    } else {
      errorBox.hidden = true;
      loadingState.hidden = !streaming;
      outputEl.hidden = true;
      emptyState.hidden = streaming;
    }
  }

  function resetApiKeyMask() {
    apiKeyInput.type = "password";
    iconEye.hidden = false;
    iconEyeOff.hidden = true;
    toggleKeyBtn.setAttribute("aria-pressed", "false");
    toggleKeyBtn.setAttribute("aria-label", "Show API key");
  }

  function applyProviderChrome(providerId) {
    const info = PROVIDERS[providerId] || PROVIDERS.hexide;
    apiKeyLabel.textContent = `${info.label} API Key (Windows Credential Manager)`;
    apiKeyInput.placeholder = info.keyPlaceholder;
  }

  function renderEffortOptions(providerId, modelId, preferredValue) {
    const apiEfforts = modelId ? discoveredModelEfforts[modelId] : null;
    const baseEfforts =
      apiEfforts && apiEfforts.length > 0
        ? apiEfforts
        : (PROVIDERS[providerId] || PROVIDERS.hexide).efforts;

    const options = ["default"];
    for (const effort of baseEfforts) {
      if (effort && effort !== "default" && !options.includes(effort)) {
        options.push(effort);
      }
    }
    if (preferredValue && preferredValue !== "default" && !options.includes(preferredValue)) {
      options.push(preferredValue);
    }

    effortSelect.replaceChildren();
    for (const val of options) {
      const opt = document.createElement("option");
      opt.value = val;
      opt.textContent = EFFORT_LABELS[val] || val;
      effortSelect.append(opt);
    }
    effortSelect.value = preferredValue && options.includes(preferredValue) ? preferredValue : "default";
  }

  function loadProviderKey(providerId) {
    const reqId = ++keyReqGen;
    apiKeyInput.value = "";
    return invoke("get_api_key", { provider: providerId })
      .then((key) => {
        if (reqId === keyReqGen) {
          apiKeyInput.value = key || "";
        }
      })
      .catch((err) => {
        if (reqId === keyReqGen) {
          settingsStatus.textContent = String(err);
          settingsStatus.className = "status-msg status-err";
          settingsStatus.hidden = false;
        }
      });
  }

  async function syncProviderModels({ quiet }) {
    const reqId = ++syncGen;
    const url = baseUrlInput.value.trim();
    if (!url.startsWith("https://") && !url.startsWith("http://")) {
      modelList.replaceChildren();
      effortHint.textContent = "";
      effortHint.hidden = true;
      return;
    }

    syncEffortsBtn.disabled = true;
    syncEffortsBtn.textContent = "Syncing...";
    try {
      const info = await invoke("fetch_provider_models", {
        baseUrl: url,
        provider: providerSelect.value,
        apiKey: apiKeyInput.value.trim() || null,
      });
      if (reqId !== syncGen) return;

      const models = Array.isArray(info?.models) ? info.models : [];
      modelList.replaceChildren();
      for (const id of models) {
        const opt = document.createElement("option");
        opt.value = id;
        modelList.append(opt);
      }

      discoveredModelEfforts = info?.modelEfforts || {};
      const curModel = modelInput.value.trim();
      renderEffortOptions(providerSelect.value, curModel, effortSelect.value);

      const modelEfforts = discoveredModelEfforts[curModel];
      if (modelEfforts && modelEfforts.length > 0) {
        effortHint.textContent = `Synced ${models.length} models · API efforts loaded for ${curModel}`;
        effortHint.hidden = false;
      } else if (!quiet) {
        effortHint.textContent = `Synced ${models.length} models · Using built-in effort options`;
        effortHint.hidden = false;
      } else {
        effortHint.textContent = "";
        effortHint.hidden = true;
      }
    } catch {
      if (reqId !== syncGen) return;
      if (!quiet) {
        effortHint.textContent = "Could not reach /models — using built-in effort options";
        effortHint.hidden = false;
      }
    } finally {
      if (reqId === syncGen) {
        syncEffortsBtn.disabled = false;
        syncEffortsBtn.textContent = "Sync from API";
      }
    }
  }

  function populateSettingsForm() {
    const activeProvider = settings.provider || "hexide";
    providerSelect.value = activeProvider;
    baseUrlInput.value = settings.baseUrl;
    modelInput.value = settings.model;
    applyProviderChrome(activeProvider);
    renderEffortOptions(activeProvider, settings.model, settings.reasoningEffort || "default");
    promptInput.value = settings.systemPrompt;
    opacitySlider.value = String(settings.opacity);
    opacitySlider.setAttribute("aria-valuetext", `${Math.round(settings.opacity * 100)}%`);
    opacityValue.textContent = `${Math.round(settings.opacity * 100)}%`;
    for (const key of HOTKEY_KEYS) {
      document.getElementById(`hk-${key}`).value = settings.hotkeys[key] || "";
    }
    effortHint.textContent = "";
    effortHint.hidden = true;
    settingsStatus.hidden = true;
  }

  function openSettingsPanel(open, returnFocus = false) {
    showSettings = open;
    setShellOpacity(settings.opacity);
    resetApiKeyMask();
    if (open) {
      populateSettingsForm();
      void loadProviderKey(providerSelect.value);
      void syncProviderModels({ quiet: true });
      syncView();
      apiKeyInput.focus();
      return;
    }
    syncView();
    if (returnFocus) {
      settingsBtn.focus();
    }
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

  function reportCopy(button, ok) {
    const block = button.closest(".code-block");
    const status = block ? block.querySelector(".copy-status") : null;
    window.clearTimeout(copyTimers.get(button));
    button.removeAttribute("data-copied");
    button.removeAttribute("data-failed");

    let message = ok ? "Copied" : "Copy failed";
    if (message === lastCopyMsg) {
      message += "\u00A0";
    }
    lastCopyMsg = message;

    if (status) {
      status.textContent = "";
      status.className = `copy-status ${ok ? "is-ok" : "is-err"}`;
    }
    void button.offsetWidth;
    button.setAttribute(ok ? "data-copied" : "data-failed", "");
    button.textContent = ok ? "Copied" : "Copy";

    if (status) {
      const statusText = message;
      window.requestAnimationFrame(() => {
        status.textContent = statusText;
      });
    }

    copyTimers.set(
      button,
      window.setTimeout(() => {
        button.removeAttribute("data-copied");
        button.removeAttribute("data-failed");
        button.textContent = "Copy";
        if (status) {
          status.textContent = "";
          status.className = "copy-status";
        }
      }, 2000),
    );
  }

  async function copyCode(button, target) {
    const raw = target ? target.innerText.trim() : "";
    if (!raw) return;

    let ok = false;
    try {
      await navigator.clipboard.writeText(raw);
      ok = true;
    } catch {
      ok = legacyCopy(raw);
    }
    reportCopy(button, ok);
  }

  if ("CommandEvent" in window) {
    document.addEventListener(
      "command",
      (e) => {
        if (e.command === "--copy" && e.source && e.target) {
          void copyCode(e.source, e.target);
        }
      },
      true,
    );
  } else {
    document.addEventListener("click", (e) => {
      if (e.defaultPrevented) return;
      const btn = e.target.closest('button[command="--copy"]');
      if (!btn) return;
      const target = document.getElementById(btn.getAttribute("commandfor") || "");
      if (target) void copyCode(btn, target);
    });
  }

  outputEl.addEventListener("click", (e) => {
    const link = e.target.closest("a[href]");
    if (!link) return;
    e.preventDefault();
    const href = link.getAttribute("href") || "";
    if (href.startsWith("https://") || href.startsWith("http://")) {
      void invoke("open_external_url", { url: href }).catch(() => {});
    }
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
    openSettingsPanel(!showSettings, showSettings);
  });

  cancelSettingsBtn.addEventListener("click", () => {
    openSettingsPanel(false, true);
  });

  document.addEventListener("keydown", (e) => {
    if (showSettings && e.key === "Escape") {
      e.preventDefault();
      openSettingsPanel(false, true);
    }
  });

  toggleKeyBtn.addEventListener("click", () => {
    const reveal = apiKeyInput.type === "password";
    apiKeyInput.type = reveal ? "text" : "password";
    iconEye.hidden = reveal;
    iconEyeOff.hidden = !reveal;
    toggleKeyBtn.setAttribute("aria-pressed", String(reveal));
    toggleKeyBtn.setAttribute("aria-label", reveal ? "Hide API key" : "Show API key");
  });

  providerSelect.addEventListener("change", () => {
    const nextProvider = providerSelect.value;
    const preset = PROVIDERS[nextProvider] || PROVIDERS.hexide;
    applyProviderChrome(nextProvider);
    if (nextProvider !== "custom") {
      baseUrlInput.value = preset.baseUrl;
      modelInput.value = preset.model;
    }
    discoveredModelEfforts = {};
    modelList.replaceChildren();
    effortHint.textContent = "";
    effortHint.hidden = true;
    renderEffortOptions(nextProvider, modelInput.value.trim(), "default");
    void loadProviderKey(nextProvider);
    void syncProviderModels({ quiet: true });
  });

  modelInput.addEventListener("input", () => {
    renderEffortOptions(
      providerSelect.value,
      modelInput.value.trim(),
      effortSelect.value,
    );
  });

  syncEffortsBtn.addEventListener("click", () => {
    void syncProviderModels({ quiet: false });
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
      provider: providerSelect.value,
      baseUrl: baseUrlInput.value,
      model: modelInput.value,
      reasoningEffort: effortSelect.value,
      systemPrompt: promptInput.value,
      opacity: Number(opacitySlider.value),
      hotkeys,
    };

    try {
      await invoke("save_api_key", {
        key: apiKeyInput.value,
        provider: providerSelect.value,
      });
      settings = await invoke("save_settings", { settings: nextDraft });
      applyHotkeyLabels();
      setShellOpacity(settings.opacity);
      openSettingsPanel(false, true);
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
      setShellOpacity(settings.opacity);
      errorText.textContent = "";
      outputEl.replaceChildren();
      setStreaming(true);
      syncView();
    }),
    listen("ai-html", (e) => {
      const html = e.payload || "";
      hasOutput = html.length > 0;
      safeSetHtml(outputEl, html);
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
      errorText.textContent = e.payload || "Unknown error";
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
