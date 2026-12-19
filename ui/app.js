(() => {
  const { invoke } = window.__TAURI__.core;
  const { listen } = window.__TAURI__.event;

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
  const reducedMotionQuery = window.matchMedia("(prefers-reduced-motion: reduce)");

  let currentView = "empty";
  let pinned = true;
  let hasOutput = false;
  let lastAnnounce = "";
  let effortGen = 0;
  let activeSyncs = 0;
  let pendingHtml = null;
  let htmlRafId = 0;
  let copyAllTimer = 0;
  let announceTimer = 0;
  let hotkeyKeys = [];
  let refs = null;
  const copyTimers = new WeakMap();
  const flaggedFields = new WeakSet();
  const announcedFields = new WeakSet();

  const setSvgHidden = (el, hidden) => el.toggleAttribute("hidden", Boolean(hidden));

  function safeSetHtml(el, html) {
    if ("setHTML" in Element.prototype) {
      el.setHTML(html, { sanitizer: MARKDOWN_SANITIZER });
    } else {
      el.innerHTML = html;
    }
  }

  function announce(msg, delayMs = 0) {
    if (!refs?.announcer || !msg) return;
    window.clearTimeout(announceTimer);
    const text = msg === lastAnnounce ? `${msg}\u00A0` : msg;
    lastAnnounce = text;
    refs.announcer.textContent = "";
    announceTimer = window.setTimeout(() => {
      refs.announcer.textContent = text;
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
    if (!el.matches?.("input, select, textarea") || el.type === "range") return;
    if (el.matches(":user-invalid")) {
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
    for (const el of refs.settingsPanel.querySelectorAll("input, select, textarea")) {
      if (el.type === "range") continue;
      el.setAttribute("aria-invalid", "false");
      linkError(el, false);
      flaggedFields.delete(el);
      announcedFields.delete(el);
    }
  }

  function syncOpacitySlider(val) {
    const num = Number(val);
    const pct = `${Math.round(num * 100)}%`;
    refs.opacitySlider.value = String(num);
    refs.opacitySlider.style.setProperty("--attr-min", refs.opacitySlider.min || "0.40");
    refs.opacitySlider.style.setProperty("--attr-max", refs.opacitySlider.max || "0.95");
    refs.opacitySlider.style.setProperty("--control-value", String(num));
    refs.opacitySlider.setAttribute("aria-valuetext", pct);
    refs.opacityValue.textContent = pct;
    shell.style.setProperty("--shell-opacity", String(num));
  }

  function resetApiKeyMask() {
    refs.apiKeyInput.type = "password";
    setSvgHidden(refs.iconEye, false);
    setSvgHidden(refs.iconEyeOff, true);
    refs.toggleKeyBtn.setAttribute("aria-pressed", "false");
    refs.toggleKeyBtn.setAttribute("aria-label", "Show API key");
  }

  function syncJumpButton() {
    refs.jumpBottomBtn.hidden = currentView !== "output" || pinned;
  }

  function setActiveView(view) {
    currentView = view;
    const inSettings = view === "settings";
    refs.settingsPanel.hidden = !inSettings;
    refs.errorBox.hidden = view !== "error";
    refs.loadingState.hidden = view !== "loading";
    refs.outputEl.hidden = view !== "output";
    refs.emptyState.hidden = view !== "empty";
    setSvgHidden(refs.iconGear, inSettings);
    setSvgHidden(refs.iconClose, !inSettings);
    refs.settingsBtn.setAttribute("aria-expanded", String(inSettings));
    refs.settingsBtn.setAttribute("aria-label", inSettings ? "Close settings" : "Open settings");
    syncJumpButton();
  }

  function applyState(s) {
    if (!refs || !s) return;
    shell.dataset.mode = s.mode;
    shell.dataset.streaming = String(s.streaming);
    refs.modeLabel.textContent = s.modeLabel;
    refs.modeBtn.className = `mode-pill ${s.interactive ? "mode-interactive" : "mode-stealth"}`;
    refs.modeBtn.setAttribute("aria-pressed", String(s.interactive));

    const hasChip = Boolean(s.modelChip);
    refs.modelChip.textContent = s.modelChip || "";
    refs.modelChip.title = s.modelChip || "";
    refs.modelChip.hidden = !hasChip;
    refs.loadingModel.textContent = s.modelChip || "";
    refs.loadingModel.hidden = !hasChip;

    refs.streamingBadge.hidden = !s.streaming;
    refs.stopBtn.hidden = !s.showStop;
    refs.copyAllBtn.hidden = !s.showCopyAll;
    refs.clearBtn.hidden = !s.showClear;

    if (s.keyWarning) {
      refs.keyWarningText.textContent = s.keyWarning;
      refs.keyWarning.hidden = false;
    } else {
      refs.keyWarning.hidden = true;
    }

    refs.emptyModeHint.innerHTML = s.modeHintHtml || "";
    refs.errorText.textContent = s.error || "";

    const hk = s.hotkeys;
    if (hk) {
      document.getElementById("hint-full").textContent = hk.captureFull;
      document.getElementById("hint-snip").textContent = hk.captureSnip;
      document.getElementById("foot-full-key").textContent = hk.captureFull;
      document.getElementById("foot-snip-key").textContent = hk.captureSnip;
      document.getElementById("foot-mode-key").textContent = hk.toggleMode;
      document.getElementById("foot-hide-key").textContent = hk.toggleVisibility;
      document.getElementById("foot-tray-key").textContent = hk.toggleTray;
      document.getElementById("foot-clear-key").textContent = hk.cancelClear;
    }

    if (s.view !== "settings") {
      shell.style.setProperty("--shell-opacity", String(s.opacity));
    }

    setActiveView(s.view);
  }

  function applyModelsPayload(res) {
    if (!res || res.stale) return;
    refs.modelList.innerHTML = res.datalistHtml || "";
    refs.effortSelect.innerHTML = res.effortOptionsHtml || "";
    refs.effortSelect.value = res.selectedEffort || "default";
    refs.effortHint.textContent = res.hint || "";
    refs.effortHint.hidden = !res.hint;
  }

  function renderMath(root) {
    if (!window.katex || typeof window.katex.render !== "function") return;
    for (const el of root.querySelectorAll(".math-inline, .math-display")) {
      window.katex.render(el.getAttribute("data-tex") || "", el, {
        displayMode: el.classList.contains("math-display"),
        throwOnError: false,
      });
    }
  }

  function clearPendingHtml() {
    if (htmlRafId) {
      window.cancelAnimationFrame(htmlRafId);
      htmlRafId = 0;
    }
    pendingHtml = null;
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
    safeSetHtml(refs.outputEl, html);
    renderMath(refs.outputEl);
    if (hasOutput && currentView !== "settings") {
      setActiveView("output");
      refs.copyAllBtn.hidden = false;
    }
    if (pinned) {
      refs.scrollArea.scrollTop = refs.scrollArea.scrollHeight;
    }
  }

  function clearOutputDom() {
    clearPendingHtml();
    hasOutput = false;
    pinned = true;
    refs.outputEl.replaceChildren();
    refs.scrollArea.scrollTop = 0;
    syncJumpButton();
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
    try {
      await invoke("copy_text", { text: raw });
      reportCopy(button, true);
    } catch {
      reportCopy(button, false);
    }
  }

  async function openSettings() {
    resetApiKeyMask();
    const res = await invoke("ui_open_settings");
    hotkeyKeys = res.hotkeyKeys || [];
    refs.providerSelect.value = res.provider;
    refs.apiKeyLabel.textContent = res.keyLabel;
    refs.apiKeyInput.placeholder = res.keyPlaceholder;
    refs.apiKeyInput.value = res.apiKey || "";
    refs.baseUrlInput.value = res.baseUrl;
    refs.modelInput.value = res.model;
    refs.effortSelect.innerHTML = res.effortOptionsHtml;
    refs.effortSelect.value = res.selectedEffort;
    refs.promptInput.value = res.systemPrompt;
    refs.modelList.replaceChildren();
    refs.effortHint.textContent = "";
    refs.effortHint.hidden = true;
    refs.settingsStatus.hidden = true;
    syncOpacitySlider(res.opacity);
    for (const key of hotkeyKeys) {
      const input = document.getElementById(`hk-${key}`);
      if (input) input.value = res.hotkeys[key] || "";
    }
    resetFormAria();
    applyState(res.state);
    refs.scrollArea.scrollTop = 0;
    refs.providerSelect.focus();
  }

  async function closeSettings(returnFocus = true) {
    resetApiKeyMask();
    const state = await invoke("ui_close_settings");
    applyState(state);
    if (returnFocus) refs.settingsBtn.focus();
  }

  function wireDomEvents() {
    if ("commandForElement" in HTMLButtonElement.prototype) {
      document.addEventListener("command", (e) => {
        if (e.command === "--copy" && e.source && e.target) void copyCode(e.source, e.target);
      }, true);
    } else {
      document.addEventListener("click", (e) => {
        if (e.defaultPrevented) return;
        const btn = e.target.closest('button[command="--copy"]');
        const target = btn ? document.getElementById(btn.getAttribute("commandfor") || "") : null;
        if (target) void copyCode(btn, target);
      });
    }

    refs.outputEl.addEventListener("click", (e) => {
      const link = e.target.closest("a[href]");
      if (!link) return;
      e.preventDefault();
      const href = link.getAttribute("href") || "";
      if (href && href !== "#") void invoke("open_external_url", { url: href }).catch(() => {});
    });

    refs.scrollArea.addEventListener("scroll", () => {
      const dist = refs.scrollArea.scrollHeight - refs.scrollArea.scrollTop - refs.scrollArea.clientHeight;
      const nextPinned = dist <= 40;
      if (nextPinned !== pinned) {
        pinned = nextPinned;
        syncJumpButton();
      }
    }, { passive: true });

    refs.jumpBottomBtn.addEventListener("click", () => {
      pinned = true;
      refs.scrollArea.scrollTo({
        top: refs.scrollArea.scrollHeight,
        behavior: reducedMotionQuery.matches ? "auto" : "smooth",
      });
      syncJumpButton();
    });

    refs.modeBtn.addEventListener("click", () => void invoke("toggle_interactive_mode").catch(() => {}));
    refs.stopBtn.addEventListener("click", () => void invoke("cancel_stream", { clear: false }).catch(() => {}));
    refs.clearBtn.addEventListener("click", () => {
      void invoke("cancel_stream", { clear: true }).catch(() => {});
      clearOutputDom();
      announce("Output cleared");
    });

    refs.copyAllBtn.addEventListener("click", async () => {
      window.clearTimeout(copyAllTimer);
      refs.copyAllBtn.removeAttribute("data-copied");
      refs.copyAllBtn.removeAttribute("data-failed");
      let ok = false;
      try {
        await invoke("copy_last_response");
        ok = true;
      } catch {
        ok = false;
      }
      refs.copyAllBtn.setAttribute(ok ? "data-copied" : "data-failed", "");
      setSvgHidden(refs.iconCopy, ok);
      setSvgHidden(refs.iconCheck, !ok);
      refs.copyAllBtn.setAttribute("aria-label", ok ? "Copied answer" : "Copy failed");
      announce(ok ? "Answer copied as Markdown" : "Copy failed");
      copyAllTimer = window.setTimeout(() => {
        refs.copyAllBtn.removeAttribute("data-copied");
        refs.copyAllBtn.removeAttribute("data-failed");
        setSvgHidden(refs.iconCopy, false);
        setSvgHidden(refs.iconCheck, true);
        refs.copyAllBtn.setAttribute("aria-label", "Copy answer as Markdown");
      }, 2000);
    });

    refs.errorSettingsBtn.addEventListener("click", () => void openSettings());
    refs.errorDismissBtn.addEventListener("click", async () => applyState(await invoke("ui_dismiss_error")));
    refs.setupKeyBtn.addEventListener("click", () => void openSettings());
    refs.actionFullBtn.addEventListener("click", () => void invoke("trigger_capture_full").catch(() => {}));
    refs.actionSnipBtn.addEventListener("click", () => void invoke("trigger_capture_snip").catch(() => {}));
    refs.settingsBtn.addEventListener("click", () => (currentView === "settings" ? void closeSettings(true) : void openSettings()));
    refs.cancelSettingsBtn.addEventListener("click", () => void closeSettings(true));

    document.addEventListener("keydown", (e) => {
      if (e.defaultPrevented || currentView !== "settings" || e.key !== "Escape") return;
      try {
        if (refs.settingsPanel.querySelector("select:open")) return;
      } catch {
        // :open unsupported on older engines
      }
      e.preventDefault();
      void closeSettings(true);
    });

    refs.toggleKeyBtn.addEventListener("click", () => {
      const reveal = refs.apiKeyInput.type === "password";
      refs.apiKeyInput.type = reveal ? "text" : "password";
      setSvgHidden(refs.iconEye, reveal);
      setSvgHidden(refs.iconEyeOff, !reveal);
      refs.toggleKeyBtn.setAttribute("aria-pressed", String(reveal));
      refs.toggleKeyBtn.setAttribute("aria-label", reveal ? "Hide API key" : "Show API key");
    });

    refs.providerSelect.addEventListener("change", async () => {
      const res = await invoke("ui_select_provider", {
        provider: refs.providerSelect.value,
        currentModel: refs.modelInput.value.trim(),
        currentBaseUrl: refs.baseUrlInput.value,
      });
      refs.apiKeyLabel.textContent = res.keyLabel;
      refs.apiKeyInput.placeholder = res.keyPlaceholder;
      refs.apiKeyInput.value = res.apiKey || "";
      if (res.baseUrl !== null) {
        refs.baseUrlInput.value = res.baseUrl;
        syncAria(refs.baseUrlInput);
      }
      if (res.model !== null) {
        refs.modelInput.value = res.model;
        syncAria(refs.modelInput);
      }
      refs.modelList.replaceChildren();
      refs.effortHint.textContent = "";
      refs.effortHint.hidden = true;
      refs.effortSelect.innerHTML = res.effortOptionsHtml;
      refs.effortSelect.value = res.selectedEffort;
    });

    refs.modelInput.addEventListener("input", () => {
      const reqId = ++effortGen;
      void invoke("ui_resolve_efforts", {
        provider: refs.providerSelect.value,
        model: refs.modelInput.value.trim(),
        preferred: refs.effortSelect.value,
      }).then((res) => {
        if (reqId !== effortGen) return;
        refs.effortSelect.innerHTML = res.optionsHtml;
        refs.effortSelect.value = res.selected;
      }).catch(() => {});
    });

    refs.syncEffortsBtn.addEventListener("click", async () => {
      activeSyncs += 1;
      refs.syncEffortsBtn.disabled = true;
      refs.syncEffortsBtn.textContent = "Syncing…";
      try {
        applyModelsPayload(await invoke("ui_sync_models", {
          baseUrl: refs.baseUrlInput.value,
          provider: refs.providerSelect.value,
          model: refs.modelInput.value.trim(),
          preferredEffort: refs.effortSelect.value,
          apiKey: refs.apiKeyInput.value.trim() || null,
        }));
      } catch (err) {
        refs.effortHint.textContent = String(err);
        refs.effortHint.hidden = false;
      } finally {
        activeSyncs -= 1;
        if (activeSyncs === 0) {
          refs.syncEffortsBtn.disabled = false;
          refs.syncEffortsBtn.textContent = "Sync models";
        }
      }
    });

    refs.resetHotkeysBtn.addEventListener("click", async () => {
      try {
        const defaults = await invoke("default_hotkeys");
        for (const key of hotkeyKeys) {
          const input = document.getElementById(`hk-${key}`);
          if (input && defaults[key]) input.value = defaults[key];
        }
        announce("Hotkeys reset to defaults");
      } catch {
        // ignore
      }
    });

    refs.opacitySlider.addEventListener("input", () => syncOpacitySlider(refs.opacitySlider.value));

    refs.settingsPanel.addEventListener("blur", (e) => syncAria(e.target, true), true);
    refs.settingsPanel.addEventListener("input", (e) => {
      if (e.target.hasAttribute?.("aria-invalid")) syncAria(e.target, false);
    });
    refs.settingsPanel.addEventListener("change", (e) => syncAria(e.target, true), true);
    refs.settingsPanel.addEventListener("invalid", (e) => {
      announcedFields.add(e.target);
      syncAria(e.target, false);
    }, true);

    refs.settingsPanel.addEventListener("submit", async (e) => {
      e.preventDefault();
      refs.saveSettingsBtn.disabled = true;
      refs.saveSettingsBtn.textContent = "Saving…";
      refs.settingsStatus.hidden = true;
      const hotkeys = {};
      for (const key of hotkeyKeys) {
        const input = document.getElementById(`hk-${key}`);
        hotkeys[key] = input ? input.value : "";
      }
      try {
        const res = await invoke("ui_save_settings", {
          settings: {
            provider: refs.providerSelect.value,
            baseUrl: refs.baseUrlInput.value,
            model: refs.modelInput.value,
            reasoningEffort: refs.effortSelect.value,
            systemPrompt: refs.promptInput.value,
            opacity: Number(refs.opacitySlider.value),
            hotkeys,
          },
          apiKey: refs.apiKeyInput.value,
        });
        if (res.ok && res.state) {
          resetApiKeyMask();
          applyState(res.state);
          refs.settingsBtn.focus();
          announce("Settings saved");
        } else {
          refs.settingsStatus.textContent = res.error || "Save failed";
          refs.settingsStatus.className = "status-msg status-err";
          refs.settingsStatus.hidden = false;
          if (res.openHotkeys) refs.hotkeysDetails.open = true;
          refs.settingsStatus.scrollIntoView({ block: "nearest" });
        }
      } finally {
        refs.saveSettingsBtn.disabled = false;
        refs.saveSettingsBtn.textContent = "Save changes";
      }
    });
  }

  function cacheRefs() {
    const id = (x) => document.getElementById(x);
    refs = {
      announcer: id("sr-announcer"),
      modeBtn: id("mode-btn"),
      modeLabel: id("mode-label"),
      modelChip: id("model-chip"),
      streamingBadge: id("streaming-badge"),
      stopBtn: id("stop-btn"),
      copyAllBtn: id("copy-all-btn"),
      iconCopy: id("icon-copy"),
      iconCheck: id("icon-check"),
      clearBtn: id("clear-btn"),
      settingsBtn: id("settings-btn"),
      iconGear: id("icon-gear"),
      iconClose: id("icon-close"),
      scrollArea: id("scroll-area"),
      jumpBottomBtn: id("jump-bottom-btn"),
      settingsPanel: id("settings-panel"),
      errorBox: id("error-box"),
      errorText: id("error-text"),
      errorSettingsBtn: id("error-settings-btn"),
      errorDismissBtn: id("error-dismiss-btn"),
      loadingState: id("loading-state"),
      loadingModel: id("loading-model"),
      outputEl: id("output"),
      emptyState: id("empty-state"),
      keyWarning: id("key-warning"),
      keyWarningText: id("key-warning-text"),
      setupKeyBtn: id("setup-key-btn"),
      actionFullBtn: id("action-full"),
      actionSnipBtn: id("action-snip"),
      emptyModeHint: id("empty-mode-hint"),
      providerSelect: id("provider"),
      apiKeyLabel: id("api-key-label"),
      apiKeyInput: id("api-key"),
      toggleKeyBtn: id("toggle-key"),
      iconEye: id("icon-eye"),
      iconEyeOff: id("icon-eye-off"),
      baseUrlInput: id("base-url"),
      modelInput: id("model"),
      modelList: id("model-list"),
      effortSelect: id("reasoning-effort"),
      syncEffortsBtn: id("sync-efforts-btn"),
      effortHint: id("effort-hint"),
      promptInput: id("system-prompt"),
      opacitySlider: id("opacity-slider"),
      opacityValue: id("opacity-value"),
      hotkeysDetails: id("hotkeys-details"),
      resetHotkeysBtn: id("reset-hotkeys-btn"),
      settingsStatus: id("settings-status"),
      cancelSettingsBtn: id("cancel-settings"),
      saveSettingsBtn: id("save-settings"),
    };
  }

  invoke("ui_bootstrap").then((boot) => {
    // Constructable stylesheets bypass CSP style-src nonces that disable 'unsafe-inline'.
    let applied = false;
    if ("adoptedStyleSheets" in document && typeof CSSStyleSheet === "function") {
      try {
        const sheet = new CSSStyleSheet();
        sheet.replaceSync(boot.css);
        document.adoptedStyleSheets = [...document.adoptedStyleSheets, sheet];
        applied = true;
      } catch {
        applied = false;
      }
    }
    if (!applied) {
      const style = document.createElement("style");
      style.id = "mark-style";
      style.textContent = boot.css;
      document.head.append(style);
    }
    shell.innerHTML = boot.shellHtml;
    cacheRefs();
    wireDomEvents();
    applyState(boot.state);

    return Promise.all([
      listen("ui-state", (e) => applyState(e.payload)),
      listen("models-synced", (e) => applyModelsPayload(e.payload)),
      listen("ai-start", () => {
        clearOutputDom();
        refs.copyAllBtn.hidden = true;
        refs.clearBtn.hidden = true;
        refs.streamingBadge.hidden = false;
        refs.stopBtn.hidden = false;
        shell.dataset.streaming = "true";
        setActiveView("loading");
      }),
      listen("ai-html", (e) => {
        pendingHtml = e.payload || "";
        if (!htmlRafId) htmlRafId = window.requestAnimationFrame(flushPendingHtml);
      }),
      listen("ai-done", () => {
        flushPendingHtml();
        refs.streamingBadge.hidden = true;
        refs.stopBtn.hidden = true;
        refs.copyAllBtn.hidden = !hasOutput;
        refs.clearBtn.hidden = !hasOutput;
        shell.dataset.streaming = "false";
        if (hasOutput) setActiveView("output");
      }),
      listen("ai-clear", () => {
        clearOutputDom();
        refs.streamingBadge.hidden = true;
        refs.stopBtn.hidden = true;
        refs.copyAllBtn.hidden = true;
        refs.clearBtn.hidden = true;
        shell.dataset.streaming = "false";
        setActiveView("empty");
      }),
      listen("ai-error", (e) => {
        clearPendingHtml();
        refs.errorText.textContent = e.payload || "Unknown error";
        refs.streamingBadge.hidden = true;
        refs.stopBtn.hidden = true;
        refs.copyAllBtn.hidden = true;
        refs.clearBtn.hidden = false;
        shell.dataset.streaming = "false";
        setActiveView("error");
      }),
      listen("scroll-overlay", (e) => {
        refs.scrollArea.scrollBy({
          top: e.payload === "up" ? -160 : 160,
          behavior: reducedMotionQuery.matches ? "auto" : "smooth",
        });
      }),
    ]);
  }).catch((err) => {
    console.error("Mark bootstrap failed:", err);
  });
})();
