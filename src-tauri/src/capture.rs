use base64::{engine::general_purpose::STANDARD, Engine};
use image::codecs::jpeg::JpegEncoder;
use image::imageops::{crop_imm, resize, FilterType};
use image::{DynamicImage, RgbaImage};
use std::io::Cursor;
use xcap::Monitor;

const MAX_SEND_WIDTH: u32 = 1600;
const JPEG_QUALITY: u8 = 85;
const MIN_SNIP_PX: f64 = 5.0;

#[derive(Debug, Clone)]
pub struct PendingSnip {
    pub image: RgbaImage,
    pub monitor_x: i32,
    pub monitor_y: i32,
    pub monitor_width: u32,
    pub monitor_height: u32,
    pub scale_factor: f64,
}

#[cfg(target_os = "windows")]
fn get_cursor_pos() -> Result<(i32, i32), String> {
    use windows::Win32::Foundation::POINT;
    use windows::Win32::UI::WindowsAndMessaging::GetCursorPos;

    let mut pt = POINT::default();
    unsafe { GetCursorPos(&mut pt) }.map_err(|e| format!("GetCursorPos failed: {e}"))?;
    Ok((pt.x, pt.y))
}

#[cfg(not(target_os = "windows"))]
fn get_cursor_pos() -> Result<(i32, i32), String> {
    Ok((0, 0))
}

pub fn point_in_rect(px: i32, py: i32, rx: i32, ry: i32, rw: u32, rh: u32) -> bool {
    let (px, py) = (px as i64, py as i64);
    let (rx, ry, rw, rh) = (rx as i64, ry as i64, rw as i64, rh as i64);
    rw > 0 && rh > 0 && px >= rx && px < rx + rw && py >= ry && py < ry + rh
}

fn find_active_monitor() -> Result<Monitor, String> {
    let (cx, cy) = get_cursor_pos()?;
    if let Ok(monitor) = Monitor::from_point(cx, cy) {
        return Ok(monitor);
    }

    let monitors = Monitor::all().map_err(|e| format!("Monitor::all failed: {e}"))?;
    if monitors.is_empty() {
        return Err("no monitors detected".into());
    }

    for m in &monitors {
        let mx = m.x().map_err(|e| format!("monitor.x failed: {e}"))?;
        let my = m.y().map_err(|e| format!("monitor.y failed: {e}"))?;
        let mw = m.width().map_err(|e| format!("monitor.width failed: {e}"))?;
        let mh = m.height().map_err(|e| format!("monitor.height failed: {e}"))?;
        if point_in_rect(cx, cy, mx, my, mw, mh) {
            return Ok(m.clone());
        }
    }

    if let Some(primary) = monitors.iter().find(|m| m.is_primary().unwrap_or(false)) {
        return Ok(primary.clone());
    }
    Ok(monitors.into_iter().next().unwrap())
}

pub fn capture_active_monitor_raw() -> Result<PendingSnip, String> {
    let monitor = find_active_monitor()?;
    let mx = monitor.x().map_err(|e| format!("monitor.x failed: {e}"))?;
    let my = monitor.y().map_err(|e| format!("monitor.y failed: {e}"))?;
    let mw = monitor.width().map_err(|e| format!("monitor.width failed: {e}"))?;
    let mh = monitor.height().map_err(|e| format!("monitor.height failed: {e}"))?;
    let scale = monitor
        .scale_factor()
        .map_err(|e| format!("monitor.scale_factor failed: {e}"))? as f64;
    let img = monitor
        .capture_image()
        .map_err(|e| format!("monitor.capture_image failed: {e}"))?;

    Ok(PendingSnip {
        image: img,
        monitor_x: mx,
        monitor_y: my,
        monitor_width: mw,
        monitor_height: mh,
        scale_factor: if scale.is_finite() && scale > 0.0 {
            scale
        } else {
            1.0
        },
    })
}

pub fn clamp_crop_rect(
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    scale: f64,
    img_w: u32,
    img_h: u32,
) -> Option<(u32, u32, u32, u32)> {
    if img_w == 0
        || img_h == 0
        || !x.is_finite()
        || !y.is_finite()
        || !w.is_finite()
        || !h.is_finite()
        || !scale.is_finite()
        || w < MIN_SNIP_PX
        || h < MIN_SNIP_PX
    {
        return None;
    }
    let eff_scale = if scale > 0.0 { scale } else { 1.0 };
    let x0 = (x * eff_scale).round().clamp(0.0, img_w as f64) as u32;
    let y0 = (y * eff_scale).round().clamp(0.0, img_h as f64) as u32;
    let x1 = ((x + w) * eff_scale).round().clamp(0.0, img_w as f64) as u32;
    let y1 = ((y + h) * eff_scale).round().clamp(0.0, img_h as f64) as u32;

    let cw = x1.saturating_sub(x0);
    let ch = y1.saturating_sub(y0);
    if cw == 0 || ch == 0 {
        return None;
    }
    Some((x0, y0, cw, ch))
}

pub fn encode_rgba_to_jpeg_base64(img: RgbaImage) -> Result<String, String> {
    let resized = if img.width() > MAX_SEND_WIDTH {
        let target_h = ((img.height() as u64 * MAX_SEND_WIDTH as u64) / img.width() as u64)
            .max(1) as u32;
        resize(&img, MAX_SEND_WIDTH, target_h, FilterType::Triangle)
    } else {
        img
    };

    let rgb = DynamicImage::ImageRgba8(resized).to_rgb8();
    let mut out = Cursor::new(Vec::new());
    let encoder = JpegEncoder::new_with_quality(&mut out, JPEG_QUALITY);
    rgb.write_with_encoder(encoder)
        .map_err(|e| format!("JPEG encode failed: {e}"))?;
    Ok(STANDARD.encode(out.into_inner()))
}

pub fn capture_full_active_monitor_base64() -> Result<String, String> {
    let monitor = find_active_monitor()?;
    let img = monitor
        .capture_image()
        .map_err(|e| format!("monitor.capture_image failed: {e}"))?;
    encode_rgba_to_jpeg_base64(img)
}

pub fn crop_pending_snip_to_base64(
    pending: &PendingSnip,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    window_scale: Option<f64>,
) -> Result<String, String> {
    let scale = window_scale
        .filter(|s| s.is_finite() && *s > 0.0)
        .unwrap_or(pending.scale_factor);
    let (cx, cy, cw, ch) = clamp_crop_rect(
        x,
        y,
        width,
        height,
        scale,
        pending.image.width(),
        pending.image.height(),
    )
    .ok_or_else(|| "snip region too small (< 5px)".to_string())?;

    let cropped = crop_imm(&pending.image, cx, cy, cw, ch).to_image();
    encode_rgba_to_jpeg_base64(cropped)
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{ImageFormat, Rgba};

    #[test]
    fn clamp_crop_handles_micro_click_dpi_and_bounds() {
        assert_eq!(clamp_crop_rect(10.0, 10.0, 4.9, 20.0, 1.0, 1920, 1080), None);
        assert_eq!(clamp_crop_rect(10.0, 10.0, 20.0, 4.0, 1.5, 1920, 1080), None);

        assert_eq!(
            clamp_crop_rect(100.0, 200.0, 300.0, 400.0, 1.5, 2880, 1620),
            Some((150, 300, 450, 600))
        );

        assert_eq!(
            clamp_crop_rect(-20.0, 900.0, 500.0, 300.0, 1.0, 1000, 1000),
            Some((0, 900, 480, 100))
        );

        assert_eq!(
            clamp_crop_rect(80.0, 160.0, 400.0, 200.0, 1.25, 1920, 1080),
            Some((100, 200, 500, 250))
        );

        // Edge drags reaching past right/bottom bounds clamp cleanly without underflow.
        assert_eq!(
            clamp_crop_rect(950.0, 950.0, 200.0, 200.0, 1.0, 1000, 1000),
            Some((950, 950, 50, 50))
        );

        // Completely off-screen or non-finite inputs return None instead of 1px garbage.
        assert_eq!(clamp_crop_rect(1200.0, 100.0, 100.0, 100.0, 1.0, 1000, 1000), None);
        assert_eq!(clamp_crop_rect(-200.0, 100.0, 100.0, 100.0, 1.0, 1000, 1000), None);
        assert_eq!(clamp_crop_rect(100.0, -200.0, 100.0, 100.0, 1.0, 1000, 1000), None);
        assert_eq!(clamp_crop_rect(100.0, 1200.0, 100.0, 100.0, 1.0, 1000, 1000), None);
        assert_eq!(clamp_crop_rect(f64::NAN, 10.0, 50.0, 50.0, 1.0, 1000, 1000), None);
        assert_eq!(clamp_crop_rect(10.0, 10.0, 50.0, 50.0, f64::INFINITY, 1000, 1000), None);
    }

    #[test]
    fn point_in_rect_handles_negative_and_exact_edges() {
        assert!(point_in_rect(-1920, -1080, -1920, -1080, 1920, 1080));
        assert!(point_in_rect(-1, -1, -1920, -1080, 1920, 1080));
        assert!(!point_in_rect(0, -1, -1920, -1080, 1920, 1080));
        assert!(!point_in_rect(-1, 0, -1920, -1080, 1920, 1080));
        assert!(!point_in_rect(0, 0, -1920, -1080, 1920, 1080));
    }

    #[test]
    fn encode_resizes_wide_image_to_1600px_jpeg() {
        let wide = RgbaImage::from_pixel(2000, 1000, Rgba([20, 40, 80, 255]));
        let b64 = encode_rgba_to_jpeg_base64(wide).unwrap();
        let bytes = STANDARD.decode(b64).unwrap();
        let decoded = image::load_from_memory_with_format(&bytes, ImageFormat::Jpeg).unwrap();
        assert_eq!(decoded.width(), 1600);
        assert_eq!(decoded.height(), 800);

        let small = RgbaImage::from_pixel(800, 600, Rgba([20, 40, 80, 255]));
        let b64_small = encode_rgba_to_jpeg_base64(small).unwrap();
        let bytes_small = STANDARD.decode(b64_small).unwrap();
        let decoded_small =
            image::load_from_memory_with_format(&bytes_small, ImageFormat::Jpeg).unwrap();
        assert_eq!(decoded_small.width(), 800);
        assert_eq!(decoded_small.height(), 600);
    }
}
