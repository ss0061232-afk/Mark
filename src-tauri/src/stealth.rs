use tauri::WebviewWindow;

pub fn encode_utf16_nul(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

#[cfg(target_os = "windows")]
mod win {
    use super::WebviewWindow;
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows::Win32::Foundation::{GlobalFree, HANDLE, HWND};
    use windows::Win32::System::DataExchange::{
        CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData,
    };
    use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
    use windows::Win32::UI::WindowsAndMessaging::{
        GetWindowLongPtrW, IsWindowVisible, SetForegroundWindow, SetWindowDisplayAffinity,
        SetWindowLongPtrW, SetWindowPos, ShowWindow, GWL_EXSTYLE, HWND_TOPMOST, SWP_FRAMECHANGED,
        SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SW_HIDE, SW_SHOWNOACTIVATE,
        WINDOW_DISPLAY_AFFINITY, WS_EX_APPWINDOW, WS_EX_LAYERED, WS_EX_NOACTIVATE,
        WS_EX_TOOLWINDOW, WS_EX_TRANSPARENT,
    };

    const WDA_EXCLUDEFROMCAPTURE: WINDOW_DISPLAY_AFFINITY = WINDOW_DISPLAY_AFFINITY(0x0000_0011);
    const CF_UNICODETEXT: u32 = 13;

    pub fn extract_hwnd(window: &WebviewWindow) -> Result<HWND, String> {
        let handle = window
            .window_handle()
            .map_err(|e| format!("window_handle failed: {e}"))?;
        match handle.as_raw() {
            RawWindowHandle::Win32(h) => Ok(HWND(h.hwnd.get() as *mut core::ffi::c_void)),
            _ => Err("not a Win32 window handle".into()),
        }
    }

    pub fn apply_capture_exclusion(window: &WebviewWindow) -> Result<(), String> {
        let hwnd = extract_hwnd(window)?;
        unsafe { SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE) }
            .map_err(|e| format!("SetWindowDisplayAffinity failed: {e}"))
    }

    pub fn apply_mode(window: &WebviewWindow, interactive: bool) -> Result<(), String> {
        let _ = window.set_skip_taskbar(true);
        let hwnd = extract_hwnd(window)?;
        unsafe {
            let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
            let base = (ex | WS_EX_TOOLWINDOW.0 as isize) & !(WS_EX_APPWINDOW.0 as isize);
            let stealth_bits =
                (WS_EX_LAYERED.0 | WS_EX_TRANSPARENT.0 | WS_EX_NOACTIVATE.0) as isize;
            let next = if interactive {
                base & !stealth_bits
            } else {
                base | stealth_bits
            };
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, next);
            let _ = SetWindowPos(
                hwnd,
                HWND_TOPMOST,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_FRAMECHANGED | SWP_NOACTIVATE,
            );
        }

        apply_capture_exclusion(window)
    }

    pub fn hide_window(window: &WebviewWindow) -> Result<(), String> {
        let hwnd = extract_hwnd(window)?;
        unsafe {
            let _ = ShowWindow(hwnd, SW_HIDE);
        }
        Ok(())
    }

    pub fn focus_window(window: &WebviewWindow) -> Result<(), String> {
        let hwnd = extract_hwnd(window)?;
        unsafe {
            if IsWindowVisible(hwnd).as_bool() {
                let _ = SetForegroundWindow(hwnd);
            }
        }
        Ok(())
    }

    pub fn show_window_no_activate(window: &WebviewWindow, interactive: bool) -> Result<(), String> {
        // Apply stealth bits and WDA_EXCLUDEFROMCAPTURE before showing so zero unmasked frames appear.
        apply_mode(window, interactive)?;
        let hwnd = extract_hwnd(window)?;
        unsafe {
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            let _ = SetWindowPos(
                hwnd,
                HWND_TOPMOST,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            );
        }
        // DWM can reset WDA_EXCLUDEFROMCAPTURE across hide/show transitions, so re-apply immediately.
        apply_mode(window, interactive)
    }

    pub fn copy_text_to_clipboard(text: &str) -> Result<(), String> {
        let utf16 = super::encode_utf16_nul(text);
        let byte_len = utf16
            .len()
            .checked_mul(std::mem::size_of::<u16>())
            .ok_or_else(|| "clipboard text too large".to_string())?;

        let mut last_err = String::new();
        let mut opened = false;
        for attempt in 0..5 {
            match unsafe { OpenClipboard(HWND(std::ptr::null_mut())) } {
                Ok(()) => {
                    opened = true;
                    break;
                }
                Err(e) => {
                    last_err = format!("OpenClipboard failed: {e}");
                    if attempt < 4 {
                        std::thread::sleep(std::time::Duration::from_millis(10));
                    }
                }
            }
        }
        if !opened {
            return Err(last_err);
        }

        struct ClipboardGuard;
        impl Drop for ClipboardGuard {
            fn drop(&mut self) {
                unsafe {
                    let _ = CloseClipboard();
                }
            }
        }
        let _guard = ClipboardGuard;

        unsafe { EmptyClipboard() }.map_err(|e| format!("EmptyClipboard failed: {e}"))?;
        let hglobal = unsafe { GlobalAlloc(GMEM_MOVEABLE, byte_len) }
            .map_err(|e| format!("GlobalAlloc failed: {e}"))?;

        let ptr = unsafe { GlobalLock(hglobal) };
        if ptr.is_null() {
            unsafe {
                let _ = GlobalFree(hglobal);
            }
            return Err("GlobalLock failed".into());
        }
        unsafe {
            std::ptr::copy_nonoverlapping(utf16.as_ptr(), ptr as *mut u16, utf16.len());
            // GlobalUnlock returns FALSE when lock count reaches 0, which windows-rs surfaces as Err.
            let _ = GlobalUnlock(hglobal);
        }

        if let Err(e) = unsafe { SetClipboardData(CF_UNICODETEXT, HANDLE(hglobal.0)) } {
            unsafe {
                let _ = GlobalFree(hglobal);
            }
            return Err(format!("SetClipboardData failed: {e}"));
        }

        Ok(())
    }
}

#[cfg(not(target_os = "windows"))]
mod win {
    use super::WebviewWindow;

    pub fn apply_mode(window: &WebviewWindow, interactive: bool) -> Result<(), String> {
        let _ = window.set_skip_taskbar(true);
        let _ = window.set_ignore_cursor_events(!interactive);
        Ok(())
    }

    pub fn hide_window(window: &WebviewWindow) -> Result<(), String> {
        window.hide().map_err(|e| format!("hide failed: {e}"))
    }

    pub fn focus_window(window: &WebviewWindow) -> Result<(), String> {
        let _ = window.set_focus();
        Ok(())
    }

    pub fn show_window_no_activate(window: &WebviewWindow, interactive: bool) -> Result<(), String> {
        let _ = window.show();
        apply_mode(window, interactive)
    }

    pub fn copy_text_to_clipboard(_text: &str) -> Result<(), String> {
        Err("clipboard copy is only supported on Windows".into())
    }
}

pub use win::{
    apply_mode, copy_text_to_clipboard, focus_window, hide_window, show_window_no_activate,
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encode_utf16_nul_handles_ascii_cyrillic_emoji_and_empty() {
        assert_eq!(encode_utf16_nul(""), vec![0]);
        assert_eq!(encode_utf16_nul("abc"), vec![b'a' as u16, b'b' as u16, b'c' as u16, 0]);
        assert_eq!(encode_utf16_nul("Пр"), vec![0x041F, 0x0440, 0]);
        assert_eq!(encode_utf16_nul("🚀"), vec![0xD83D, 0xDE80, 0]);
    }
}
