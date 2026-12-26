// 软件内更新：看看网站上有没有新版；用户点了才下载，核对无误后换掉自己，再重新打开。
// 只向自己的网站取两个文件（版本号、软件本身），不发送任何内容。

use crate::{save_now, AppHandle};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::Emitter;

const SITE: &str = "https://xbgd.shadowcary.com";
const EXE: &str = "PetitPlanet-TileArt.exe";
const HERE: &str = env!("CARGO_PKG_VERSION");
/// 比这还大就不对劲
const MOST: usize = 80 << 20;
/// 新版启动时带着它，后面跟旧版的进程号
const AFTER: &str = "--after-update";

static BUSY: AtomicBool = AtomicBool::new(false);

/// 网站部署时生成的 version.json
#[derive(Deserialize, Clone)]
struct Latest {
    version: String,
    sha256: String,
    size: usize,
    #[serde(default)]
    notes: Vec<String>,
}

#[derive(Serialize)]
pub struct News {
    here: &'static str,
    /// 有新版才有
    version: Option<String>,
    size: usize,
    notes: Vec<String>,
}

fn site() -> String {
    // 测试时换成本机的假网站，别的地址一概不认
    std::env::var("PP_UPDATE_SITE").ok().filter(|s| s.starts_with("http://127.0.0.1:")).unwrap_or_else(|| SITE.into())
}

fn stamp() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// 「1.10.0」比「1.9.3」新；写得不对的当成不新
fn newer(a: &str, b: &str) -> bool {
    let p = |s: &str| -> Option<Vec<u32>> { s.trim_start_matches('v').split('.').map(|n| n.parse().ok()).collect::<Option<Vec<_>>>().filter(|v| v.len() == 3) };
    matches!((p(a), p(b)), (Some(a), Some(b)) if a > b)
}

fn latest() -> Result<Latest, String> {
    let b = http::get(&format!("{}/version.json?t={}", site(), stamp()), 64 << 10, |_| {})?;
    serde_json::from_slice(&b).map_err(|_| "网站上的版本信息看不懂".into())
}

#[tauri::command(async)]
pub fn check_update() -> Result<News, String> {
    let l = latest()?;
    let new = newer(&l.version, HERE);
    Ok(News { here: HERE, version: new.then_some(l.version), size: l.size, notes: if new { l.notes } else { Vec::new() } })
}

#[tauri::command(async)]
pub fn install_update(app: AppHandle) -> Result<(), String> {
    if BUSY.swap(true, Ordering::SeqCst) {
        return Err("正在更新了".into());
    }
    let r = install(&app);
    BUSY.store(false, Ordering::SeqCst);
    r
}

fn beside(exe: &Path, tail: &str) -> PathBuf {
    let mut n = exe.file_name().unwrap_or_default().to_os_string();
    n.push(tail);
    exe.with_file_name(n)
}

/// 下载来的和网站说的是不是同一个
fn sound(b: &[u8], l: &Latest) -> bool {
    let sum: String = Sha256::digest(b).iter().map(|x| format!("{x:02x}")).collect();
    b.starts_with(b"MZ") && b.len() == l.size && sum.eq_ignore_ascii_case(&l.sha256)
}

/// 正在运行的程序不能覆盖，但能改名：先挪开旧的，再放上新的；放不上就把旧的挪回来
fn swap(exe: &Path, body: &[u8]) -> Result<(), String> {
    let (new, old) = (beside(exe, ".new"), beside(exe, ".old"));
    let no = |e: std::io::Error| format!("软件所在的文件夹写不进去（{e}）");
    std::fs::write(&new, body).map_err(|e| {
        let _ = std::fs::remove_file(&new);
        no(e)
    })?;
    let _ = std::fs::remove_file(&old);
    let r = std::fs::rename(exe, &old).and_then(|_| {
        std::fs::rename(&new, exe).inspect_err(|_| {
            let _ = std::fs::rename(&old, exe);
        })
    });
    r.map_err(|e| {
        let _ = std::fs::remove_file(&new);
        no(e)
    })
}

fn install(app: &AppHandle) -> Result<(), String> {
    let l = latest()?;
    if !newer(&l.version, HERE) {
        return Err("已经是最新版了".into());
    }
    let mut told = 0;
    let body = http::get(&format!("{}/{EXE}?v={}", site(), l.version), MOST, |n| {
        let p = (n * 100 / l.size.max(1)).min(100);
        if p != told && (p > told || n == 0) {
            told = p;
            let _ = app.emit("bp-update", p);
        }
    })?;
    if !sound(&body, &l) {
        return Err("下载的文件不完整，没有换".into());
    }
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    save_now(app);
    swap(&exe, &body)?;
    if let Err(e) = std::process::Command::new(&exe).args([AFTER, &std::process::id().to_string()]).spawn() {
        let _ = std::fs::remove_file(&exe);
        let _ = std::fs::rename(beside(&exe, ".old"), &exe);
        return Err(format!("新版打不开，已换回原来的（{e}）"));
    }
    app.exit(0);
    Ok(())
}

/// 刚更新完打开的：等旧版退干净，再删掉它
pub fn tidy() {
    let a: Vec<String> = std::env::args().collect();
    let Some(pid) = a.iter().position(|x| x == AFTER).and_then(|i| a.get(i + 1)?.parse::<u32>().ok()) else { return };
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::Foundation::CloseHandle;
        use windows_sys::Win32::System::Threading::{OpenProcess, WaitForSingleObject, PROCESS_SYNCHRONIZE};
        let h = OpenProcess(PROCESS_SYNCHRONIZE, 0, pid);
        if !h.is_null() {
            WaitForSingleObject(h, 15_000);
            CloseHandle(h);
        }
    }
    let _ = pid;
    if let Ok(exe) = std::env::current_exe() {
        let _ = std::fs::remove_file(beside(&exe, ".old"));
    }
}

#[cfg(windows)]
mod http {
    use std::ffi::c_void;
    use std::ptr::{null, null_mut};
    use std::time::Duration;
    use windows_sys::Win32::Networking::WinHttp::*;

    struct H(*mut c_void);
    impl H {
        fn new(p: *mut c_void) -> Result<H, String> {
            if p.is_null() { Err(oops()) } else { Ok(H(p)) }
        }
    }
    impl Drop for H {
        fn drop(&mut self) {
            unsafe { WinHttpCloseHandle(self.0) };
        }
    }
    fn oops() -> String {
        format!("连不上网站（{}）", std::io::Error::last_os_error().raw_os_error().unwrap_or(0))
    }
    fn ok(r: i32) -> Result<(), String> {
        if r == 0 { Err(oops()) } else { Ok(()) }
    }
    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain([0]).collect()
    }

    enum FetchErr {
        Retry(String),
        Fatal(String),
    }

    fn once(tls: bool, host: &str, port: u16, path: &str, most: usize, on: &mut impl FnMut(usize)) -> Result<Vec<u8>, FetchErr> {
        unsafe {
            let s = H::new(WinHttpOpen(wide("PetitPlanet-TileArt").as_ptr(), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, null(), null(), 0)).map_err(FetchErr::Retry)?;
            ok(WinHttpSetTimeouts(s.0, 8_000, 10_000, 10_000, 30_000)).map_err(FetchErr::Retry)?;
            let c = H::new(WinHttpConnect(s.0, wide(host).as_ptr(), port, 0)).map_err(FetchErr::Retry)?;
            let flags = (if tls { WINHTTP_FLAG_SECURE } else { 0 }) | WINHTTP_FLAG_REFRESH;
            let r = H::new(WinHttpOpenRequest(c.0, wide("GET").as_ptr(), wide(&format!("/{path}")).as_ptr(), null(), null(), null(), flags)).map_err(FetchErr::Retry)?;
            ok(WinHttpSendRequest(r.0, null(), 0, null(), 0, 0, 0)).map_err(FetchErr::Retry)?;
            ok(WinHttpReceiveResponse(r.0, null_mut())).map_err(FetchErr::Retry)?;
            let (mut code, mut n) = (0u32, 4u32);
            ok(WinHttpQueryHeaders(r.0, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, null(), (&mut code as *mut u32).cast(), &mut n, null_mut())).map_err(FetchErr::Retry)?;
            if code != 200 {
                let msg = format!("网站没给文件（{code}）");
                return Err(if code >= 500 || code == 429 { FetchErr::Retry(msg) } else { FetchErr::Fatal(msg) });
            }
            let mut out = Vec::new();
            let mut buf = vec![0u8; 64 << 10];
            loop {
                let mut got = 0u32;
                ok(WinHttpReadData(r.0, buf.as_mut_ptr().cast(), buf.len() as u32, &mut got)).map_err(FetchErr::Retry)?;
                if got == 0 {
                    return Ok(out);
                }
                out.extend_from_slice(&buf[..got as usize]);
                if out.len() > most {
                    return Err(FetchErr::Fatal("文件大得不对劲".into()));
                }
                on(out.len());
            }
        }
    }

    /// 取一个文件，边取边报取了多少。跟着系统的代理设置走；偶发网络波动自动重试两次
    pub fn get(url: &str, most: usize, mut on: impl FnMut(usize)) -> Result<Vec<u8>, String> {
        let (tls, rest) = match url.split_once("://") {
            Some(("https", r)) => (true, r),
            Some(("http", r)) => (false, r),
            _ => return Err("网址不对".into()),
        };
        let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
        let (host, port) = match host.split_once(':') {
            Some((h, p)) => (h, p.parse().map_err(|_| "网址不对")?),
            None => (host, if tls { 443 } else { 80 }),
        };
        let mut last = String::new();
        for attempt in 0..3 {
            if attempt > 0 {
                on(0);
                std::thread::sleep(Duration::from_millis(600 * attempt as u64));
            }
            match once(tls, host, port, path, most, &mut on) {
                Ok(b) => return Ok(b),
                Err(FetchErr::Fatal(e)) => return Err(e),
                Err(FetchErr::Retry(e)) => last = e,
            }
        }
        Err(last)
    }
}
#[cfg(not(windows))]
mod http {
    pub fn get(_: &str, _: usize, _: impl FnMut(usize)) -> Result<Vec<u8>, String> {
        Err("只有 Windows 能更新".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_what_is_newer() {
        assert!(newer("1.10.0", "1.9.3") && newer("v2.0.0", "1.9.9") && newer("1.5.1", "1.5.0"));
        for (a, b) in [("1.5.0", "1.5.0"), ("1.4.9", "1.5.0"), ("", "1.0.0"), ("1.5", "1.0.0"), ("1.x.0", "1.0.0")] {
            assert!(!newer(a, b), "{a} {b}");
        }
    }

    #[test]
    fn parses_latest_with_or_without_notes() {
        let old: Latest = serde_json::from_str(r#"{"version":"1.5.0","sha256":"ab","size":10}"#).unwrap();
        assert!(old.notes.is_empty());
        let with: Latest = serde_json::from_str(r#"{"version":"1.5.1","sha256":"ab","size":10,"notes":["修好更新缓存","更省内存"]}"#).unwrap();
        assert_eq!(with.notes, vec!["修好更新缓存", "更省内存"]);
    }

    #[test]
    fn only_the_right_file() {
        let b = b"MZ hello".to_vec();
        let l = Latest { version: "9.0.0".into(), sha256: Sha256::digest(&b).iter().map(|x| format!("{x:02X}")).collect(), size: b.len(), notes: vec![] };
        assert!(sound(&b, &l));
        assert!(!sound(b"MZ hellO", &l) && !sound(b"MZ hell", &l));
        let web = b"<html>".to_vec();
        assert!(!sound(&web, &Latest { sha256: Sha256::digest(&web).iter().map(|x| format!("{x:02x}")).collect(), size: 6, version: "9.0.0".into(), notes: vec![] }));
    }

    #[test]
    fn swaps_and_keeps_the_old_one() {
        let d = std::env::temp_dir().join(format!("pp_swap_{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let exe = d.join("地砖画 (1).exe");
        std::fs::write(&exe, "旧").unwrap();
        swap(&exe, "新".as_bytes()).unwrap();
        assert_eq!(std::fs::read_to_string(&exe).unwrap(), "新");
        assert_eq!(std::fs::read_to_string(beside(&exe, ".old")).unwrap(), "旧");
        assert!(!beside(&exe, ".new").exists());
        // 文件不在了换不成：要说出来，也不留下半截
        std::fs::remove_file(&exe).unwrap();
        assert!(swap(&exe, b"x").is_err() && !beside(&exe, ".new").exists());
        std::fs::remove_dir_all(&d).unwrap();
    }
}
