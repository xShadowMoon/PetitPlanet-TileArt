//! 取游戏画面。优先用 Windows 自带的「只抓一个窗口」（Windows Graphics Capture）：
//! 比抓整块屏幕快，画面里也不会有蓝图自己，录屏时照样能跟镜头、查对错。
//! 系统太旧、去不掉黄框、或者没开游戏时，退回抓屏幕。

use crate::capture::{self, ScreenRect};
use blueprint_core::img::Gray;
use blueprint_core::mark::Patch;
use blueprint_core::snap::WORK_H;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// 一帧画面。g 是识别用的缩小灰度图 = 原画面 × s；px 只在认砖、查对错时才留
pub struct Shot {
    pub px: Option<Arc<Pixels>>,
    pub w: usize,
    pub h: usize,
    pub g: Gray,
    pub s: f64,
    /// 鼠标附近一小块彩色画面，找游戏画的方框用；没要就没有
    pub near: Option<Patch>,
    /// 画面出现在屏幕上的时间
    pub at: Instant,
}

pub struct Pixels(Vec<u8>);

impl Pixels {
    /// 认砖用的 RGBA
    pub fn rgba(&self) -> Vec<u8> {
        self.0.chunks_exact(4).flat_map(|p| [p[2], p[1], p[0], 255]).collect()
    }
}

/// 有新画面 / 画面没更新 / 取不到
pub enum Got {
    New(Shot),
    Same,
    Fail,
}

const BGR: [u32; 3] = [29, 150, 77];

/// 切出鼠标（游戏画面里的像素位置）附近那一小块
fn cut(px: &[u8], stride: usize, w: usize, h: usize, s: f64, mouse: Option<(f64, f64)>) -> Option<Patch> {
    mouse.and_then(|p| Patch::cut(px, stride, w, h, [2, 1, 0], s, (p.0 * s, p.1 * s)))
}

#[derive(Default)]
pub struct Grabber {
    #[cfg(windows)]
    win: Option<wgc::Window>,
    #[cfg(windows)]
    failed: Option<(isize, Instant)>,
}

impl Grabber {
    /// 取最新一帧。full：连原画面一起留着（同时保证一定给一帧）；mouse：顺便留下鼠标附近的彩色画面
    pub fn next(&mut self, hwnd: Option<isize>, rect: ScreenRect, full: bool, mouse: Option<(f64, f64)>) -> Got {
        #[cfg(windows)]
        if let Some(h) = hwnd.filter(|_| supported()) {
            if self.win.as_ref().is_some_and(|w| w.hwnd != h || w.dead()) {
                self.win = None;
            }
            let wait = self.failed.is_some_and(|f| f.0 == h && f.1.elapsed() < Duration::from_secs(5));
            if self.win.is_none() && !wait {
                match wgc::Window::open(h) {
                    Ok(w) => self.win = Some(w),
                    Err(_) => self.failed = Some((h, Instant::now())),
                }
            }
            if let Some(w) = self.win.as_mut() {
                match w.next(rect, full, mouse) {
                    Ok(Some(s)) => return Got::New(s),
                    Ok(None) => return Got::Same,
                    Err(_) => {
                        self.win = None;
                        self.failed = Some((h, Instant::now()));
                    }
                }
            }
        }
        #[cfg(not(windows))]
        let _ = hwnd;
        screen(rect, mouse).map_or(Got::Fail, Got::New)
    }
    /// 不看的时候关掉，不占显卡
    pub fn close(&mut self) {
        #[cfg(windows)]
        {
            self.win = None;
        }
    }
    /// 现在是不是只抓着游戏窗口
    pub fn solo(&self) -> bool {
        #[cfg(windows)]
        return self.win.is_some();
        #[cfg(not(windows))]
        false
    }
}

fn screen(rect: ScreenRect, mouse: Option<(f64, f64)>) -> Option<Shot> {
    let at = Instant::now();
    let px = capture::capture_region_bgra(rect).ok()?;
    let (w, h) = (rect.width as usize, rect.height as usize);
    let (g, s) = Gray::from_pixels(&px, w * 4, w, h, WORK_H, BGR);
    let near = cut(&px, w * 4, w, h, s, mouse);
    Some(Shot { px: Some(Arc::new(Pixels(px))), w, h, g, s, near, at })
}

#[cfg(windows)]
pub use wgc::supported;
#[cfg(not(windows))]
pub fn supported() -> bool {
    false
}

#[cfg(windows)]
mod wgc {
    use super::*;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Condvar, Mutex, OnceLock};
    use windows::core::{h, Interface, Result};
    use windows::Foundation::Metadata::ApiInformation;
    use windows::Foundation::TypedEventHandler;
    use windows::Graphics::Capture::{Direct3D11CaptureFrame, Direct3D11CaptureFramePool, GraphicsCaptureItem, GraphicsCaptureSession};
    use windows::Graphics::DirectX::Direct3D11::IDirect3DDevice;
    use windows::Graphics::DirectX::DirectXPixelFormat;
    use windows::Graphics::SizeInt32;
    use windows::Win32::Foundation::{E_FAIL, HMODULE, HWND, POINT, RECT};
    use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_HARDWARE;
    use windows::Win32::Graphics::Direct3D11::*;
    use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_EXTENDED_FRAME_BOUNDS};
    use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SAMPLE_DESC};
    use windows::Win32::Graphics::Dxgi::IDXGIDevice;
    use windows::Win32::Graphics::Gdi::ClientToScreen;
    use windows::Win32::System::Performance::{QueryPerformanceCounter, QueryPerformanceFrequency};
    use windows::Win32::System::WinRT::Direct3D11::{CreateDirect3D11DeviceFromDXGIDevice, IDirect3DDxgiInterfaceAccess};
    use windows::Win32::System::WinRT::Graphics::Capture::IGraphicsCaptureItemInterop;
    use windows::Win32::System::WinRT::{RoInitialize, RO_INIT_MULTITHREADED};

    /// 能抓单个窗口，而且能去掉系统画的黄框（Windows 11）；不然宁可用老办法
    pub fn supported() -> bool {
        static OK: OnceLock<bool> = OnceLock::new();
        *OK.get_or_init(|| {
            std::thread::spawn(|| {
                let _ = unsafe { RoInitialize(RO_INIT_MULTITHREADED) };
                std::env::var("PP_NO_WGC").is_err()
                    && GraphicsCaptureSession::IsSupported().unwrap_or(false)
                    && ApiInformation::IsPropertyPresent(h!("Windows.Graphics.Capture.GraphicsCaptureSession"), h!("IsBorderRequired")).unwrap_or(false)
            })
            .join()
            .unwrap_or(false)
        })
    }

    pub struct Window {
        pub hwnd: isize,
        dev: ID3D11Device,
        ctx: ID3D11DeviceContext,
        rt: IDirect3DDevice,
        item: GraphicsCaptureItem,
        pool: Direct3D11CaptureFramePool,
        session: GraphicsCaptureSession,
        size: SizeInt32,
        copy: Option<(ID3D11Texture2D, u32, u32)>,
        bell: Arc<(Mutex<bool>, Condvar)>,
        gone: Arc<AtomicBool>,
        /// 画面没更新时，重复用上一帧
        have: bool,
        last_at: Instant,
        freq: f64,
    }

    impl Drop for Window {
        fn drop(&mut self) {
            let _ = self.session.Close();
            let _ = self.pool.Close();
        }
    }

    impl Window {
        pub fn open(hwnd: isize) -> Result<Window> {
            unsafe {
                let _ = RoInitialize(RO_INIT_MULTITHREADED);
                let (mut dev, mut ctx) = (None, None);
                D3D11CreateDevice(None, D3D_DRIVER_TYPE_HARDWARE, HMODULE::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT, None, D3D11_SDK_VERSION, Some(&mut dev), None, Some(&mut ctx))?;
                let (dev, ctx) = (dev.ok_or(E_FAIL)?, ctx.ok_or(E_FAIL)?);
                let rt: IDirect3DDevice = CreateDirect3D11DeviceFromDXGIDevice(&dev.cast::<IDXGIDevice>()?)?.cast()?;
                let make: IGraphicsCaptureItemInterop = windows::core::factory::<GraphicsCaptureItem, IGraphicsCaptureItemInterop>()?;
                let item: GraphicsCaptureItem = make.CreateForWindow(HWND(hwnd as _))?;
                let size = item.Size()?;
                let pool = Direct3D11CaptureFramePool::CreateFreeThreaded(&rt, DirectXPixelFormat::B8G8R8A8UIntNormalized, 2, size)?;
                let session = pool.CreateCaptureSession(&item)?;
                session.SetIsBorderRequired(false)?;
                let _ = session.SetIsCursorCaptureEnabled(false);
                let bell = Arc::new((Mutex::new(false), Condvar::new()));
                let b = bell.clone();
                pool.FrameArrived(&TypedEventHandler::new(move |_, _| {
                    if let Ok(mut g) = b.0.lock() {
                        *g = true;
                    }
                    b.1.notify_one();
                    Ok(())
                }))?;
                let gone = Arc::new(AtomicBool::new(false));
                let g = gone.clone();
                item.Closed(&TypedEventHandler::new(move |_, _| {
                    g.store(true, Ordering::Relaxed);
                    Ok(())
                }))?;
                session.StartCapture()?;
                let mut f = 0i64;
                QueryPerformanceFrequency(&mut f)?;
                Ok(Window { hwnd, dev, ctx, rt, item, pool, session, size, copy: None, bell, gone, have: false, last_at: Instant::now(), freq: f as f64 })
            }
        }
        pub fn dead(&self) -> bool {
            self.gone.load(Ordering::Relaxed)
        }

        /// 等到下一帧（最多几十毫秒）；画面没动静时返回 None，要求 full 时用上一帧
        pub fn next(&mut self, rect: ScreenRect, full: bool, mouse: Option<(f64, f64)>) -> Result<Option<Shot>> {
            let mut frame = self.newest();
            if frame.is_none() {
                let limit = Duration::from_millis(if self.have { 40 } else { 400 });
                if let Ok(g) = self.bell.0.lock() {
                    if !*g {
                        let _ = self.bell.1.wait_timeout(g, limit);
                    }
                }
                frame = self.newest();
            }
            match frame {
                Some(f) => self.keep(&f)?,
                None if !self.have => return Err(E_FAIL.into()),
                None if !full => return Ok(None),
                None => {}
            }
            self.read(rect, full, mouse)
        }

        fn newest(&mut self) -> Option<Direct3D11CaptureFrame> {
            if let Ok(mut g) = self.bell.0.lock() {
                *g = false;
            }
            let mut last = None;
            while let Ok(f) = self.pool.TryGetNextFrame() {
                last = Some(f);
            }
            last
        }

        /// 把这一帧拷到能读的地方
        fn keep(&mut self, f: &Direct3D11CaptureFrame) -> Result<()> {
            unsafe {
                let tex: ID3D11Texture2D = f.Surface()?.cast::<IDirect3DDxgiInterfaceAccess>()?.GetInterface()?;
                let mut d = D3D11_TEXTURE2D_DESC::default();
                tex.GetDesc(&mut d);
                if self.copy.as_ref().is_none_or(|c| (c.1, c.2) != (d.Width, d.Height)) {
                    let mut t = None;
                    let want = D3D11_TEXTURE2D_DESC {
                        Width: d.Width,
                        Height: d.Height,
                        MipLevels: 1,
                        ArraySize: 1,
                        Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                        Usage: D3D11_USAGE_STAGING,
                        BindFlags: 0,
                        CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32,
                        MiscFlags: 0,
                    };
                    self.dev.CreateTexture2D(&want, None, Some(&mut t))?;
                    self.copy = Some((t.ok_or(E_FAIL)?, d.Width, d.Height));
                }
                let Some(c) = &self.copy else { return Err(E_FAIL.into()) };
                self.ctx.CopyResource(&c.0, &tex);
                // 这一帧是什么时候显示出来的
                let mut now = 0i64;
                QueryPerformanceCounter(&mut now)?;
                let ago = now as f64 / self.freq - f.SystemRelativeTime()?.Duration as f64 / 1e7;
                self.last_at = Instant::now().checked_sub(Duration::from_secs_f64(ago.clamp(0.0, 0.2))).unwrap_or_else(Instant::now);
                self.have = true;
                let size = f.ContentSize()?;
                if size != self.size && size.Width > 0 && size.Height > 0 {
                    self.size = size;
                    self.pool.Recreate(&self.rt, DirectXPixelFormat::B8G8R8A8UIntNormalized, 2, size)?;
                }
                let _ = &self.item;
                Ok(())
            }
        }

        fn read(&self, rect: ScreenRect, full: bool, mouse: Option<(f64, f64)>) -> Result<Option<Shot>> {
            let Some((tex, tw, th)) = &self.copy else { return Ok(None) };
            let (w, h) = (rect.width as usize, rect.height as usize);
            unsafe {
                // 带标题栏的窗口：只要里面的游戏画面
                let (mut b, mut o) = (RECT::default(), POINT::default());
                let win = HWND(self.hwnd as _);
                DwmGetWindowAttribute(win, DWMWA_EXTENDED_FRAME_BOUNDS, &mut b as *mut _ as *mut _, std::mem::size_of::<RECT>() as u32)?;
                let _ = ClientToScreen(win, &mut o);
                let (x, y) = ((o.x - b.left).max(0) as usize, (o.y - b.top).max(0) as usize);
                if w == 0 || h == 0 || x + w > *tw as usize || y + h > *th as usize {
                    // 正在改大小，等下一帧
                    return Ok(None);
                }
                let mut m = D3D11_MAPPED_SUBRESOURCE::default();
                self.ctx.Map(tex, 0, D3D11_MAP_READ, 0, Some(&mut m))?;
                let stride = m.RowPitch as usize;
                let all = std::slice::from_raw_parts(m.pData as *const u8, stride * *th as usize);
                let px = &all[y * stride + x * 4..];
                let (g, s) = Gray::from_pixels(px, stride, w, h, WORK_H, BGR);
                let near = cut(px, stride, w, h, s, mouse);
                let keep = full.then(|| {
                    let mut v = Vec::with_capacity(w * h * 4);
                    for r in 0..h {
                        v.extend_from_slice(&px[r * stride..r * stride + w * 4]);
                    }
                    Arc::new(Pixels(v))
                });
                self.ctx.Unmap(tex, 0);
                Ok(Some(Shot { px: keep, w, h, g, s, near, at: self.last_at }))
            }
        }
    }
}
