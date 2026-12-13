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

fn find_active_monitor() -> Result<Monitor, String> {
    let (cx, cy) = get_cursor_pos()?;
    let monitors = Monitor::all().map_err(|e| format!("Monitor::all failed: {e}"))?;
    if monitors.is_empty() {
        return Err("no monitors detected".into());
    }

    for m in &monitors {
        let mx = m.x().map_err(|e| format!("monitor.x failed: {e}"))?;
        let my = m.y().map_err(|e| format!("monitor.y failed: {e}"))?;
        let mw = m.width().map_err(|e| format!("monitor.width failed: {e}"))? as i32;
        let mh = m.height().map_err(|e| format!("monitor.height failed: {e}"))? as i32;
        if cx >= mx && cx < mx + mw && cy >= my && cy < my + mh {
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
        scale_factor: if scale > 0.0 { scale } else { 1.0 },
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
    if img_w == 0 || img_h == 0 || w < MIN_SNIP_PX || h < MIN_SNIP_PX {
        return None;
    }
    let eff_scale = if scale > 0.0 { scale } else { 1.0 };
    let max_x = img_w.saturating_sub(1);
    let max_y = img_h.saturating_sub(1);

    let sx = (x * eff_scale).round().clamp(0.0, max_x as f64) as u32;
    let sy = (y * eff_scale).round().clamp(0.0, max_y as f64) as u32;
    let sw = (w * eff_scale).round().max(1.0) as u32;
    let sh = (h * eff_scale).round().max(1.0) as u32;

    let clamped_w = sw.min(img_w - sx).max(1);
    let clamped_h = sh.min(img_h - sy).max(1);
    Some((sx, sy, clamped_w, clamped_h))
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
    let scale = window_scale.filter(|s| *s > 0.0).unwrap_or(pending.scale_factor);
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
            Some((0, 900, 500, 100))
        );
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
