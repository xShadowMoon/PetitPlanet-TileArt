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
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetWindowDisplayAffinity, SetWindowDisplayAffinity};
    const WDA_EXCLUDEFROMCAPTURE: u32 = 0x0000_0011;
    if hwnd_raw.is_null() {
        return false;
    }
    let want = if on { WDA_EXCLUDEFROMCAPTURE } else { 0 };
    let mut cur = 0u32;
    if unsafe { GetWindowDisplayAffinity(hwnd_raw, &mut cur) } != 0 && cur == want {
        return true;
    }
    unsafe { SetWindowDisplayAffinity(hwnd_raw, want) != 0 }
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

/// 盖在游戏上面的别的窗口（桌面像素）。mine 是蓝图自己的几个窗口；说不准时返回 None，照旧就行
#[cfg(windows)]
pub fn windows_over(game: isize, rect: ScreenRect, mine: &[isize]) -> Option<Vec<ScreenRect>> {
    use windows_sys::Win32::Foundation::{BOOL, HWND, LPARAM, RECT};
    use windows_sys::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetForegroundWindow, GetWindowLongPtrW, GetWindowRect, GetWindowThreadProcessId, IsIconic, IsWindowVisible, GWL_EXSTYLE, WS_EX_TOPMOST, WS_EX_TRANSPARENT,
    };
    struct Ctx<'a> {
        game: isize,
        pid: u32,
        rect: ScreenRect,
        mine: &'a [isize],
        out: Vec<ScreenRect>,
        met: bool,
    }
    unsafe extern "system" fn each(w: HWND, p: LPARAM) -> BOOL {
        let c = &mut *(p as *mut Ctx);
        // 从最上面一个个往下数，数到游戏就停
        if w as isize == c.game {
            c.met = true;
            return 0;
        }
        if c.mine.contains(&(w as isize)) || IsWindowVisible(w) == 0 || IsIconic(w) != 0 {
            return 1;
        }
        // 一直置顶的多半是桌宠、帧数显示这类小东西，不算
        let ex = GetWindowLongPtrW(w, GWL_EXSTYLE) as u32;
        if ex & (WS_EX_TOPMOST | WS_EX_TRANSPARENT) != 0 {
            return 1;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(w, &mut pid);
        let mut hid = 0u32;
        DwmGetWindowAttribute(w, DWMWA_CLOAKED as u32, &mut hid as *mut u32 as _, 4);
        if pid == c.pid || hid != 0 {
            return 1;
        }
        let mut r: RECT = core::mem::zeroed();
        if DwmGetWindowAttribute(w, DWMWA_EXTENDED_FRAME_BOUNDS as u32, &mut r as *mut RECT as _, core::mem::size_of::<RECT>() as u32) != 0 && GetWindowRect(w, &mut r) == 0 {
            return 1;
        }
        let g = c.rect;
        let (x0, y0) = (r.left.max(g.x), r.top.max(g.y));
        let (x1, y1) = (r.right.min(g.x + g.width as i32), r.bottom.min(g.y + g.height as i32));
        if x1 - x0 >= 40 && y1 - y0 >= 40 {
            c.out.push(ScreenRect { x: x0, y: y0, width: (x1 - x0) as u32, height: (y1 - y0) as u32 });
        }
        1
    }
    unsafe {
        let f = GetForegroundWindow();
        if f.is_null() {
            return None;
        }
        if f as isize == game {
            return Some(Vec::new());
        }
        let mut c = Ctx { game, pid: 0, rect, mine, out: Vec::new(), met: false };
        GetWindowThreadProcessId(game as _, &mut c.pid);
        EnumWindows(Some(each), &mut c as *mut Ctx as LPARAM);
        c.met.then_some(c.out)
    }
}
#[cfg(not(windows))]
pub fn windows_over(_game: isize, _rect: ScreenRect, _mine: &[isize]) -> Option<Vec<ScreenRect>> {
    None
}

/// 游戏画面被挡住了多少（0～1）
pub fn covered(game: ScreenRect, over: &[ScreenRect]) -> f64 {
    let (n, m) = (32, 18);
    let hit = (0..n * m)
        .filter(|i| {
            let x = game.x as f64 + (0.5 + (i % n) as f64) / n as f64 * game.width as f64;
            let y = game.y as f64 + (0.5 + (i / n) as f64) / m as f64 * game.height as f64;
            over.iter().any(|r| r.has(x as i32, y as i32))
        })
        .count();
    hit as f64 / (n * m) as f64
}

impl ScreenRect {
    pub fn has(&self, x: i32, y: i32) -> bool {
        x >= self.x && y >= self.y && x < self.x + self.width as i32 && y < self.y + self.height as i32
    }
}

/// 游戏最小化了就放出来
#[cfg(windows)]
pub fn wake_game() -> bool {
    use windows_sys::Win32::Foundation::{BOOL, HWND, LPARAM};
    use windows_sys::Win32::UI::WindowsAndMessaging::{EnumWindows, GetWindowTextW, IsIconic, IsWindowVisible, ShowWindowAsync, SW_RESTORE};
    unsafe extern "system" fn each(w: HWND, p: LPARAM) -> BOOL {
        let mut b = [0u16; 128];
        if IsWindowVisible(w) != 0 && IsIconic(w) != 0 {
            let n = GetWindowTextW(w, b.as_mut_ptr(), 128);
            if n > 0 && is_game_title(&String::from_utf16_lossy(&b[..n as usize])) {
                *(p as *mut isize) = w as isize;
                return 0;
            }
        }
        1
    }
    let mut w = 0isize;
    unsafe {
        EnumWindows(Some(each), &mut w as *mut isize as LPARAM);
        w != 0 && ShowWindowAsync(w as _, SW_RESTORE) != 0
    }
}
#[cfg(not(windows))]
pub fn wake_game() -> bool {
    false
}

/// 当前最前面的是不是本程序的窗口
#[cfg(windows)]
pub fn front_is_self() -> bool {
    use windows_sys::Win32::System::Threading::GetCurrentProcessId;
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};
    let mut pid = 0u32;
    unsafe {
        GetWindowThreadProcessId(GetForegroundWindow(), &mut pid);
        pid == GetCurrentProcessId()
    }
}
#[cfg(not(windows))]
pub fn front_is_self() -> bool {
    false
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
    use super::{covered, is_game_title, ScreenRect};
    #[test]
    fn half_covered_is_not_gone() {
        let r = |x, y, width, height| ScreenRect { x, y, width, height };
        let g = r(100, 50, 1600, 900);
        assert_eq!(covered(g, &[]), 0.0);
        assert!((covered(g, &[r(100, 50, 800, 900)]) - 0.5).abs() < 0.02);
        assert_eq!(covered(g, &[r(100, 50, 800, 900), r(900, 0, 900, 1000)]), 1.0);
    }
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
