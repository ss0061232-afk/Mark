use crate::capture::{self, PendingSnip};
use crate::{ai, register_snip_escape, unregister_snip_escape};
use tauri::AppHandle;

pub fn clamp_drag_point(x: i32, y: i32, w: i32, h: i32) -> (i32, i32) {
    (x.clamp(0, w.max(0)), y.clamp(0, h.max(0)))
}

pub fn normalized_rect(ax: i32, ay: i32, bx: i32, by: i32) -> (i32, i32, i32, i32) {
    (ax.min(bx), ay.min(by), ax.max(bx), ay.max(by))
}

#[allow(clippy::too_many_arguments)]
pub fn place_badge_origin(
    rx0: i32,
    ry0: i32,
    ry1: i32,
    pill_w: i32,
    pill_h: i32,
    img_w: i32,
    img_h: i32,
    gap: i32,
) -> (i32, i32) {
    let max_x = (img_w - pill_w - gap).max(gap);
    let max_y = (img_h - pill_h - gap).max(gap);
    let x = rx0.clamp(gap, max_x);
    let y = if ry0 - pill_h - gap >= gap {
        ry0 - pill_h - gap
    } else if ry1 + gap + pill_h <= img_h - gap {
        ry1 + gap
    } else {
        (ry0 + gap).clamp(gap, max_y)
    };
    (x, y)
}

pub fn write_bgra_pair_into(rgba: &[u8], bright: &mut [u8], dim: &mut [u8]) {
    for ((src, b_dst), d_dst) in rgba
        .as_chunks::<4>()
        .0
        .iter()
        .zip(bright.as_chunks_mut::<4>().0.iter_mut())
        .zip(dim.as_chunks_mut::<4>().0.iter_mut())
    {
        let (r, g, b) = (src[0], src[1], src[2]);
        b_dst[0] = b;
        b_dst[1] = g;
        b_dst[2] = r;
        b_dst[3] = 255;
        d_dst[0] = ((b as u16 * 135) >> 8) as u8;
        d_dst[1] = ((g as u16 * 135) >> 8) as u8;
        d_dst[2] = ((r as u16 * 135) >> 8) as u8;
        d_dst[3] = 255;
    }
}

#[cfg(test)]
pub fn rgba_to_bgra_pair(rgba: &[u8]) -> (Vec<u8>, Vec<u8>) {
    let mut bright = vec![0u8; rgba.len()];
    let mut dim = vec![0u8; rgba.len()];
    write_bgra_pair_into(rgba, &mut bright, &mut dim);
    (bright, dim)
}

#[cfg(target_os = "windows")]
mod win {
    use super::*;
    use core::ffi::c_void;
    use std::mem;
    use std::ptr;
    use std::sync::atomic::{AtomicIsize, Ordering};
    use std::sync::Once;
    use std::time::Duration;
    use windows::core::{w, PCWSTR};
    use windows::Win32::Foundation::{COLORREF, HANDLE, HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM};
    use windows::Win32::Graphics::Gdi::{
        BeginPaint, BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, CreateDIBSection,
        CreateFontW, CreatePen, CreateSolidBrush, DeleteDC, DeleteObject, DrawTextW, EndPaint,
        FillRect, FrameRect, GetDC, InvalidateRect, ReleaseDC, RoundRect, SelectObject, SetBkMode,
        SetTextColor, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, DT_CALCRECT,
        DT_CENTER, DT_NOPREFIX, DT_SINGLELINE, DT_VCENTER, HBITMAP, HBRUSH, HDC, HFONT, HGDIOBJ,
        HPEN, PAINTSTRUCT, PS_SOLID, SRCCOPY, TRANSPARENT,
    };
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture};
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW,
        GetWindowLongPtrW, LoadCursorW, PostMessageW, PostQuitMessage, RegisterClassExW, SetCursor,
        SetWindowDisplayAffinity, SetWindowLongPtrW, SetWindowPos, ShowWindow, TranslateMessage,
        CS_HREDRAW, CS_VREDRAW, GWLP_USERDATA, HCURSOR, HMENU, HWND_TOPMOST, IDC_ARROW,
        MA_NOACTIVATE, MSG, SWP_FRAMECHANGED, SWP_NOACTIVATE, SW_SHOWNOACTIVATE,
        WINDOW_DISPLAY_AFFINITY, WM_CAPTURECHANGED, WM_CLOSE, WM_DESTROY, WM_DPICHANGED,
        WM_ERASEBKGND, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEACTIVATE, WM_MOUSEMOVE, WM_PAINT,
        WM_RBUTTONDOWN, WM_RBUTTONUP, WM_SETCURSOR, WNDCLASSEXW, WS_EX_NOACTIVATE,
        WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
    };

    const WDA_EXCLUDEFROMCAPTURE: WINDOW_DISPLAY_AFFINITY = WINDOW_DISPLAY_AFFINITY(0x0000_0011);
    const CLASS_NAME: PCWSTR = w!("MarkNativeSnipOverlay");
    static REGISTER_CLASS: Once = Once::new();
    static SNIP_HWND: AtomicIsize = AtomicIsize::new(0);

    struct SnipState {
        img_w: i32,
        img_h: i32,
        scale: f64,
        dim_dc: HDC,
        dim_bmp: HBITMAP,
        dim_old: HGDIOBJ,
        bright_dc: HDC,
        bright_bmp: HBITMAP,
        bright_old: HGDIOBJ,
        back_dc: HDC,
        back_bmp: HBITMAP,
        back_old: HGDIOBJ,
        font: HFONT,
        cursor: HCURSOR,
        border_brush: HBRUSH,
        corner_brush: HBRUSH,
        pill_bg_brush: HBRUSH,
        badge_pen: HPEN,
        hint_pen: HPEN,
        dragging: bool,
        start_x: i32,
        start_y: i32,
        curr_x: i32,
        curr_y: i32,
        selected: Option<(i32, i32, i32, i32)>,
    }

    impl Drop for SnipState {
        fn drop(&mut self) {
            unsafe {
                if !self.dim_dc.is_invalid() {
                    let _ = SelectObject(self.dim_dc, self.dim_old);
                    if !self.dim_bmp.is_invalid() {
                        let _ = DeleteObject(self.dim_bmp);
                    }
                    let _ = DeleteDC(self.dim_dc);
                }
                if !self.bright_dc.is_invalid() {
                    let _ = SelectObject(self.bright_dc, self.bright_old);
                    if !self.bright_bmp.is_invalid() {
                        let _ = DeleteObject(self.bright_bmp);
                    }
                    let _ = DeleteDC(self.bright_dc);
                }
                if !self.back_dc.is_invalid() {
                    let _ = SelectObject(self.back_dc, self.back_old);
                    if !self.back_bmp.is_invalid() {
                        let _ = DeleteObject(self.back_bmp);
                    }
                    let _ = DeleteDC(self.back_dc);
                }
                if !self.font.is_invalid() {
                    let _ = DeleteObject(self.font);
                }
                if !self.border_brush.is_invalid() {
                    let _ = DeleteObject(self.border_brush);
                }
                if !self.corner_brush.is_invalid() {
                    let _ = DeleteObject(self.corner_brush);
                }
                if !self.pill_bg_brush.is_invalid() {
                    let _ = DeleteObject(self.pill_bg_brush);
                }
                if !self.badge_pen.is_invalid() {
                    let _ = DeleteObject(self.badge_pen);
                }
                if !self.hint_pen.is_invalid() {
                    let _ = DeleteObject(self.hint_pen);
                }
            }
        }
    }

    unsafe fn release_dib(dc: HDC, bmp: HBITMAP, old: HGDIOBJ) {
        if !dc.is_invalid() {
            let _ = SelectObject(dc, old);
            if !bmp.is_invalid() {
                let _ = DeleteObject(bmp);
            }
            let _ = DeleteDC(dc);
        }
    }

    unsafe fn create_empty_bgra_dib(
        w: i32,
        h: i32,
    ) -> Result<(HDC, HBITMAP, HGDIOBJ, *mut u8), String> {
        let dc = CreateCompatibleDC(HDC::default());
        if dc.is_invalid() {
            return Err("CreateCompatibleDC failed".into());
        }
        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits_ptr: *mut c_void = ptr::null_mut();
        let bmp = CreateDIBSection(dc, &bmi, DIB_RGB_COLORS, &mut bits_ptr, HANDLE::default(), 0)
            .map_err(|e| {
                let _ = DeleteDC(dc);
                format!("CreateDIBSection failed: {e}")
            })?;
        if bits_ptr.is_null() {
            let _ = DeleteObject(bmp);
            let _ = DeleteDC(dc);
            return Err("CreateDIBSection returned null buffer".into());
        }
        let old = SelectObject(dc, bmp);
        Ok((dc, bmp, old, bits_ptr as *mut u8))
    }

    fn loword_i32(lp: LPARAM) -> i32 {
        ((lp.0 as usize) & 0xFFFF) as u16 as i16 as i32
    }

    fn hiword_i32(lp: LPARAM) -> i32 {
        (((lp.0 as usize) >> 16) & 0xFFFF) as u16 as i16 as i32
    }

    unsafe fn measure_pill(hdc: HDC, font: HFONT, text: &str, scale: f64) -> (i32, i32) {
        let old_font = SelectObject(hdc, font);
        let mut wide: Vec<u16> = text.encode_utf16().collect();
        let mut text_rc = RECT::default();
        let _ = DrawTextW(
            hdc,
            &mut wide,
            &mut text_rc,
            DT_CALCRECT | DT_SINGLELINE | DT_NOPREFIX,
        );
        let _ = SelectObject(hdc, old_font);
        let pad_x = (10.0 * scale).round() as i32;
        let pad_y = (4.0 * scale).round() as i32;
        (
            (text_rc.right - text_rc.left) + pad_x * 2,
            (text_rc.bottom - text_rc.top) + pad_y * 2,
        )
    }

    #[allow(clippy::too_many_arguments)]
    unsafe fn draw_pill(
        hdc: HDC,
        font: HFONT,
        text: &str,
        center_x: Option<i32>,
        left_x: Option<i32>,
        top_y: i32,
        max_w: i32,
        bg_brush: HBRUSH,
        border_pen: HPEN,
        fg: COLORREF,
        scale: f64,
    ) {
        let (pill_w, pill_h) = measure_pill(hdc, font, text, scale);
        let old_font = SelectObject(hdc, font);
        let _ = SetBkMode(hdc, TRANSPARENT);
        let _ = SetTextColor(hdc, fg);

        let mut wide: Vec<u16> = text.encode_utf16().collect();
        let raw_x = match (center_x, left_x) {
            (Some(cx), _) => cx - pill_w / 2,
            (None, Some(lx)) => lx,
            (None, None) => 0,
        };
        let x = raw_x.clamp(0, (max_w - pill_w).max(0));

        let old_brush = SelectObject(hdc, bg_brush);
        let old_pen = SelectObject(hdc, border_pen);
        let radius = (10.0 * scale).round() as i32;
        let _ = RoundRect(hdc, x, top_y, x + pill_w, top_y + pill_h, radius, radius);
        let _ = SelectObject(hdc, old_pen);
        let _ = SelectObject(hdc, old_brush);

        let mut draw_rc = RECT {
            left: x,
            top: top_y,
            right: x + pill_w,
            bottom: top_y + pill_h,
        };
        let _ = DrawTextW(
            hdc,
            &mut wide,
            &mut draw_rc,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
        );
        let _ = SelectObject(hdc, old_font);
    }

    unsafe fn paint_corner_brackets(
        hdc: HDC,
        rx0: i32,
        ry0: i32,
        rx1: i32,
        ry1: i32,
        scale: f64,
        brush: HBRUSH,
    ) {
        let rw = rx1 - rx0;
        let rh = ry1 - ry0;
        if rw < 16 || rh < 16 {
            return;
        }
        let arm = ((12.0 * scale).round() as i32).min(rw / 3).min(rh / 3).max(4);
        let t = ((2.0 * scale).round() as i32).clamp(2, 3);
        let rects = [
            // Top-left
            RECT { left: rx0, top: ry0, right: rx0 + arm, bottom: ry0 + t },
            RECT { left: rx0, top: ry0, right: rx0 + t, bottom: ry0 + arm },
            // Top-right
            RECT { left: rx1 - arm, top: ry0, right: rx1, bottom: ry0 + t },
            RECT { left: rx1 - t, top: ry0, right: rx1, bottom: ry0 + arm },
            // Bottom-left
            RECT { left: rx0, top: ry1 - t, right: rx0 + arm, bottom: ry1 },
            RECT { left: rx0, top: ry1 - arm, right: rx0 + t, bottom: ry1 },
            // Bottom-right
            RECT { left: rx1 - arm, top: ry1 - t, right: rx1, bottom: ry1 },
            RECT { left: rx1 - t, top: ry1 - arm, right: rx1, bottom: ry1 },
        ];
        for rc in rects {
            let _ = FillRect(hdc, &rc, brush);
        }
    }

    unsafe fn paint_snip(hwnd: HWND, st: &SnipState) {
        let mut ps = PAINTSTRUCT::default();
        let hdc = BeginPaint(hwnd, &mut ps);
        if !hdc.is_invalid() {
            let _ = BitBlt(
                st.back_dc,
                0,
                0,
                st.img_w,
                st.img_h,
                st.dim_dc,
                0,
                0,
                SRCCOPY,
            );

            if st.dragging {
                let (rx0, ry0, rx1, ry1) =
                    normalized_rect(st.start_x, st.start_y, st.curr_x, st.curr_y);
                let rw = rx1 - rx0;
                let rh = ry1 - ry0;
                if rw > 0 && rh > 0 {
                    let _ = BitBlt(
                        st.back_dc,
                        rx0,
                        ry0,
                        rw,
                        rh,
                        st.bright_dc,
                        rx0,
                        ry0,
                        SRCCOPY,
                    );

                    let outer = RECT {
                        left: rx0,
                        top: ry0,
                        right: rx1,
                        bottom: ry1,
                    };
                    let _ = FrameRect(st.back_dc, &outer, st.border_brush);
                    paint_corner_brackets(
                        st.back_dc,
                        rx0,
                        ry0,
                        rx1,
                        ry1,
                        st.scale,
                        st.corner_brush,
                    );

                    let label = format!("{rw} \u{00D7} {rh} px");
                    let (pill_w, pill_h) = measure_pill(st.back_dc, st.font, &label, st.scale);
                    let gap = (6.0 * st.scale).round() as i32;
                    let (badge_x, badge_y) = place_badge_origin(
                        rx0,
                        ry0,
                        ry1,
                        pill_w,
                        pill_h,
                        st.img_w,
                        st.img_h,
                        gap,
                    );
                    draw_pill(
                        st.back_dc,
                        st.font,
                        &label,
                        None,
                        Some(badge_x),
                        badge_y,
                        st.img_w,
                        st.pill_bg_brush,
                        st.badge_pen,
                        COLORREF(0x00FD_D27D),
                        st.scale,
                    );
                }
            }

            if !st.dragging {
                let hint_y = (16.0 * st.scale).round() as i32;
                draw_pill(
                    st.back_dc,
                    st.font,
                    "Drag to snip \u{00B7} Esc or Right-click to cancel",
                    Some(st.img_w / 2),
                    None,
                    hint_y,
                    st.img_w,
                    st.pill_bg_brush,
                    st.hint_pen,
                    COLORREF(0x00F0_E8E2),
                    st.scale,
                );
            }

            let _ = BitBlt(
                hdc,
                0,
                0,
                st.img_w,
                st.img_h,
                st.back_dc,
                0,
                0,
                SRCCOPY,
            );
        }
        let _ = EndPaint(hwnd, &ps);
    }

    unsafe extern "system" fn snip_wnd_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut SnipState;
        if ptr.is_null() {
            return match msg {
                WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
                WM_ERASEBKGND => LRESULT(1),
                WM_CLOSE => {
                    let _ = DestroyWindow(hwnd);
                    LRESULT(0)
                }
                WM_DESTROY => {
                    PostQuitMessage(0);
                    LRESULT(0)
                }
                _ => DefWindowProcW(hwnd, msg, wparam, lparam),
            };
        }

        let st = &mut *ptr;
        match msg {
            WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
            WM_ERASEBKGND => LRESULT(1),
            WM_SETCURSOR => {
                if !st.cursor.is_invalid() {
                    let _ = SetCursor(st.cursor);
                }
                LRESULT(1)
            }
            WM_DPICHANGED => {
                // Keep exact physical monitor bounds and re-enforce capture exclusion across DPI messages.
                let _ = SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE);
                LRESULT(0)
            }
            WM_LBUTTONDOWN => {
                let (cx, cy) =
                    clamp_drag_point(loword_i32(lparam), hiword_i32(lparam), st.img_w, st.img_h);
                st.dragging = true;
                st.start_x = cx;
                st.start_y = cy;
                st.curr_x = cx;
                st.curr_y = cy;
                let _ = SetCapture(hwnd);
                let _ = InvalidateRect(hwnd, None, false);
                LRESULT(0)
            }
            WM_MOUSEMOVE => {
                if st.dragging {
                    let (cx, cy) = clamp_drag_point(
                        loword_i32(lparam),
                        hiword_i32(lparam),
                        st.img_w,
                        st.img_h,
                    );
                    st.curr_x = cx;
                    st.curr_y = cy;
                    let _ = InvalidateRect(hwnd, None, false);
                }
                LRESULT(0)
            }
            WM_LBUTTONUP => {
                if st.dragging {
                    let (cx, cy) = clamp_drag_point(
                        loword_i32(lparam),
                        hiword_i32(lparam),
                        st.img_w,
                        st.img_h,
                    );
                    st.dragging = false;
                    let _ = ReleaseCapture();
                    let (rx0, ry0, rx1, ry1) = normalized_rect(st.start_x, st.start_y, cx, cy);
                    let rw = rx1 - rx0;
                    let rh = ry1 - ry0;
                    if rw >= 5 && rh >= 5 {
                        st.selected = Some((rx0, ry0, rw, rh));
                        let _ = DestroyWindow(hwnd);
                    } else {
                        let _ = InvalidateRect(hwnd, None, false);
                    }
                }
                LRESULT(0)
            }
            WM_RBUTTONDOWN | WM_RBUTTONUP => {
                if st.dragging {
                    st.dragging = false;
                    let _ = ReleaseCapture();
                }
                let _ = DestroyWindow(hwnd);
                LRESULT(0)
            }
            WM_CAPTURECHANGED => {
                if st.dragging {
                    st.dragging = false;
                    let _ = InvalidateRect(hwnd, None, false);
                }
                LRESULT(0)
            }
            WM_PAINT => {
                paint_snip(hwnd, st);
                LRESULT(0)
            }
            WM_CLOSE => {
                let _ = DestroyWindow(hwnd);
                LRESULT(0)
            }
            WM_DESTROY => {
                PostQuitMessage(0);
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }

    pub fn cancel_active_snip() {
        let raw = SNIP_HWND.load(Ordering::SeqCst);
        if raw != 0 {
            let hwnd = HWND(raw as *mut c_void);
            unsafe {
                let _ = PostMessageW(hwnd, WM_CLOSE, WPARAM(0), LPARAM(0));
            }
        }
    }

    pub fn open_snip_overlay(app: AppHandle, pending: PendingSnip) -> Result<(), String> {
        cancel_active_snip();
        for _ in 0..10 {
            if SNIP_HWND.load(Ordering::SeqCst) == 0 {
                break;
            }
            std::thread::sleep(Duration::from_millis(5));
        }

        std::thread::Builder::new()
            .name("mark-snip".into())
            .spawn(move || {
                if let Err(err) = run_snip_loop(&app, pending) {
                    crate::set_ui_error(&app, err);
                }
            })
            .map_err(|e| format!("failed to spawn snip thread: {e}"))?;

        Ok(())
    }

    fn run_snip_loop(app: &AppHandle, pending: PendingSnip) -> Result<(), String> {
        let img_w = pending.image.width() as i32;
        let img_h = pending.image.height() as i32;
        if img_w <= 0 || img_h <= 0 {
            return Err("captured monitor image is empty".into());
        }

        let pixel_bytes = (img_w as usize)
            .checked_mul(img_h as usize)
            .and_then(|px| px.checked_mul(4))
            .ok_or_else(|| "snip dimensions overflow".to_string())?;
        let rgba = pending.image.as_raw();
        if rgba.len() < pixel_bytes {
            return Err("captured monitor buffer smaller than image dimensions".into());
        }
        let rgba = &rgba[..pixel_bytes];
        let scale = if pending.scale_factor.is_finite() && pending.scale_factor > 0.0 {
            pending.scale_factor
        } else {
            1.0
        };

        let hinstance: HINSTANCE = unsafe {
            GetModuleHandleW(PCWSTR::null())
                .map_err(|e| format!("GetModuleHandleW failed: {e}"))?
                .into()
        };

        let cursor = unsafe { LoadCursorW(HINSTANCE::default(), IDC_ARROW).unwrap_or_default() };

        let mut state_box = unsafe {
            REGISTER_CLASS.call_once(|| {
                let wc = WNDCLASSEXW {
                    cbSize: mem::size_of::<WNDCLASSEXW>() as u32,
                    style: CS_HREDRAW | CS_VREDRAW,
                    lpfnWndProc: Some(snip_wnd_proc),
                    hInstance: hinstance,
                    hCursor: cursor,
                    hbrBackground: HBRUSH::default(),
                    lpszClassName: CLASS_NAME,
                    ..Default::default()
                };
                let _ = RegisterClassExW(&wc);
            });

            let (dim_dc, dim_bmp, dim_old, dim_ptr) = create_empty_bgra_dib(img_w, img_h)?;
            let (bright_dc, bright_bmp, bright_old, bright_ptr) =
                match create_empty_bgra_dib(img_w, img_h) {
                    Ok(res) => res,
                    Err(e) => {
                        release_dib(dim_dc, dim_bmp, dim_old);
                        return Err(e);
                    }
                };

            let dim_slice = std::slice::from_raw_parts_mut(dim_ptr, pixel_bytes);
            let bright_slice = std::slice::from_raw_parts_mut(bright_ptr, pixel_bytes);
            write_bgra_pair_into(rgba, bright_slice, dim_slice);

            let screen_dc = GetDC(HWND::default());
            let back_dc = CreateCompatibleDC(screen_dc);
            let back_bmp = CreateCompatibleBitmap(screen_dc, img_w, img_h);
            let _ = ReleaseDC(HWND::default(), screen_dc);
            if back_dc.is_invalid() || back_bmp.is_invalid() {
                if !back_bmp.is_invalid() {
                    let _ = DeleteObject(back_bmp);
                }
                if !back_dc.is_invalid() {
                    let _ = DeleteDC(back_dc);
                }
                release_dib(bright_dc, bright_bmp, bright_old);
                release_dib(dim_dc, dim_bmp, dim_old);
                return Err("failed to create snip back buffer".into());
            }
            let back_old = SelectObject(back_dc, back_bmp);

            let font_px = (13.0 * scale).round() as i32;
            let font = CreateFontW(
                -font_px,
                0,
                0,
                0,
                500,
                0,
                0,
                0,
                1,
                0,
                0,
                5,
                0,
                w!("Segoe UI"),
            );
            // 0x00F8BD38 is #38BDF8 (Tailwind sky-400) in Win32 COLORREF (0x00BBGGRR).
            let border_brush = CreateSolidBrush(COLORREF(0x00F8_BD38));
            let corner_brush = CreateSolidBrush(COLORREF(0x00FF_FFFF));
            let pill_bg_brush = CreateSolidBrush(COLORREF(0x0017_0602));
            let badge_pen = CreatePen(PS_SOLID, 1, COLORREF(0x00F8_BD38));
            let hint_pen = CreatePen(PS_SOLID, 1, COLORREF(0x0045_3528));

            Box::new(SnipState {
                img_w,
                img_h,
                scale,
                dim_dc,
                dim_bmp,
                dim_old,
                bright_dc,
                bright_bmp,
                bright_old,
                back_dc,
                back_bmp,
                back_old,
                font,
                cursor,
                border_brush,
                corner_brush,
                pill_bg_brush,
                badge_pen,
                hint_pen,
                dragging: false,
                start_x: 0,
                start_y: 0,
                curr_x: 0,
                curr_y: 0,
                selected: None,
            })
        };

        let hwnd = unsafe {
            CreateWindowExW(
                WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                CLASS_NAME,
                w!("Mark Snip"),
                WS_POPUP,
                pending.monitor_x,
                pending.monitor_y,
                img_w,
                img_h,
                HWND::default(),
                HMENU::default(),
                hinstance,
                None,
            )
            .map_err(|e| format!("CreateWindowExW snip failed: {e}"))?
        };

        let raw_ptr = Box::into_raw(state_box);
        let hwnd_raw = hwnd.0 as isize;
        unsafe {
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, raw_ptr as isize);
        }
        SNIP_HWND.store(hwnd_raw, Ordering::SeqCst);
        register_snip_escape(app);

        unsafe {
            let _ = SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE);
            let flags = SWP_FRAMECHANGED | SWP_NOACTIVATE;
            let _ = SetWindowPos(
                hwnd,
                HWND_TOPMOST,
                pending.monitor_x,
                pending.monitor_y,
                img_w,
                img_h,
                flags,
            );
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            let _ = SetWindowPos(
                hwnd,
                HWND_TOPMOST,
                pending.monitor_x,
                pending.monitor_y,
                img_w,
                img_h,
                flags,
            );
            let _ = SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE);

            let mut msg = MSG::default();
            while GetMessageW(&mut msg, HWND::default(), 0, 0).0 > 0 {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }

            SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
            state_box = Box::from_raw(raw_ptr);
        }

        if SNIP_HWND
            .compare_exchange(hwnd_raw, 0, Ordering::SeqCst, Ordering::SeqCst)
            .is_ok()
        {
            unregister_snip_escape(app);
        }

        let selected = state_box.selected.take();
        drop(state_box);

        if let Some((x, y, w, h)) = selected {
            let b64 = capture::crop_pending_snip_to_base64(
                &pending,
                x as f64,
                y as f64,
                w as f64,
                h as f64,
                Some(1.0),
            )?;
            ai::start_stateless_stream(app.clone(), b64);
        }
        Ok(())
    }
}

#[cfg(not(target_os = "windows"))]
mod win {
    use super::*;

    pub fn cancel_active_snip() {}

    pub fn open_snip_overlay(_app: AppHandle, _pending: PendingSnip) -> Result<(), String> {
        Err("native region snip is only supported on Windows".into())
    }
}

pub use win::{cancel_active_snip, open_snip_overlay};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clamp_and_normalize_handle_negative_and_reverse_drags() {
        assert_eq!(clamp_drag_point(-40, 1200, 1920, 1080), (0, 1080));
        assert_eq!(clamp_drag_point(2500, -10, 1920, 1080), (1920, 0));
        assert_eq!(normalized_rect(400, 300, 100, 50), (100, 50, 400, 300));
    }

    #[test]
    fn rgba_to_bgra_pair_swaps_channels_and_dims() {
        let rgba = [200u8, 100, 40, 128];
        let (bright, dim) = rgba_to_bgra_pair(&rgba);
        assert_eq!(bright, vec![40, 100, 200, 255]);
        assert!(dim[0] < bright[0] && dim[1] < bright[1] && dim[2] < bright[2]);
        assert_eq!(dim[3], 255);
    }

    #[test]
    fn write_bgra_pair_into_matches_rgba_to_bgra_pair() {
        let rgba = [12u8, 34, 56, 78, 90, 110, 130, 255];
        let (exp_bright, exp_dim) = rgba_to_bgra_pair(&rgba);
        let mut bright = vec![0u8; rgba.len()];
        let mut dim = vec![0u8; rgba.len()];
        write_bgra_pair_into(&rgba, &mut bright, &mut dim);
        assert_eq!(bright, exp_bright);
        assert_eq!(dim, exp_dim);
    }

    #[test]
    fn place_badge_origin_clamps_edges_and_flips_vertically() {
        // Normal: placed directly above top-left corner.
        assert_eq!(
            place_badge_origin(100, 200, 400, 90, 24, 1920, 1080, 6),
            (100, 170)
        );
        // Near top edge: flips below selection.
        assert_eq!(
            place_badge_origin(100, 10, 200, 90, 24, 1920, 1080, 6),
            (100, 206)
        );
        // Full height selection: falls back inside top-left.
        assert_eq!(
            place_badge_origin(0, 0, 1080, 90, 24, 1920, 1080, 6),
            (6, 6)
        );
        // Near right edge: clamps horizontally inside monitor.
        assert_eq!(
            place_badge_origin(1890, 200, 400, 90, 24, 1920, 1080, 6),
            (1824, 170)
        );
    }
}
