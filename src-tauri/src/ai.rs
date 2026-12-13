use crate::settings::{get_api_key_keyring, Settings};
use crate::{stealth, AppState};
use futures_util::StreamExt;
use serde_json::{json, Value};
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};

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
        while let Some(pos) = self.buf.iter().position(|&b| b == b'\n') {
            let mut line: Vec<u8> = self.buf.drain(..=pos).collect();
            if line.last() == Some(&b'\n') {
                line.pop();
            }
            if line.last() == Some(&b'\r') {
                line.pop();
            }
            if let Some(ev) = parse_sse_line(&line) {
                events.push(ev);
            }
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
        let _ = app.emit("ai-start", ());
        let _ = app.emit("ai-done", ());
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

    let _ = app.emit("ai-start", ());

    let settings: Settings = state
        .settings
        .lock()
        .map(|s| s.clone())
        .unwrap_or_default();

    let api_key = match get_api_key_keyring() {
        Ok(k) if !k.trim().is_empty() => k,
        Ok(_) => {
            let _ = app.emit(
                "ai-error",
                "API key missing. Press Ctrl+Alt+I and open Settings to save your Coarena API key.",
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

async fn stream_request(
    app: &AppHandle,
    my_gen: u64,
    settings: &Settings,
    api_key: &str,
    base64_jpeg: String,
) -> Result<(), String> {
    let client = reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(15))
        .read_timeout(Duration::from_secs(60))
        .build()
        .map_err(|e| format!("HTTP client init failed: {e}"))?;

    let url = format!("{}/chat/completions", settings.base_url.trim_end_matches('/'));
    let payload = build_chat_payload(settings, &base64_jpeg);

    let resp = client
        .post(&url)
        .bearer_auth(api_key)
        .json(&payload)
        .send()
        .await
        .map_err(|e| format!("request failed: {e}"))?;

    let status = resp.status();
    if !status.is_success() {
        let body = resp.text().await.unwrap_or_default();
        let snippet: String = body.chars().take(600).collect();
        return Err(format!("HTTP {}: {}", status.as_u16(), snippet.trim()));
    }

    let mut parser = SseByteParser::default();
    let mut stream = resp.bytes_stream();
    let state = app.state::<AppState>();
    let mut full_md = String::new();
    let mut last_render = Instant::now() - Duration::from_millis(100);

    while let Some(chunk_res) = stream.next().await {
        if state.stream_gen.load(Ordering::SeqCst) != my_gen {
            return Ok(());
        }
        let bytes = chunk_res.map_err(|e| format!("stream read failed: {e}"))?;
        for ev in parser.push(&bytes) {
            if state.stream_gen.load(Ordering::SeqCst) != my_gen {
                return Ok(());
            }
            match ev {
                SseEvent::Chunk(text) => {
                    full_md.push_str(&text);
                    if last_render.elapsed() >= Duration::from_millis(40) {
                        let _ = app.emit("ai-html", crate::markdown::render_markdown_to_html(&full_md));
                        last_render = Instant::now();
                    }
                }
                SseEvent::Done => {
                    if !full_md.is_empty() && state.stream_gen.load(Ordering::SeqCst) == my_gen {
                        let _ = app.emit("ai-html", crate::markdown::render_markdown_to_html(&full_md));
                    }
                    return Ok(());
                }
                SseEvent::Error(msg) => return Err(msg),
            }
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

    if !full_md.is_empty() && state.stream_gen.load(Ordering::SeqCst) == my_gen {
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
        assert_eq!(p_def["model"], "deepseek-v4-1-flash-1017");
        assert!(p_def.get("reasoning_effort").is_none());

        for effort in ["low", "medium", "high"] {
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
}
