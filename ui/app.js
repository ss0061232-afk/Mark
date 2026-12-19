(() => {
  const { invoke } = window.__TAURI__.core;
  const { listen } = window.__TAURI__.event;

  let settings = null;
  let providers = [];
  let providerById = {};
  let hotkeySpecs = [];

  let currentMode = "stealth";
  let hasApiKey = true;
  let showSettings = false;
  let streaming = false;
  let hasOutput = false;
  let hasError = false;
  let pinned = true;
  let lastAnnounce = "";
  let keyReqGen = 0;
  let effortReqGen = 0;
  let activeSyncs = 0;
  let pendingHtml = null;
  let htmlRafId = 0;
  let copyAllTimer = 0;
  let announceTimer = 0;
  const copyTimers = new WeakMap();
  const flaggedFields = new WeakSet();
  const announcedFields = new WeakSet();
  const reducedMotionQuery = window.matchMedia("(prefers-reduced-motion: reduce)");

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
  const announcer = document.getElementById("sr-announcer");
  const modeBtn = document.getElementById("mode-btn");
  const modeLabel = document.getElementById("mode-label");
  const modelChip = document.getElementById("model-chip");
  const streamingBadge = document.getElementById("streaming-badge");
  const stopBtn = document.getElementById("stop-btn");
  const copyAllBtn = document.getElementById("copy-all-btn");
  const iconCopy = document.getElementById("icon-copy");
  const iconCheck = document.getElementById("icon-check");
  const clearBtn = document.getElementById("clear-btn");
  const settingsBtn = document.getElementById("settings-btn");
  const iconGear = document.getElementById("icon-gear");
  const iconClose = document.getElementById("icon-close");
  const scrollArea = document.getElementById("scroll-area");
  const jumpBottomBtn = document.getElementById("jump-bottom-btn");
  const settingsPanel = document.getElementById("settings-panel");
  const errorBox = document.getElementById("error-box");
  const errorText = document.getElementById("error-text");
  const errorSettingsBtn = document.getElementById("error-settings-btn");
  const errorDismissBtn = document.getElementById("error-dismiss-btn");
  const loadingState = document.getElementById("loading-state");
  const loadingModel = document.getElementById("loading-model");
  const outputEl = document.getElementById("output");
  const emptyState = document.getElementById("empty-state");
  const keyWarning = document.getElementById("key-warning");
  const keyWarningText = document.getElementById("key-warning-text");
  const setupKeyBtn = document.getElementById("setup-key-btn");
  const actionFullBtn = document.getElementById("action-full");
  const actionSnipBtn = document.getElementById("action-snip");
  const emptyModeHint = document.getElementById("empty-mode-hint");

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
  const hotkeysDetails = document.getElementById("hotkeys-details");
  const resetHotkeysBtn = document.getElementById("reset-hotkeys-btn");
  const hotkeysGrid = document.getElementById("hotkeys-grid");
  const settingsStatus = document.getElementById("settings-status");
  const cancelSettingsBtn = document.getElementById("cancel-settings");
  const saveSettingsBtn = document.getElementById("save-settings");

  function announce(msg, delayMs = 0) {
    if (!announcer || !msg) return;
    window.clearTimeout(announceTimer);
    let text = msg;
    if (text === lastAnnounce) {
      text += "\u00A0";
    }
    lastAnnounce = text;
    announcer.textContent = "";
    announceTimer = window.setTimeout(() => {
      announcer.textContent = text;
    }, delayMs);
  }

  function linkError(el, shown) {
    const errorId = el.dataset.error;
    if (!errorId) return;
    const ids = (el.getAttribute("aria-describedby") || "")
      .split(/\s+/)
      .filter((id) => id && id !== errorId);
    if (shown) ids.push(errorId);
    if (ids.length) el.setAttribute("aria-describedby", ids.join(" "));
    else el.removeAttribute("aria-describedby");
  }

  function syncAria(el, shouldAnnounce = false) {
    if (!el.matches?.("input, select, textarea")) return;
    if (el.type === "range") return;
    const invalid = el.matches(":user-invalid");
    if (invalid) {
      el.setAttribute("aria-invalid", "true");
      linkError(el, true);
      flaggedFields.add(el);
      if (shouldAnnounce && !announcedFields.has(el)) {
        const errEl = el.dataset.error ? document.getElementById(el.dataset.error) : null;
        if (errEl) {
          const label = el.labels?.[0]?.textContent?.replace(/\*/g, "").trim();
          announce(label ? `${label}: ${errEl.textContent.trim()}` : errEl.textContent.trim(), 250);
          announcedFields.add(el);
        }
      }
    } else if (flaggedFields.has(el) || el.getAttribute("aria-invalid") !== "true") {
      el.setAttribute("aria-invalid", "false");
      linkError(el, false);
      flaggedFields.delete(el);
      announcedFields.delete(el);
    }
  }

  function resetFormAria() {
    for (const el of settingsPanel.querySelectorAll("input, select, textarea")) {
      if (el.type === "range") continue;
      el.setAttribute("aria-invalid", "false");
      linkError(el, false);
      flaggedFields.delete(el);
      announcedFields.delete(el);
    }
  }

  function setShellOpacity(val) {
    shell.style.setProperty("--shell-opacity", String(val));
  }

  function syncOpacitySlider(val) {
    const num = Number(val);
    const pct = `${Math.round(num * 100)}%`;
    opacitySlider.value = String(num);
    opacitySlider.style.setProperty("--attr-min", opacitySlider.min || "0.40");
    opacitySlider.style.setProperty("--attr-max", opacitySlider.max || "0.95");
    opacitySlider.style.setProperty("--control-value", String(num));
    opacitySlider.setAttribute("aria-valuetext", pct);
    opacityValue.textContent = pct;
    setShellOpacity(num);
  }

  function setSvgHidden(el, hidden) {
    el.toggleAttribute("hidden", Boolean(hidden));
  }

  function safeSetHtml(el, html) {
    if ("setHTML" in Element.prototype) {
      el.setHTML(html, { sanitizer: MARKDOWN_SANITIZER });
    } else {
      el.innerHTML = html;
    }
  }

  function updateModelChip() {
    if (!settings || !settings.model) {
      modelChip.hidden = true;
      loadingModel.hidden = true;
      return;
    }
    const effort = settings.reasoningEffort && settings.reasoningEffort !== "default"
      ? ` · ${settings.reasoningEffort}`
      : "";
    const label = `${settings.model}${effort}`;
    modelChip.textContent = label;
    modelChip.title = label;
    modelChip.hidden = false;
    loadingModel.textContent = label;
    loadingModel.hidden = false;
  }

  function updateKeyWarning() {
    if (!settings || hasApiKey) {
      keyWarning.hidden = true;
      return;
    }
    const info = providerById[settings.provider];
    const name = info ? info.label : "provider";
    keyWarningText.textContent = `No API key saved for ${name}`;
    keyWarning.hidden = false;
  }

  function updateModeHint() {
    const modeKey = settings?.hotkeys?.toggleMode || "Ctrl+Alt+I";
    emptyModeHint.replaceChildren();
    if (currentMode === "interactive") {
      emptyModeHint.append("Interactive mode active · Drag header or click an action above.");
    } else {
      emptyModeHint.append("Press ");
      const kbd = document.createElement("kbd");
      kbd.textContent = modeKey;
      emptyModeHint.append(kbd, " for Interactive mode to drag, copy, or open Settings.");
    }
  }

  function applyHotkeyLabels() {
    if (!settings) return;
    const hk = settings.hotkeys;
    document.getElementById("hint-full").textContent = hk.captureFull;
    document.getElementById("hint-snip").textContent = hk.captureSnip;
    document.getElementById("foot-full-key").textContent = hk.captureFull;
    document.getElementById("foot-snip-key").textContent = hk.captureSnip;
    document.getElementById("foot-mode-key").textContent = hk.toggleMode;
    document.getElementById("foot-hide-key").textContent = hk.toggleVisibility;
    document.getElementById("foot-tray-key").textContent = hk.toggleTray;
    document.getElementById("foot-clear-key").textContent = hk.cancelClear;
    updateModeHint();
  }

  function setMode(mode) {
    currentMode = mode === "interactive" ? "interactive" : "stealth";
    const interactive = currentMode === "interactive";
    shell.dataset.mode = currentMode;
    modeLabel.textContent = interactive ? "Interactive" : "Stealth";
    modeBtn.className = `mode-pill ${interactive ? "mode-interactive" : "mode-stealth"}`;
    modeBtn.setAttribute("aria-pressed", String(interactive));
    updateModeHint();
  }

  function setStreaming(active) {
    streaming = active;
    shell.dataset.streaming = String(active);
    streamingBadge.hidden = !active;
    stopBtn.hidden = !active;
  }

  function syncJumpButton() {
    jumpBottomBtn.hidden = showSettings || !hasOutput || pinned;
  }

  function syncView() {
    settingsPanel.hidden = !showSettings;
    setSvgHidden(iconGear, showSettings);
    setSvgHidden(iconClose, !showSettings);
    settingsBtn.setAttribute("aria-expanded", String(showSettings));
    settingsBtn.setAttribute("aria-label", showSettings ? "Close settings" : "Open settings");

    copyAllBtn.hidden = showSettings || !hasOutput;
    clearBtn.hidden = showSettings || streaming || (!hasOutput && !hasError);

    if (showSettings) {
      errorBox.hidden = true;
      loadingState.hidden = true;
      outputEl.hidden = true;
      emptyState.hidden = true;
      syncJumpButton();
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
    syncJumpButton();
  }

  function resetApiKeyMask() {
    apiKeyInput.type = "password";
    setSvgHidden(iconEye, false);
    setSvgHidden(iconEyeOff, true);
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
    syncEffortsBtn.textContent = "Syncing…";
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
        syncEffortsBtn.textContent = "Sync models";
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
    syncOpacitySlider(settings.opacity);
    for (const spec of hotkeySpecs) {
      const input = document.getElementById(`hk-${spec.key}`);
      if (input) input.value = settings.hotkeys[spec.key] || "";
    }
    effortHint.textContent = "";
    effortHint.hidden = true;
    settingsStatus.hidden = true;
    resetFormAria();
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
      scrollArea.scrollTop = 0;
      providerSelect.focus();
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

  function resetUiOutput() {
    clearPendingHtml();
    setStreaming(false);
    hasOutput = false;
    hasError = false;
    pinned = true;
    errorText.textContent = "";
    outputEl.replaceChildren();
    scrollArea.scrollTop = 0;
    syncView();
  }

  function reportCopy(button, ok) {
    window.clearTimeout(copyTimers.get(button));
    button.removeAttribute("data-copied");
    button.removeAttribute("data-failed");
    void button.offsetWidth;
    button.setAttribute(ok ? "data-copied" : "data-failed", "");
    button.textContent = ok ? "Copied" : "Failed";
    announce(ok ? "Code copied" : "Copy failed");

    copyTimers.set(
      button,
      window.setTimeout(() => {
        button.removeAttribute("data-copied");
        button.removeAttribute("data-failed");
        button.textContent = "Copy";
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

  if ("commandForElement" in HTMLButtonElement.prototype) {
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
    const nextPinned = dist <= 40;
    if (nextPinned !== pinned) {
      pinned = nextPinned;
      syncJumpButton();
    }
  }, { passive: true });

  jumpBottomBtn.addEventListener("click", () => {
    pinned = true;
    scrollArea.scrollTo({
      top: scrollArea.scrollHeight,
      behavior: reducedMotionQuery.matches ? "auto" : "smooth",
    });
    syncJumpButton();
  });

  modeBtn.addEventListener("click", () => {
    void invoke("toggle_interactive_mode").catch(() => {});
  });

  stopBtn.addEventListener("click", () => {
    void invoke("cancel_stream", { clear: false }).catch(() => {});
  });

  clearBtn.addEventListener("click", () => {
    void invoke("cancel_stream", { clear: true }).catch(() => {});
    resetUiOutput();
    announce("Output cleared");
  });

  copyAllBtn.addEventListener("click", async () => {
    window.clearTimeout(copyAllTimer);
    copyAllBtn.removeAttribute("data-copied");
    copyAllBtn.removeAttribute("data-failed");
    let ok = false;
    try {
      await invoke("copy_last_response");
      ok = true;
    } catch {
      ok = false;
    }
    copyAllBtn.setAttribute(ok ? "data-copied" : "data-failed", "");
    setSvgHidden(iconCopy, ok);
    setSvgHidden(iconCheck, !ok);
    copyAllBtn.setAttribute("aria-label", ok ? "Copied answer" : "Copy failed");
    announce(ok ? "Answer copied as Markdown" : "Copy failed");

    copyAllTimer = window.setTimeout(() => {
      copyAllBtn.removeAttribute("data-copied");
      copyAllBtn.removeAttribute("data-failed");
      setSvgHidden(iconCopy, false);
      setSvgHidden(iconCheck, true);
      copyAllBtn.setAttribute("aria-label", "Copy answer as Markdown");
    }, 2000);
  });

  errorSettingsBtn.addEventListener("click", () => {
    void openSettingsPanel(true);
  });

  errorDismissBtn.addEventListener("click", () => {
    hasError = false;
    errorText.textContent = "";
    syncView();
  });

  setupKeyBtn.addEventListener("click", () => {
    void openSettingsPanel(true);
  });

  actionFullBtn.addEventListener("click", () => {
    void invoke("trigger_capture_full").catch(() => {});
  });

  actionSnipBtn.addEventListener("click", () => {
    void invoke("trigger_capture_snip").catch(() => {});
  });

  settingsBtn.addEventListener("click", () => {
    void openSettingsPanel(!showSettings, showSettings);
  });

  cancelSettingsBtn.addEventListener("click", () => {
    void openSettingsPanel(false, true);
  });

  document.addEventListener("keydown", (e) => {
    if (e.defaultPrevented || !showSettings || e.key !== "Escape") return;
    try {
      if (settingsPanel.querySelector("select:open")) return;
    } catch {
      // :open unsupported on older engines
    }
    e.preventDefault();
    void openSettingsPanel(false, true);
  });

  toggleKeyBtn.addEventListener("click", () => {
    const reveal = apiKeyInput.type === "password";
    apiKeyInput.type = reveal ? "text" : "password";
    setSvgHidden(iconEye, reveal);
    setSvgHidden(iconEyeOff, !reveal);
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
      syncAria(baseUrlInput);
      syncAria(modelInput);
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

  resetHotkeysBtn.addEventListener("click", async () => {
    try {
      const defaults = await invoke("default_hotkeys");
      for (const spec of hotkeySpecs) {
        const input = document.getElementById(`hk-${spec.key}`);
        if (input && defaults[spec.key]) {
          input.value = defaults[spec.key];
        }
      }
      announce("Hotkeys reset to defaults");
    } catch {
      // ignore
    }
  });

  opacitySlider.addEventListener("input", () => {
    syncOpacitySlider(opacitySlider.value);
  });

  // Sync ARIA validation state with :user-invalid
  settingsPanel.addEventListener("blur", (e) => syncAria(e.target, true), true);
  settingsPanel.addEventListener("input", (e) => {
    if (e.target.hasAttribute?.("aria-invalid")) syncAria(e.target, false);
  });
  settingsPanel.addEventListener("change", (e) => syncAria(e.target, true), true);
  settingsPanel.addEventListener("invalid", (e) => {
    announcedFields.add(e.target);
    syncAria(e.target, false);
  }, true);

  settingsPanel.addEventListener("submit", async (e) => {
    e.preventDefault();
    saveSettingsBtn.disabled = true;
    saveSettingsBtn.textContent = "Saving…";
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
      hasApiKey = apiKeyInput.value.trim().length > 0;
      applyHotkeyLabels();
      updateModelChip();
      updateKeyWarning();
      syncOpacitySlider(settings.opacity);
      await openSettingsPanel(false, true);
      announce("Settings saved");
    } catch (err) {
      const msg = String(err);
      settingsStatus.textContent = msg;
      settingsStatus.className = "status-msg status-err";
      settingsStatus.hidden = false;
      if (/shortcut|register/i.test(msg)) {
        hotkeysDetails.open = true;
      }
      settingsStatus.scrollIntoView({ block: "nearest" });
    } finally {
      saveSettingsBtn.disabled = false;
      saveSettingsBtn.textContent = "Save changes";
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
      hasApiKey = Boolean(boot.hasApiKey);
      buildCatalogControls();
      setMode(boot.mode);
      applyHotkeyLabels();
      updateModelChip();
      updateKeyWarning();
      syncOpacitySlider(settings.opacity);
      if (boot.startupError) {
        hasError = true;
        errorText.textContent = boot.startupError;
      }
      syncView();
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
      scrollArea.scrollTop = 0;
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
    listen("ai-clear", () => {
      resetUiOutput();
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
        behavior: reducedMotionQuery.matches ? "auto" : "smooth",
      });
    }),
  ]);
})();
