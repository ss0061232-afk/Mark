use crate::settings::{get_api_key_for_provider, provider_display_name, Settings};
use crate::{stealth, AppState};
use futures_util::StreamExt;
use serde_json::{json, Value};
use std::sync::atomic::Ordering;
use std::sync::OnceLock;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};

static MODELS_CLIENT: OnceLock<Result<reqwest::Client, String>> = OnceLock::new();
static STREAM_CLIENT: OnceLock<Result<reqwest::Client, String>> = OnceLock::new();

fn build_pooled_client(connect_secs: u64, read_secs: u64) -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(connect_secs))
        .read_timeout(Duration::from_secs(read_secs))
        .pool_idle_timeout(Duration::from_secs(90))
        .tcp_nodelay(true)
        .build()
        .map_err(|e| format!("HTTP client init failed: {e}"))
}

fn models_http_client() -> Result<&'static reqwest::Client, String> {
    MODELS_CLIENT
        .get_or_init(|| build_pooled_client(8, 12))
        .as_ref()
        .map_err(Clone::clone)
}

fn stream_http_client() -> Result<&'static reqwest::Client, String> {
    STREAM_CLIENT
        .get_or_init(|| build_pooled_client(15, 60))
        .as_ref()
        .map_err(Clone::clone)
}

#[derive(Debug, PartialEq, Eq)]
pub enum SseEvent {
    Chunk(String),
    Done,
    Error(String),
}

#[derive(Default)]
pub struct SseByteParser {
    buf: Vec<u8>,
}

impl SseByteParser {
    pub fn push(&mut self, bytes: &[u8]) -> Vec<SseEvent> {
        self.buf.extend_from_slice(bytes);
        let mut events = Vec::new();
        let mut start = 0;
        while let Some(rel) = self.buf[start..].iter().position(|&b| b == b'\n') {
            let mut end = start + rel;
            if end > start && self.buf[end - 1] == b'\r' {
                end -= 1;
            }
            if let Some(ev) = parse_sse_line(&self.buf[start..end]) {
                events.push(ev);
            }
            start = start + rel + 1;
        }
        if start > 0 {
            self.buf.drain(..start);
        }
        events
    }

    pub fn finish(&mut self) -> Vec<SseEvent> {
        if self.buf.is_empty() {
            return Vec::new();
        }
        let mut line = std::mem::take(&mut self.buf);
        if line.last() == Some(&b'\r') {
            line.pop();
        }
        parse_sse_line(&line).into_iter().collect()
    }
}

fn parse_sse_line(raw: &[u8]) -> Option<SseEvent> {
    if raw.is_empty() || raw.starts_with(b":") {
        return None;
    }
    let line = String::from_utf8_lossy(raw);
    let data = line.strip_prefix("data:")?.trim();
    if data.is_empty() {
        return None;
    }
    if data == "[DONE]" {
        return Some(SseEvent::Done);
    }
    let val: Value = serde_json::from_str(data).ok()?;
    if let Some(err) = val.get("error").filter(|e| !e.is_null()) {
        let err_msg = err
            .get("message")
            .and_then(|m| m.as_str())
            .or_else(|| err.as_str())
            .map(str::to_string)
            .unwrap_or_else(|| err.to_string());
        return Some(SseEvent::Error(err_msg));
    }
    let delta = val
        .get("choices")
        .and_then(|c| c.get(0))
        .and_then(|c0| c0.get("delta"))
        .and_then(|d| d.get("content"))
        .and_then(|t| t.as_str())?;
    if delta.is_empty() {
        None
    } else {
        Some(SseEvent::Chunk(delta.to_string()))
    }
}

pub fn cancel_active_stream(app: &AppHandle, clear_ui: bool) {
    let state = app.state::<AppState>();
    state.stream_gen.fetch_add(1, Ordering::SeqCst);
    if let Ok(mut guard) = state.active_stream.lock() {
        if let Some(handle) = guard.take() {
            handle.abort();
        }
    }
    if clear_ui {
        if let Ok(mut md_guard) = state.last_markdown.lock() {
            md_guard.clear();
        }
        let _ = app.emit("ai-clear", ());
    }
}

pub fn start_stateless_stream(app: AppHandle, base64_jpeg: String) {
    let state = app.state::<AppState>();
    let my_gen = state.stream_gen.fetch_add(1, Ordering::SeqCst) + 1;
    if let Ok(mut guard) = state.active_stream.lock() {
        if let Some(prev) = guard.take() {
            prev.abort();
        }
    }

    let app_show = app.clone();
    let _ = app.run_on_main_thread(move || {
        if let Some(main_win) = app_show.get_webview_window("main") {
            if !main_win.is_visible().unwrap_or(true) {
                let interactive = app_show
                    .state::<AppState>()
                    .interactive
                    .load(Ordering::SeqCst);
                let _ = stealth::show_window_no_activate(&main_win, interactive);
            }
        }
    });

    if let Ok(mut md_guard) = state.last_markdown.lock() {
        md_guard.clear();
    }
    let _ = app.emit("ai-start", ());

    let settings: Settings = state
        .settings
        .lock()
        .map(|s| s.clone())
        .unwrap_or_default();

    let api_key = match get_api_key_for_provider(&settings.provider) {
        Ok(k) if !k.trim().is_empty() => k,
        Ok(_) => {
            let _ = app.emit(
                "ai-error",
                format!(
                    "API key missing for {}. Press {} and open Settings to save your API key.",
                    provider_display_name(&settings.provider),
                    settings.hotkeys.toggle_mode
                ),
            );
            return;
        }
        Err(err) => {
            let _ = app.emit("ai-error", err);
            return;
        }
    };

    let app_handle = app.clone();
    let handle = tauri::async_runtime::spawn(async move {
        let res = stream_request(&app_handle, my_gen, &settings, &api_key, base64_jpeg).await;
        let state = app_handle.state::<AppState>();
        let is_current = state.stream_gen.load(Ordering::SeqCst) == my_gen;
        if is_current {
            if let Ok(mut guard) = state.active_stream.lock() {
                *guard = None;
            }
            if let Err(err) = res {
                let _ = app_handle.emit("ai-error", err);
            } else {
                let _ = app_handle.emit("ai-done", ());
            }
        }
    })
    .inner()
    .abort_handle();

    if let Ok(mut guard) = state.active_stream.lock() {
        if state.stream_gen.load(Ordering::SeqCst) == my_gen {
            *guard = Some(handle);
        } else {
            handle.abort();
        }
    };
}

pub fn build_chat_payload(settings: &Settings, base64_jpeg: &str) -> Value {
    let mut payload = json!({
        "model": settings.model,
        "stream": true,
        "messages": [
            {
                "role": "system",
                "content": settings.system_prompt
            },
            {
                "role": "user",
                "content": [
                    {
                        "type": "text",
                        "text": "Analyze this screenshot."
                    },
                    {
                        "type": "image_url",
                        "image_url": {
                            "url": format!("data:image/jpeg;base64,{base64_jpeg}")
                        }
                    }
                ]
            }
        ]
    });

    let effort = crate::settings::normalize_reasoning_effort(&settings.reasoning_effort);
    if effort != crate::settings::DEFAULT_REASONING_EFFORT {
        if let Some(obj) = payload.as_object_mut() {
            obj.insert("reasoning_effort".into(), json!(effort));
        }
    }
    payload
}

pub fn format_http_error(
    status: u16,
    retry_after: Option<&str>,
    maintenance_header: Option<&str>,
    body: &str,
) -> String {
    let trimmed = body.trim();
    let parsed: Option<Value> = serde_json::from_str(trimmed).ok();
    let is_maintenance = maintenance_header
        .map(|v| !v.trim().is_empty())
        .unwrap_or(false)
        || parsed
            .as_ref()
            .and_then(|v| v.get("error"))
            .and_then(|e| e.as_str())
            == Some("maintenance_mode");

    let msg = parsed
        .as_ref()
        .and_then(|v| {
            v.get("error")
                .and_then(|e| e.get("message"))
                .and_then(|m| m.as_str())
                .or_else(|| v.get("message").and_then(|m| m.as_str()))
                .or_else(|| v.get("error").and_then(|e| e.as_str()))
        })
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| trimmed.chars().take(600).collect());

    let retry = retry_after
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|r| format!(" (Retry-After: {r}s)"))
        .unwrap_or_default();

    if is_maintenance {
        format!(
            "HTTP {status} (CoArena API maintenance): {msg}. CoArena's /api/v1 gateway is still gated at CloudFront even if the website loads{retry}. Try again later or switch Base URL/provider in Settings."
        )
    } else {
        format!("HTTP {status}: {msg}{retry}")
    }
}

#[derive(Debug, Clone, serde::Serialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub struct ProviderModelsInfo {
    pub models: Vec<String>,
    pub model_efforts: std::collections::HashMap<String, Vec<String>>,
}

pub fn format_reqwest_error(err: &reqwest::Error) -> String {
    use std::error::Error as _;
    let mut msg = format!("request failed: {err}");
    let mut cur = err.source();
    while let Some(src) = cur {
        msg.push_str(&format!(" — {src}"));
        cur = src.source();
    }
    msg
}

fn push_unique_str(out: &mut Vec<String>, val: String) {
    if !out.contains(&val) {
        out.push(val);
    }
}

fn collect_efforts_from_value(v: &Value, out: &mut Vec<String>) {
    let arr = v.as_array().or_else(|| {
        ["enum", "values", "options"]
            .iter()
            .find_map(|k| v.get(*k).and_then(|sub| sub.as_array()))
    });
    let Some(items) = arr else {
        return;
    };
    for item in items {
        if let Some(raw) = item.as_str() {
            let norm = crate::settings::normalize_reasoning_effort(raw);
            if norm != crate::settings::DEFAULT_REASONING_EFFORT {
                push_unique_str(out, norm);
            }
        }
    }
}

pub fn parse_models_response(val: &Value) -> ProviderModelsInfo {
    let mut info = ProviderModelsInfo::default();
    let Some(items) = val
        .get("data")
        .and_then(|d| d.as_array())
        .or_else(|| val.as_array())
    else {
        return info;
    };

    const EFFORT_KEYS: &[&str] = &[
        "supported_reasoning_efforts",
        "reasoning_efforts",
        "reasoning_effort_levels",
        "supported_efforts",
        "efforts",
        "thinking_efforts",
        "effort_levels",
        "reasoning_effort",
    ];

    for item in items {
        let Some(id) = item
            .get("id")
            .and_then(|v| v.as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
        else {
            continue;
        };
        let id_str = id.to_string();
        push_unique_str(&mut info.models, id_str.clone());

        let mut efforts = Vec::new();
        let containers = [
            Some(item),
            item.get("capabilities"),
            item.get("reasoning"),
            item.get("parameters"),
            item.get("metadata"),
        ];
        for container in containers.into_iter().flatten() {
            for key in EFFORT_KEYS {
                if let Some(field) = container.get(*key) {
                    collect_efforts_from_value(field, &mut efforts);
                }
            }
        }

        if !efforts.is_empty() {
            info.model_efforts.insert(id_str, efforts);
        }
    }

    info
}

pub async fn fetch_provider_models(
    base_url: &str,
    api_key: &str,
) -> Result<ProviderModelsInfo, String> {
    let client = models_http_client()?;

    let url = format!("{}/models", base_url.trim_end_matches('/'));
    let mut req = client.get(&url);
    if !api_key.trim().is_empty() {
        req = req.bearer_auth(api_key.trim());
    }

    let resp = req
        .send()
        .await
        .map_err(|e| format_reqwest_error(&e))?;

    let status = resp.status();
    if !status.is_success() {
        let retry_after = resp
            .headers()
            .get("retry-after")
            .and_then(|v| v.to_str().ok())
            .map(str::to_string);
        let maintenance_header = resp
            .headers()
            .get("x-coarena-maintenance")
            .and_then(|v| v.to_str().ok())
            .map(str::to_string);
        let body = resp.text().await.unwrap_or_default();
        return Err(format_http_error(
            status.as_u16(),
            retry_after.as_deref(),
            maintenance_header.as_deref(),
            &body,
        ));
    }

    let val: Value = resp
        .json()
        .await
        .map_err(|e| format!("invalid JSON from /models: {e}"))?;
    Ok(parse_models_response(&val))
}

pub fn format_models_sync_hint(
    model_count: usize,
    model: &str,
    from_api: bool,
    quiet: bool,
    failed: bool,
) -> String {
    if failed {
        if quiet {
            String::new()
        } else {
            "Could not reach /models — using built-in effort options".into()
        }
    } else if from_api {
        format!(
            "Synced {model_count} models · API efforts loaded for {}",
            model.trim()
        )
    } else if !quiet {
        format!("Synced {model_count} models · Using built-in effort options")
    } else {
        String::new()
    }
}

async fn stream_request(
    app: &AppHandle,
    my_gen: u64,
    settings: &Settings,
    api_key: &str,
    base64_jpeg: String,
) -> Result<(), String> {
    let client = stream_http_client()?;

    let url = format!("{}/chat/completions", settings.base_url.trim_end_matches('/'));
    let payload = build_chat_payload(settings, &base64_jpeg);

    let resp = client
        .post(&url)
        .bearer_auth(api_key)
        .json(&payload)
        .send()
        .await
        .map_err(|e| format_reqwest_error(&e))?;

    let status = resp.status();
    if !status.is_success() {
        let retry_after = resp
            .headers()
            .get("retry-after")
            .and_then(|v| v.to_str().ok())
            .map(str::to_string);
        let maintenance_header = resp
            .headers()
            .get("x-coarena-maintenance")
            .and_then(|v| v.to_str().ok())
            .map(str::to_string);
        let body = resp.text().await.unwrap_or_default();
        return Err(format_http_error(
            status.as_u16(),
            retry_after.as_deref(),
            maintenance_header.as_deref(),
            &body,
        ));
    }

    let mut parser = SseByteParser::default();
    let mut stream = resp.bytes_stream();
    let state = app.state::<AppState>();
    let mut full_md = String::new();
    let mut last_render: Option<Instant> = None;
    let mut last_rendered_len: usize = 0;

    while let Some(chunk_res) = stream.next().await {
        if state.stream_gen.load(Ordering::SeqCst) != my_gen {
            return Ok(());
        }
        let bytes = chunk_res.map_err(|e| format!("stream read failed: {e}"))?;
        let mut got_chunk = false;
        for ev in parser.push(&bytes) {
            if state.stream_gen.load(Ordering::SeqCst) != my_gen {
                return Ok(());
            }
            match ev {
                SseEvent::Chunk(text) => {
                    full_md.push_str(&text);
                    got_chunk = true;
                }
                SseEvent::Done => {
                    if !full_md.is_empty()
                        && full_md.len() != last_rendered_len
                        && state.stream_gen.load(Ordering::SeqCst) == my_gen
                    {
                        if let Ok(mut md_guard) = state.last_markdown.lock() {
                            *md_guard = full_md.clone();
                        }
                        let _ = app.emit("ai-html", crate::markdown::render_markdown_to_html(&full_md));
                    }
                    return Ok(());
                }
                SseEvent::Error(msg) => return Err(msg),
            }
        }
        if got_chunk
            && last_render.map_or(true, |t| t.elapsed() >= Duration::from_millis(40))
            && state.stream_gen.load(Ordering::SeqCst) == my_gen
        {
            if let Ok(mut md_guard) = state.last_markdown.lock() {
                *md_guard = full_md.clone();
            }
            let _ = app.emit("ai-html", crate::markdown::render_markdown_to_html(&full_md));
            last_rendered_len = full_md.len();
            last_render = Some(Instant::now());
        }
    }

    for ev in parser.finish() {
        if state.stream_gen.load(Ordering::SeqCst) != my_gen {
            return Ok(());
        }
        match ev {
            SseEvent::Chunk(text) => {
                full_md.push_str(&text);
            }
            SseEvent::Done => break,
            SseEvent::Error(msg) => return Err(msg),
        }
    }

    if !full_md.is_empty()
        && full_md.len() != last_rendered_len
        && state.stream_gen.load(Ordering::SeqCst) == my_gen
    {
        if let Ok(mut md_guard) = state.last_markdown.lock() {
            *md_guard = full_md.clone();
        }
        let _ = app.emit("ai-html", crate::markdown::render_markdown_to_html(&full_md));
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sse_parser_handles_split_utf8_and_partial_lines() {
        let mut parser = SseByteParser::default();
        let line1 = b": keep-alive\r\ndata: {\"choices\":[{\"delta\":{\"content\":\"\xF0\x9F\x9A\x80\xD0\x9F\xD1\x80\xD0\xB8\xE4\xBD\xA0\"}}]}\r\n";
        let line2 = b"data: [DONE]\n";

        // Split directly inside the 4-byte emoji and 3-byte CJK character.
        let mut events = Vec::new();
        events.extend(parser.push(&line1[..48]));
        events.extend(parser.push(&line1[48..60]));
        events.extend(parser.push(&line1[60..]));
        events.extend(parser.push(&line2[..6]));
        events.extend(parser.push(&line2[6..]));
        events.extend(parser.finish());

        assert_eq!(
            events,
            vec![SseEvent::Chunk("🚀При你".into()), SseEvent::Done]
        );
    }

    #[test]
    fn sse_parser_surfaces_inline_error() {
        let mut parser = SseByteParser::default();
        let events = parser.push(b"data: {\"error\":{\"message\":\"quota exceeded\"}}\n");
        assert_eq!(events, vec![SseEvent::Error("quota exceeded".into())]);
    }

    #[test]
    fn payload_includes_reasoning_effort_only_when_explicit() {
        let def = Settings::default();
        let p_def = build_chat_payload(&def, "abc");
        assert_eq!(p_def["model"], "deepseek-v4.1-flash-1214");
        assert!(p_def.get("reasoning_effort").is_none());

        for effort in ["none", "minimal", "low", "medium", "high", "xhigh", "max"] {
            let s = Settings {
                reasoning_effort: effort.into(),
                ..Settings::default()
            };
            let p = build_chat_payload(&s, "abc");
            assert_eq!(p["reasoning_effort"], effort);
        }

        let invalid = Settings {
            reasoning_effort: "invalid".into(),
            ..Settings::default()
        };
        let p_inv = build_chat_payload(&invalid, "abc");
        assert!(p_inv.get("reasoning_effort").is_none());
    }

    #[test]
    fn parses_models_and_efforts_from_gateway_payload() {
        let sample = json!({
            "data": [
                {
                    "id": "deepseek-v4.1-flash-1214-uncensored",
                    "capabilities": {
                        "reasoning_efforts": ["none", "low", "medium", "high", "xhigh", "unknown"]
                    }
                },
                {
                    "id": "model-top",
                    "supported_efforts": ["low", "high", "max"]
                },
                {
                    "id": "model-enum",
                    "parameters": {
                        "reasoning_effort": { "enum": ["minimal", "high"] }
                    }
                }
            ]
        });

        let parsed = parse_models_response(&sample);
        assert_eq!(
            parsed.models,
            vec![
                "deepseek-v4.1-flash-1214-uncensored",
                "model-top",
                "model-enum"
            ]
        );
        assert_eq!(
            parsed.model_efforts.get("deepseek-v4.1-flash-1214-uncensored"),
            Some(&vec![
                "none".to_string(),
                "low".to_string(),
                "medium".to_string(),
                "high".to_string(),
                "xhigh".to_string()
            ])
        );
        assert_eq!(
            parsed.model_efforts.get("model-top"),
            Some(&vec!["low".into(), "high".into(), "max".into()])
        );
        assert_eq!(
            parsed.model_efforts.get("model-enum"),
            Some(&vec!["minimal".into(), "high".into()])
        );
    }

    #[test]
    fn formats_maintenance_and_openai_http_errors() {
        let maint = format_http_error(
            503,
            Some("300"),
            Some("active"),
            r#"{"error":"maintenance_mode","message":"CoArena is in maintenance mode. Please try again later."}"#,
        );
        assert!(maint.contains("HTTP 503 (CoArena API maintenance)"));
        assert!(maint.contains("Retry-After: 300s"));

        let openai = format_http_error(
            429,
            None,
            None,
            r#"{"error":{"message":"rate limit"}}"#,
        );
        assert_eq!(openai, "HTTP 429: rate limit");

        let plain = format_http_error(502, None, None, "  bad gateway  ");
        assert_eq!(plain, "HTTP 502: bad gateway");
    }

    #[test]
    fn formats_models_sync_hints_for_all_states() {
        assert_eq!(format_models_sync_hint(3, "m", false, true, true), "");
        assert_eq!(
            format_models_sync_hint(0, "m", false, false, true),
            "Could not reach /models — using built-in effort options"
        );
        assert_eq!(
            format_models_sync_hint(5, " deepseek-v4.1 ", true, true, false),
            "Synced 5 models · API efforts loaded for deepseek-v4.1"
        );
        assert_eq!(
            format_models_sync_hint(5, "m", false, false, false),
            "Synced 5 models · Using built-in effort options"
        );
        assert_eq!(format_models_sync_hint(5, "m", false, true, false), "");
    }

    #[test]
    fn sse_parser_handles_multi_line_packet_and_residual_flush() {
        let mut parser = SseByteParser::default();
        let packet = concat!(
            "data: {\"choices\":[{\"delta\":{\"content\":\"A\"}}]}\r\n",
            "data: {\"choices\":[{\"delta\":{\"content\":\"B\"}}]}\n",
            "data: {\"choices\":[{\"delta\":{\"content\":\"C\"}}]}"
        );
        let first = parser.push(packet.as_bytes());
        assert_eq!(
            first,
            vec![SseEvent::Chunk("A".into()), SseEvent::Chunk("B".into())]
        );
        let tail = parser.finish();
        assert_eq!(tail, vec![SseEvent::Chunk("C".into())]);
    }
}
