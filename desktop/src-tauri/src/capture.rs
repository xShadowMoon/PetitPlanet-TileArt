#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScreenRect {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

/// Mark a Windows HWND as excluded from desktop capture (WDA_EXCLUDEFROMCAPTURE = 0x11)
/// so BitBlt / screen-verification sees 100% pure underlying game pixels without any
/// color contamination from our own translucent blueprint overlay.
#[cfg(windows)]
pub fn set_exclude_from_capture(hwnd_raw: *mut core::ffi::c_void, on: bool) -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::SetWindowDisplayAffinity;
    const WDA_EXCLUDEFROMCAPTURE: u32 = 0x0000_0011;
    if hwnd_raw.is_null() {
        return false;
    }
    unsafe { SetWindowDisplayAffinity(hwnd_raw, if on { WDA_EXCLUDEFROMCAPTURE } else { 0 }) != 0 }
}

#[cfg(not(windows))]
pub fn set_exclude_from_capture(_hwnd_raw: *mut core::ffi::c_void, _on: bool) -> bool {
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

/// 点按钮时不抢走游戏的焦点
#[cfg(windows)]
pub fn set_no_activate(hwnd: *mut core::ffi::c_void) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetWindowLongPtrW, SetWindowLongPtrW, GWL_EXSTYLE, WS_EX_NOACTIVATE};
    if !hwnd.is_null() {
        unsafe {
            let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, ex | WS_EX_NOACTIVATE as isize);
        }
    }
}
#[cfg(not(windows))]
pub fn set_no_activate(_hwnd: *mut core::ffi::c_void) {}

/// 鼠标位置（桌面物理像素）
#[cfg(windows)]
pub fn cursor_pos() -> Option<(i32, i32)> {
    use windows_sys::Win32::{Foundation::POINT, UI::WindowsAndMessaging::GetCursorPos};
    let mut p = POINT { x: 0, y: 0 };
    (unsafe { GetCursorPos(&mut p) } != 0).then_some((p.x, p.y))
}
#[cfg(not(windows))]
pub fn cursor_pos() -> Option<(i32, i32)> {
    None
}

/// 鼠标键是不是按着
#[cfg(windows)]
pub fn mouse_down() -> bool {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON, VK_MBUTTON, VK_RBUTTON};
    [VK_LBUTTON, VK_RBUTTON, VK_MBUTTON].iter().any(|k| unsafe { GetAsyncKeyState(*k as i32) } < 0)
}
#[cfg(not(windows))]
pub fn mouse_down() -> bool {
    false
}

/// 当前最前面的窗口是不是游戏或本程序
#[cfg(windows)]
pub fn front_is_game_or_self(game: isize) -> bool {
    use windows_sys::Win32::System::Threading::GetCurrentProcessId;
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};
    unsafe {
        let f = GetForegroundWindow();
        if f.is_null() || f as isize == game {
            return true;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(f, &mut pid);
        pid == GetCurrentProcessId()
    }
}
#[cfg(not(windows))]
pub fn front_is_game_or_self(_game: isize) -> bool {
    true
}

/// 把游戏切到最前
#[cfg(windows)]
pub fn bring_to_front(hwnd: isize) {
    unsafe {
        windows_sys::Win32::UI::WindowsAndMessaging::SetForegroundWindow(hwnd as _);
    }
}
#[cfg(not(windows))]
pub fn bring_to_front(_hwnd: isize) {}

/// 标题得基本就是游戏名，才算游戏窗口：网页、聊天窗口的标题里也常带着游戏名
fn is_game_title(title: &str) -> bool {
    // 开发测试用：指定别的窗口当游戏
    if let Ok(t) = std::env::var("PP_GAME_TITLE") {
        return title == t;
    }
    let t: String = title.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect();
    t == "petitplanet" || (t.contains("星布谷地") && t.chars().count() <= 8 && !t.contains("地砖画"))
}

/// Detected game window client rect in physical desktop pixels.
#[derive(Debug, Clone)]
pub struct DetectedWindow {
    pub hwnd: isize,
    pub rect: ScreenRect,
}

/// Read-only scan of top-level visible Windows to locate the 《星布谷地》 / Petit Planet
/// game window client area (works for both Borderless Windowed and Windowed modes,
/// across single or multi-monitor setups; zero process access or injection).
#[cfg(windows)]
pub fn find_game_window_rect() -> Option<DetectedWindow> {
    use windows_sys::Win32::Foundation::{BOOL, HWND, LPARAM, POINT, RECT};
    use windows_sys::Win32::Graphics::Gdi::ClientToScreen;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetClientRect, GetWindowTextLengthW, GetWindowTextW, IsIconic, IsWindowVisible,
    };

    struct SearchCtx {
        best: Option<DetectedWindow>,
        best_area: u64,
    }

    unsafe extern "system" fn enum_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
        if IsWindowVisible(hwnd) == 0 || IsIconic(hwnd) != 0 {
            return 1;
        }
        let len = GetWindowTextLengthW(hwnd);
        if len <= 0 || len > 256 {
            return 1;
        }
        let mut buf = vec![0u16; (len + 1) as usize];
        let copied = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
        if copied <= 0 {
            return 1;
        }
        if !is_game_title(&String::from_utf16_lossy(&buf[..copied as usize])) {
            return 1;
        }

        let mut cr: RECT = core::mem::zeroed();
        if GetClientRect(hwnd, &mut cr) == 0 {
            return 1;
        }
        let cw = (cr.right - cr.left).max(0) as u32;
        let ch = (cr.bottom - cr.top).max(0) as u32;
        if cw < 400 || ch < 300 {
            return 1;
        }
        let mut tl = POINT { x: 0, y: 0 };
        if ClientToScreen(hwnd, &mut tl) == 0 {
            return 1;
        }

        let area = (cw as u64) * (ch as u64);
        let ctx = &mut *(lparam as *mut SearchCtx);
        if area > ctx.best_area {
            ctx.best_area = area;
            ctx.best = Some(DetectedWindow {
                hwnd: hwnd as isize,
                rect: ScreenRect {
                    x: tl.x,
                    y: tl.y,
                    width: cw,
                    height: ch,
                },
            });
        }
        1
    }

    let mut ctx = SearchCtx {
        best: None,
        best_area: 0,
    };
    unsafe {
        EnumWindows(Some(enum_proc), (&mut ctx as *mut SearchCtx) as LPARAM);
    }
    ctx.best
}

#[cfg(not(windows))]
pub fn find_game_window_rect() -> Option<DetectedWindow> {
    None
}

/// Capture an arbitrary desktop screen rectangle (in physical pixels) using standard
/// read-only Win32 GDI BitBlt (zero game-process injection, zero hooks).
/// Returns top-down BGRA8 bytes of length `rect.width * rect.height * 4`.
#[cfg(windows)]
pub fn capture_region_bgra(rect: ScreenRect) -> Result<Vec<u8>, String> {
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

        let px = if ok != 0 { core::slice::from_raw_parts(bits as *const u8, byte_len).to_vec() } else { Vec::new() };

        SelectObject(hdc_mem, old_obj);
        DeleteObject(hbmp);
        DeleteDC(hdc_mem);
        ReleaseDC(null_mut(), hdc_screen);

        if ok == 0 {
            return Err("屏幕读取失败（请确认游戏处于无边框或窗口模式）".into());
        }
        Ok(px)
    }
}

#[cfg(not(windows))]
pub fn capture_region_bgra(_rect: ScreenRect) -> Result<Vec<u8>, String> {
    Err("实时屏幕地板检测目前仅支持 Windows PC".into())
}

#[cfg(test)]
mod tests {
    use super::is_game_title;
    #[test]
    fn only_the_game_itself_counts() {
        for t in ["星布谷地", "Petit Planet", "PetitPlanet", "云·星布谷地"] {
            assert!(is_game_title(t), "{t}");
        }
        for t in ["Petit planet tiles 投影建造工具 — Claude", "星布谷地地砖画生成器 · 蓝图助手", "星布谷地蓝图叠加层", "星布谷地攻略 - 哔哩哔哩", "Petit Planet Wiki - Edge"] {
            assert!(!is_game_title(t), "{t}");
        }
    }
}
