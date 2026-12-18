(() => {
  const { invoke } = window.__TAURI__.core;
  const { listen } = window.__TAURI__.event;

  let settings = null;
  let providers = [];
  let providerById = {};
  let hotkeySpecs = [];

  let showSettings = false;
  let streaming = false;
  let hasOutput = false;
  let hasError = false;
  let pinned = true;
  let lastCopyMsg = "";
  let keyReqGen = 0;
  let effortReqGen = 0;
  let activeSyncs = 0;
  let pendingHtml = null;
  let htmlRafId = 0;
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
  const hotkeysGrid = document.getElementById("hotkeys-grid");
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
    if (!settings) return;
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
    const info = providerById[providerId] || providers[0];
    if (!info) return;
    apiKeyLabel.textContent = info.keyLabel;
    apiKeyInput.placeholder = info.keyPlaceholder;
  }

  function applyEffortOptions(resolved) {
    effortSelect.replaceChildren();
    for (const item of resolved.options) {
      const opt = document.createElement("option");
      opt.value = item.value;
      opt.textContent = item.label;
      effortSelect.append(opt);
    }
    effortSelect.value = resolved.selected;
  }

  function refreshEfforts(providerId, modelId, preferred, clearDiscovered = false) {
    const reqId = ++effortReqGen;
    return invoke("resolve_effort_options", {
      provider: providerId,
      model: modelId,
      preferred,
      clearDiscovered,
    })
      .then((resolved) => {
        if (reqId !== effortReqGen) return false;
        applyEffortOptions(resolved);
        return true;
      })
      .catch(() => false);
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
    const requestedModel = modelInput.value.trim();
    const activeProvider = providerSelect.value;
    activeSyncs += 1;
    syncEffortsBtn.disabled = true;
    syncEffortsBtn.textContent = "Syncing...";
    try {
      const res = await invoke("fetch_provider_models", {
        baseUrl: baseUrlInput.value,
        provider: activeProvider,
        model: requestedModel,
        preferredEffort: effortSelect.value,
        quiet,
        apiKey: apiKeyInput.value.trim() || null,
      });
      if (res.stale) return;

      modelList.replaceChildren();
      for (const id of res.models) {
        const opt = document.createElement("option");
        opt.value = id;
        modelList.append(opt);
      }

      if (modelInput.value.trim() === requestedModel) {
        applyEffortOptions(res.efforts);
      } else {
        void refreshEfforts(activeProvider, modelInput.value.trim(), effortSelect.value, false);
      }

      effortHint.textContent = res.hint;
      effortHint.hidden = !res.hint;
    } catch (err) {
      if (!quiet) {
        effortHint.textContent = String(err);
        effortHint.hidden = false;
      }
    } finally {
      activeSyncs -= 1;
      if (activeSyncs === 0) {
        syncEffortsBtn.disabled = false;
        syncEffortsBtn.textContent = "Sync from API";
      }
    }
  }

  function populateSettingsForm() {
    if (!settings) return;
    const activeProvider = providerById[settings.provider]
      ? settings.provider
      : (providers[0]?.id || "hexide");
    providerSelect.value = activeProvider;
    baseUrlInput.value = settings.baseUrl;
    modelInput.value = settings.model;
    applyProviderChrome(activeProvider);
    promptInput.value = settings.systemPrompt;
    opacitySlider.value = String(settings.opacity);
    opacitySlider.setAttribute("aria-valuetext", `${Math.round(settings.opacity * 100)}%`);
    opacityValue.textContent = `${Math.round(settings.opacity * 100)}%`;
    for (const spec of hotkeySpecs) {
      const input = document.getElementById(`hk-${spec.key}`);
      if (input) input.value = settings.hotkeys[spec.key] || "";
    }
    effortHint.textContent = "";
    effortHint.hidden = true;
    settingsStatus.hidden = true;
  }

  async function openSettingsPanel(open, returnFocus = false) {
    showSettings = open;
    if (settings) setShellOpacity(settings.opacity);
    resetApiKeyMask();
    if (open) {
      if (providers.length === 0) await bootstrapReady;
      if (!showSettings) return;
      populateSettingsForm();
      void loadProviderKey(providerSelect.value);
      void refreshEfforts(
        providerSelect.value,
        settings.model,
        settings.reasoningEffort || "default",
        true,
      ).then((applied) => {
        if (applied) void syncProviderModels({ quiet: true });
      });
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

  function flushPendingHtml() {
    if (htmlRafId) {
      window.cancelAnimationFrame(htmlRafId);
      htmlRafId = 0;
    }
    if (pendingHtml === null) return;
    const html = pendingHtml;
    pendingHtml = null;
    hasOutput = html.length > 0;
    safeSetHtml(outputEl, html);
    renderMath(outputEl);
    syncView();
    if (pinned) {
      scrollArea.scrollTop = scrollArea.scrollHeight;
    }
  }

  function clearPendingHtml() {
    if (htmlRafId) {
      window.cancelAnimationFrame(htmlRafId);
      htmlRafId = 0;
    }
    pendingHtml = null;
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
      await invoke("copy_text", { text: raw });
      ok = true;
    } catch {
      ok = false;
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
    if (href && href !== "#") {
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
    void openSettingsPanel(!showSettings, showSettings);
  });

  cancelSettingsBtn.addEventListener("click", () => {
    void openSettingsPanel(false, true);
  });

  document.addEventListener("keydown", (e) => {
    if (showSettings && e.key === "Escape") {
      e.preventDefault();
      void openSettingsPanel(false, true);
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
    const preset = providerById[nextProvider] || providers[0];
    applyProviderChrome(nextProvider);
    if (preset && nextProvider !== "custom") {
      baseUrlInput.value = preset.baseUrl;
      modelInput.value = preset.model;
    }
    modelList.replaceChildren();
    effortHint.textContent = "";
    effortHint.hidden = true;
    void loadProviderKey(nextProvider);
    void refreshEfforts(nextProvider, modelInput.value.trim(), "default", true).then((applied) => {
      if (applied) void syncProviderModels({ quiet: true });
    });
  });

  modelInput.addEventListener("input", () => {
    void refreshEfforts(
      providerSelect.value,
      modelInput.value.trim(),
      effortSelect.value,
      false,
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
    for (const spec of hotkeySpecs) {
      const input = document.getElementById(`hk-${spec.key}`);
      hotkeys[spec.key] = input ? input.value : "";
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
      settings = await invoke("save_settings", {
        settings: nextDraft,
        apiKey: apiKeyInput.value,
      });
      applyHotkeyLabels();
      setShellOpacity(settings.opacity);
      await openSettingsPanel(false, true);
    } catch (err) {
      settingsStatus.textContent = String(err);
      settingsStatus.className = "status-msg status-err";
      settingsStatus.hidden = false;
    } finally {
      saveSettingsBtn.disabled = false;
      saveSettingsBtn.textContent = "Save";
    }
  });

  function buildCatalogControls() {
    providerSelect.replaceChildren();
    for (const p of providers) {
      const opt = document.createElement("option");
      opt.value = p.id;
      opt.textContent = p.optionLabel;
      providerSelect.append(opt);
    }

    hotkeysGrid.replaceChildren();
    for (const spec of hotkeySpecs) {
      const wrap = document.createElement("div");
      const label = document.createElement("label");
      label.setAttribute("for", `hk-${spec.key}`);
      label.textContent = spec.label;
      const input = document.createElement("input");
      input.id = `hk-${spec.key}`;
      input.name = spec.key;
      input.type = "text";
      input.spellcheck = false;
      input.setAttribute("autocapitalize", "none");
      input.setAttribute("autocorrect", "off");
      wrap.append(label, input);
      hotkeysGrid.append(wrap);
    }
  }

  const bootstrapReady = invoke("get_ui_bootstrap")
    .then((boot) => {
      settings = boot.settings;
      providers = boot.providers;
      providerById = Object.fromEntries(providers.map((p) => [p.id, p]));
      hotkeySpecs = boot.hotkeySpecs;
      buildCatalogControls();
      setMode(boot.mode);
      applyHotkeyLabels();
      setShellOpacity(settings.opacity);
      if (boot.startupError) {
        hasError = true;
        errorText.textContent = boot.startupError;
        syncView();
      }
    })
    .catch(() => {});

  void Promise.all([
    listen("ai-start", () => {
      clearPendingHtml();
      showSettings = false;
      hasError = false;
      hasOutput = false;
      pinned = true;
      if (settings) setShellOpacity(settings.opacity);
      errorText.textContent = "";
      outputEl.replaceChildren();
      setStreaming(true);
      syncView();
    }),
    listen("ai-html", (e) => {
      pendingHtml = e.payload || "";
      if (!htmlRafId) {
        htmlRafId = window.requestAnimationFrame(flushPendingHtml);
      }
    }),
    listen("ai-done", () => {
      flushPendingHtml();
      setStreaming(false);
      syncView();
    }),
    listen("ai-error", (e) => {
      clearPendingHtml();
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
