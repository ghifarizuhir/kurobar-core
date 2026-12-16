use crate::capture::CaptureRect;
use image::RgbaImage;

pub fn monitor_under_cursor(cursor_x: i32, cursor_y: i32, bounds: &[CaptureRect]) -> Option<usize> {
    let x = i64::from(cursor_x);
    let y = i64::from(cursor_y);
    bounds.iter().position(|bound| {
        let left = i64::from(bound.x);
        let top = i64::from(bound.y);
        let right = left + i64::from(bound.width);
        let bottom = top + i64::from(bound.height);
        x >= left && x < right && y >= top && y < bottom
    })
}

pub fn bgrx_to_rgba(bytes: &[u8], width: u32, height: u32) -> Result<Vec<u8>, String> {
    let expected = (width as usize)
        .checked_mul(height as usize)
        .and_then(|pixels| pixels.checked_mul(4))
        .ok_or_else(|| "Capture dimensions are too large.".to_string())?;
    if bytes.len() != expected {
        return Err(format!(
            "Capture buffer size mismatch: expected {expected}, got {}.",
            bytes.len()
        ));
    }
    let mut rgba = Vec::with_capacity(expected);
    for pixel in bytes.as_chunks::<4>().0 {
        rgba.extend_from_slice(&[pixel[2], pixel[1], pixel[0], 255]);
    }
    Ok(rgba)
}

fn validate_region(region: CaptureRect) -> Result<(), String> {
    if region.width == 0 || region.height == 0 {
        return Err("Capture area is empty.".to_string());
    }
    Ok(())
}

#[cfg(target_os = "linux")]
pub fn capture_region(region: CaptureRect) -> Result<RgbaImage, String> {
    use xcb::x::{Drawable, GetImage, ImageFormat, ImageOrder};

    validate_region(region)?;
    let x = i16::try_from(region.x)
        .map_err(|_| "The selected area is outside the screen.".to_string())?;
    let y = i16::try_from(region.y)
        .map_err(|_| "The selected area is outside the screen.".to_string())?;
    let width = u16::try_from(region.width)
        .map_err(|_| "The selected area is too large to capture.".to_string())?;
    let height = u16::try_from(region.height)
        .map_err(|_| "The selected area is too large to capture.".to_string())?;
    if x < 0 || y < 0 {
        return Err("The selected area is outside the screen.".to_string());
    }

    let (conn, screen_num) = xcb::Connection::connect(None)
        .map_err(|_| "Screen capture is unavailable. Make sure an X11 display is running and try again.".to_string())?;
    let setup = conn.get_setup();
    let screen = setup
        .roots()
        .nth(screen_num as usize)
        .or_else(|| setup.roots().next())
        .ok_or_else(|| "No display was found.".to_string())?;
    let root = screen.root();

    let cookie = conn.send_request(&GetImage {
        format: ImageFormat::ZPixmap,
        drawable: Drawable::Window(root),
        x,
        y,
        width,
        height,
        plane_mask: u32::MAX,
    });
    let reply = conn
        .wait_for_reply(cookie)
        .map_err(|_| "Couldn't capture the screen. Try again.".to_string())?;
    let depth = reply.depth();
    let pixmap = setup
        .pixmap_formats()
        .iter()
        .find(|format| format.depth() == depth)
        .ok_or_else(|| "The display uses an unsupported color format.".to_string())?;
    if !matches!(depth, 24 | 32)
        || pixmap.bits_per_pixel() as u32 != 32
        || setup.bitmap_format_bit_order() != ImageOrder::LsbFirst
    {
        return Err("The display uses an unsupported color format.".to_string());
    }

    let rgba = bgrx_to_rgba(reply.data(), region.width, region.height)?;
    RgbaImage::from_raw(region.width, region.height, rgba)
        .ok_or_else(|| "Couldn't process the screenshot.".to_string())
}

#[cfg(target_os = "windows")]
pub fn capture_region(region: CaptureRect) -> Result<RgbaImage, String> {
    use windows::Win32::Graphics::Gdi::{
        BitBlt, CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, GetDC, ReleaseDC,
        SelectObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HBITMAP, HDC,
        HGDIOBJ, SRCCOPY,
    };

    validate_region(region)?;
    if region.width > i32::MAX as u32 || region.height > i32::MAX as u32 {
        return Err("The selected area is too large to capture.".to_string());
    }

    unsafe {
        let screen_dc = GetDC(None);
        if screen_dc.is_invalid() {
            return Err("Couldn't access the desktop. Try again.".to_string());
        }
        let result = (|| -> Result<RgbaImage, String> {
            let mem_dc = CreateCompatibleDC(screen_dc);
            if mem_dc.is_invalid() {
                return Err("Couldn't start screen capture. Try again.".to_string());
            }
            let mut bits = std::ptr::null_mut();
            let bmi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: region.width as i32,
                    biHeight: -(region.height as i32),
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            let bitmap: HBITMAP = match CreateDIBSection(
                mem_dc,
                &bmi,
                DIB_RGB_COLORS,
                &mut bits,
                None,
                0,
            ) {
                Ok(bitmap) => bitmap,
                Err(error) => {
                    let _ = DeleteDC(mem_dc);
                    return Err("Couldn't capture the screen. Try again.".to_string());
                }
            };
            if bits.is_null() {
                let _ = DeleteObject(HGDIOBJ(bitmap.0));
                let _ = DeleteDC(mem_dc);
                return Err("Couldn't process the screenshot.".to_string());
            }

            let old = SelectObject(mem_dc, HGDIOBJ(bitmap.0));
            let blt = BitBlt(
                mem_dc,
                0,
                0,
                region.width as i32,
                region.height as i32,
                screen_dc,
                region.x,
                region.y,
                SRCCOPY,
            );
            let pixel_result = match blt {
                Ok(()) => {
                    let len = (region.width as usize)
                        .checked_mul(region.height as usize)
                        .and_then(|pixels| pixels.checked_mul(4))
                        .ok_or_else(|| "Capture dimensions are too large.".to_string())?;
                    let slice = std::slice::from_raw_parts(bits as *const u8, len);
                    bgrx_to_rgba(slice, region.width, region.height).and_then(|rgba| {
                        RgbaImage::from_raw(region.width, region.height, rgba)
                            .ok_or_else(|| "Couldn't process the screenshot.".to_string())
                    })
                }
                Err(_) => Err("Couldn't capture the screen. Try again.".to_string()),
            };
            if !old.is_invalid() {
                SelectObject(mem_dc, old);
            }
            let _ = DeleteObject(HGDIOBJ(bitmap.0));
            let _ = DeleteDC(mem_dc);
            pixel_result
        })();
        let _ = ReleaseDC(None, screen_dc);
        result
    }
}

#[cfg(not(any(target_os = "linux", target_os = "windows")))]
pub fn capture_region(_region: CaptureRect) -> Result<RgbaImage, String> {
    Err("Screen capture is not supported on this platform.".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::capture::CaptureRect;

    #[test]
    fn monitor_under_cursor_handles_multi_monitor_and_negative_origins() {
        let bounds = [
            CaptureRect { x: 0, y: 0, width: 1920, height: 1080 },
            CaptureRect { x: -1280, y: 0, width: 1280, height: 1024 },
        ];
        assert_eq!(monitor_under_cursor(10, 10, &bounds), Some(0));
        assert_eq!(monitor_under_cursor(-10, 10, &bounds), Some(1));
        assert_eq!(monitor_under_cursor(1920, 0, &bounds), None);
        assert_eq!(monitor_under_cursor(-1280, 1024, &bounds), None);
    }

    #[test]
    fn bgrx_to_rgba_converts_and_validates_length() {
        assert_eq!(
            bgrx_to_rgba(&[1, 2, 3, 4, 5, 6, 7, 8], 2, 1).unwrap(),
            vec![3, 2, 1, 255, 7, 6, 5, 255]
        );
        assert!(bgrx_to_rgba(&[0; 3], 1, 1).is_err());
    }
}
