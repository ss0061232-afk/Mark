use tauri::WebviewWindow;

#[cfg(target_os = "windows")]
mod win {
    use super::WebviewWindow;
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{
        GetWindowLongPtrW, IsWindowVisible, SetForegroundWindow, SetWindowDisplayAffinity,
        SetWindowLongPtrW, SetWindowPos, ShowWindow, GWL_EXSTYLE, HWND_TOPMOST, SWP_FRAMECHANGED,
        SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SW_HIDE, SW_SHOWNOACTIVATE,
        WINDOW_DISPLAY_AFFINITY, WS_EX_APPWINDOW, WS_EX_LAYERED, WS_EX_NOACTIVATE,
        WS_EX_TOOLWINDOW, WS_EX_TRANSPARENT,
    };

    const WDA_EXCLUDEFROMCAPTURE: WINDOW_DISPLAY_AFFINITY = WINDOW_DISPLAY_AFFINITY(0x0000_0011);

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

    pub fn apply_snip_stealth(window: &WebviewWindow) -> Result<(), String> {
        let _ = window.set_skip_taskbar(true);
        let hwnd = extract_hwnd(window)?;
        unsafe {
            let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
            let cleared = (WS_EX_APPWINDOW.0 | WS_EX_LAYERED.0 | WS_EX_TRANSPARENT.0) as isize;
            let enforced = (WS_EX_TOOLWINDOW.0 | WS_EX_NOACTIVATE.0) as isize;
            let next = (ex | enforced) & !cleared;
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

    pub fn position_snip_window_physical(
        window: &WebviewWindow,
        x: i32,
        y: i32,
        width: u32,
        height: u32,
    ) -> Result<(), String> {
        let hwnd = extract_hwnd(window)?;
        apply_snip_stealth(window)?;
        unsafe {
            let flags = SWP_FRAMECHANGED | SWP_NOACTIVATE;
            let _ = SetWindowPos(
                hwnd,
                HWND_TOPMOST,
                x,
                y,
                width as i32,
                height as i32,
                flags,
            );
            // Second pass overrides tao's WM_DPICHANGED suggested_rect resize across mixed-DPI monitors.
            let _ = SetWindowPos(
                hwnd,
                HWND_TOPMOST,
                x,
                y,
                width as i32,
                height as i32,
                flags,
            );
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        }
        // Re-apply immediately after show so DWM never exposes the snip overlay to capture.
        apply_snip_stealth(window)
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

    pub fn apply_snip_stealth(window: &WebviewWindow) -> Result<(), String> {
        let _ = window.set_skip_taskbar(true);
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

    pub fn position_snip_window_physical(
        window: &WebviewWindow,
        _x: i32,
        _y: i32,
        _width: u32,
        _height: u32,
    ) -> Result<(), String> {
        let _ = window.show();
        Ok(())
    }
}

pub use win::{
    apply_mode, apply_snip_stealth, focus_window, hide_window, position_snip_window_physical,
    show_window_no_activate,
};
