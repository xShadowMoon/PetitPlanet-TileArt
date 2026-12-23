use blueprint_core::ScreenRect;

/// Mark a Windows HWND as excluded from desktop capture (WDA_EXCLUDEFROMCAPTURE = 0x11)
/// so BitBlt / screen-verification sees 100% pure underlying game pixels without any
/// color contamination from our own translucent blueprint overlay.
#[cfg(windows)]
pub fn set_exclude_from_capture(hwnd_raw: *mut core::ffi::c_void) -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::SetWindowDisplayAffinity;
    const WDA_EXCLUDEFROMCAPTURE: u32 = 0x0000_0011;
    if hwnd_raw.is_null() {
        return false;
    }
    unsafe { SetWindowDisplayAffinity(hwnd_raw, WDA_EXCLUDEFROMCAPTURE) != 0 }
}

#[cfg(not(windows))]
pub fn set_exclude_from_capture(_hwnd_raw: *mut core::ffi::c_void) -> bool {
    false
}

/// Guarantee the floating dock window ALWAYS stays above the fullscreen transparent
/// overlay in Windows Z-order (even when clicking/dragging the overlay) by setting
/// overlay as dock's Win32 owner and raising dock as TOPMOST without stealing focus.
#[cfg(windows)]
pub fn bind_dock_above_overlay(
    dock_hwnd: *mut core::ffi::c_void,
    overlay_hwnd: *mut core::ffi::c_void,
) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        SetWindowLongPtrW, SetWindowPos, GWLP_HWNDPARENT, HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOMOVE,
        SWP_NOSIZE,
    };
    if dock_hwnd.is_null() {
        return;
    }
    unsafe {
        if !overlay_hwnd.is_null() {
            SetWindowLongPtrW(dock_hwnd, GWLP_HWNDPARENT, overlay_hwnd as isize);
        }
        SetWindowPos(
            dock_hwnd,
            HWND_TOPMOST,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        );
    }
}

#[cfg(not(windows))]
pub fn bind_dock_above_overlay(
    _dock_hwnd: *mut core::ffi::c_void,
    _overlay_hwnd: *mut core::ffi::c_void,
) {
}

/// Capture an arbitrary desktop screen rectangle (in physical pixels) using standard
/// read-only Win32 GDI BitBlt (zero game-process injection, zero hooks).
/// Returns top-down RGBA8 bytes of length `rect.width * rect.height * 4`.
#[cfg(windows)]
pub fn capture_region_rgba(rect: ScreenRect) -> Result<Vec<u8>, String> {
    use core::ffi::c_void;
    use core::ptr::null_mut;
    use windows_sys::Win32::Graphics::Gdi::{
        BitBlt, CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, GetDC, ReleaseDC,
        SelectObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, SRCCOPY,
    };

    if rect.width == 0 || rect.height == 0 {
        return Err("捕获区域尺寸为空".into());
    }
    if rect.width > 8192 || rect.height > 8192 {
        return Err("捕获区域超出上限".into());
    }

    let w = rect.width as i32;
    let h = rect.height as i32;
    let pixel_count = (rect.width as usize) * (rect.height as usize);
    let byte_len = pixel_count * 4;

    unsafe {
        let hdc_screen = GetDC(null_mut());
        if hdc_screen.is_null() {
            return Err("无法获取屏幕 DC".into());
        }
        let hdc_mem = CreateCompatibleDC(hdc_screen);
        if hdc_mem.is_null() {
            ReleaseDC(null_mut(), hdc_screen);
            return Err("无法创建内存 DC".into());
        }

        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: core::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h, // top-down DIB
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                biSizeImage: 0,
                biXPelsPerMeter: 0,
                biYPelsPerMeter: 0,
                biClrUsed: 0,
                biClrImportant: 0,
            },
            bmiColors: [core::mem::zeroed()],
        };

        let mut bits: *mut c_void = null_mut();
        let hbmp = CreateDIBSection(hdc_mem, &bmi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        if hbmp.is_null() || bits.is_null() {
            DeleteDC(hdc_mem);
            ReleaseDC(null_mut(), hdc_screen);
            return Err("无法创建 DIB 缓冲区".into());
        }

        let old_obj = SelectObject(hdc_mem, hbmp);
        let ok = BitBlt(hdc_mem, 0, 0, w, h, hdc_screen, rect.x, rect.y, SRCCOPY);

        let mut rgba = vec![0u8; byte_len];
        if ok != 0 {
            let src = core::slice::from_raw_parts(bits as *const u8, byte_len);
            // Convert BGRA -> RGBA
            for i in (0..byte_len).step_by(4) {
                rgba[i] = src[i + 2];
                rgba[i + 1] = src[i + 1];
                rgba[i + 2] = src[i];
                rgba[i + 3] = 255;
            }
        }

        SelectObject(hdc_mem, old_obj);
        DeleteObject(hbmp);
        DeleteDC(hdc_mem);
        ReleaseDC(null_mut(), hdc_screen);

        if ok == 0 {
            return Err("屏幕读取失败（请确认游戏处于无边框或窗口模式）".into());
        }
        Ok(rgba)
    }
}

#[cfg(not(windows))]
pub fn capture_region_rgba(_rect: ScreenRect) -> Result<Vec<u8>, String> {
    Err("实时屏幕地板检测目前仅支持 Windows PC".into())
}
