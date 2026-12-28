//! 桌面蓝图：在游戏画面上方叠一层半透明的蓝图。
//!
//! 全程只看屏幕：截取游戏画面 → 认出地面格子 → 跟着镜头走 → 逐格看铺得对不对。
//! 不读游戏内存、不注入、不模拟操作。

mod capture;
mod grab;
mod update;
mod worker;

use blueprint_core::geom::{FOCAL, H3};
use blueprint_core::locate::turn;
use blueprint_core::follow::Follower;
use blueprint_core::terrain::{self, Relief};
use blueprint_core::verify::{Checker, Light, Memory, CORRECT};
use blueprint_core::Blueprint;
use capture::ScreenRect;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tauri::menu::MenuBuilder;
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::window::Color;
use tauri::{AppHandle, Emitter, LogicalPosition, Manager, PhysicalPosition, PhysicalSize, State, WebviewUrl, WebviewWindow, WebviewWindowBuilder};
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};

/// 建造模式镜头拉到最远时，一格约占画面高度的 5.76%（实测 64.8 / 1125）
/// 控制条展开时大约多宽，摆在正中间要用
const DOCK: f64 = 470.0;
const FAR_TILE: f64 = 0.0576;
/// 认不出格子时该怎么做
/// 怎么让它认出格子
pub(crate) fn how(terrain: bool) -> &'static str {
    if terrain {
        "选「山体」工具（画笔 1 格），把鼠标放到平地上停一下，就会自动贴上。"
    } else {
        "选好地砖（画笔 1 格），把鼠标放到要铺的空地上停一下，出现绿框就会自动贴上。"
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct View {
    /// "place" 摆位置（鼠标归蓝图） | "build" 铺砖（鼠标穿透给游戏）
    pub mode: String,
    pub visible: bool,
    pub opacity: f32,
    /// "all" | "color" | "row"
    pub filter: String,
    pub row: usize,
    pub color: i32,
    pub show_codes: bool,
    pub verify: bool,
    /// 跟着镜头走。关掉就是「固定」：蓝图钉在屏幕上，镜头怎么动它都不动
    pub follow: bool,
    /// 对错判断的宽松程度，1 为标准
    pub loose: f32,
    pub slice_on: bool,
    pub slice_start: usize,
    pub slice_size: usize,
    /// 左右方向的分块：从第几列开始、每块几列
    pub slice_col: usize,
    pub slice_w: usize,
    /// 让录屏、截图能拍到蓝图；这时看不到干净的游戏画面，跟随和对错检查会停
    pub recordable: bool,
    /// 能不能只抓游戏窗口。能的话，录屏拍得到蓝图时也照样跟镜头、查对错
    pub solo: bool,
    pub legend: bool,
    /// 已经贴住游戏的格子
    pub snapped: bool,
    /// 正在找格子。这时鼠标归游戏，游戏才会在鼠标那里画出方框
    pub looking: bool,
    /// 改地形，不是铺砖
    pub terrain: bool,
    /// 地形格和刚才贴住的格子错开半格（用地砖画笔贴的就是这样；用山体工具贴的不用错开）
    pub half: bool,
    /// 改地形时看哪一步："all" 或 "up3"（垫到第 3 层）、"down2"、"fill"、"pour"、"obj:road" 等
    pub part: String,
    /// 物品蓝图清单里只高亮某一种 catalogId；空字符串表示全部显示
    pub item_pick: String,
    /// 快捷键用单独的 F7～F10；平时是 Ctrl+F7～F10，不容易和别的软件撞
    pub plain_hotkeys: bool,
}

impl Default for View {
    fn default() -> Self {
        let solo = grab::supported();
        View {
            mode: "place".into(),
            visible: true,
            opacity: 0.62,
            filter: "all".into(),
            row: 0,
            color: 0,
            show_codes: true,
            verify: true,
            follow: true,
            loose: 1.0,
            slice_on: false,
            slice_start: 0,
            slice_size: 12,
            slice_col: 0,
            slice_w: 26,
            recordable: solo,
            solo,
            legend: true,
            snapped: false,
            looking: false,
            terrain: false,
            half: false,
            part: "all".into(),
            item_pick: String::new(),
            plain_hotkeys: false,
        }
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Patch {
    mode: Option<String>,
    visible: Option<bool>,
    opacity: Option<f32>,
    filter: Option<String>,
    row: Option<usize>,
    color: Option<i32>,
    show_codes: Option<bool>,
    verify: Option<bool>,
    follow: Option<bool>,
    loose: Option<f32>,
    slice_on: Option<bool>,
    slice_start: Option<usize>,
    slice_size: Option<usize>,
    slice_col: Option<usize>,
    slice_w: Option<usize>,
    recordable: Option<bool>,
    legend: Option<bool>,
    half: Option<bool>,
    part: Option<String>,
    item_pick: Option<String>,
    plain_hotkeys: Option<bool>,
    /// 蓝图贴着的那块地是第几层
    base: Option<i32>,
}

/// 铺砖进度，给界面用
#[derive(Debug, Clone, Default, Serialize)]
pub struct Progress {
    pub statuses: Vec<u8>,
    pub detected: Vec<i32>,
    pub other: Vec<Option<String>>,
    pub total: usize,
    pub correct: usize,
    pub wrong: usize,
    pub unsure: usize,
    /// 每种砖还差几块
    pub left: Vec<usize>,
    /// 改地形时，每格现在第几层
    pub ground: Option<String>,
    /// 谷地工坊物品蓝图里，每个物品是否已摆好
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub item_done: Vec<bool>,
    /// 地砖画里按 F6 手动标对锁定的格子
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub locked: Vec<bool>,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct Pose {
    /// 蓝图格子 -> 蓝图层页面坐标（CSS 像素）
    pub m: Option<[f64; 9]>,
    /// ok | lost（跟丢了）| moved（蓝图固定着，镜头不在原来的角度）| paused（游戏被挡住了）
    pub st: &'static str,
    pub rev: u64,
    /// 画面中心和焦距（CSS 像素）。有了它才能算出高处的东西画在哪
    pub eye: [f64; 3],
    /// 蓝图贴着的那块地是第几层
    pub base: i32,
    /// 别的窗口盖住的地方：左、上、宽、高（CSS 像素）。那里不画蓝图
    pub holes: Vec<[f64; 4]>,
    /// 当前累计微调偏转角度（度，范围 (-180, 180]）
    #[serde(default)]
    pub fine_deg: f64,
    /// 是否有可撤销的微调记录
    #[serde(default)]
    pub can_undo: bool,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct Msg {
    pub text: String,
    /// info | ok | warn
    pub kind: &'static str,
}

#[derive(Serialize)]
struct Snapshot {
    blueprint: Option<Arc<Blueprint>>,
    view: View,
    pose: Pose,
    progress: Progress,
    msg: Msg,
}

#[derive(Clone, Copy)]
pub(crate) struct Place {
    pub ov_pos: PhysicalPosition<i32>,
    pub ov_size: PhysicalSize<u32>,
    pub scale: f64,
    pub game: ScreenRect,
    pub hwnd: Option<isize>,
}

impl Default for Place {
    fn default() -> Self {
        Place {
            ov_pos: PhysicalPosition::new(0, 0),
            ov_size: PhysicalSize::new(1920, 1040),
            scale: 1.0,
            game: ScreenRect { x: 0, y: 0, width: 1920, height: 1040 },
            hwnd: None,
        }
    }
}

#[derive(Default)]
pub(crate) struct Core {
    pub open: bool,
    pub bp: Option<Arc<Blueprint>>,
    pub checker: Option<Arc<Checker>>,
    pub view: View,
    /// 蓝图格子 -> 游戏画面物理像素
    pub h: Option<H3>,
    /// 蓝图固定着的时候，它在游戏里真正的位置（镜头动到哪都跟着算）
    pub live: Option<H3>,
    pub rev: u64,
    /// 蓝图被挪过几次；后台算完发现变了就作废重来
    pub edits: u64,
    pub place: Place,
    pub light: Light,
    pub mem: Memory,
    pub st: &'static str,
    pub msg: Msg,
    /// 交给后台线程做的事
    pub want_snap: Option<std::time::Instant>,
    /// 没认出来还能自动再试几次：窗口切换动画、提示弹窗挡一下很常见
    pub snap_tries: u8,
    /// 四个角或微调是用户自己对的，别乱改
    pub by_hand: bool,
    pub want_anchor: bool,
    /// 铺好的砖大片对不上了，重新认一次位置
    pub want_rescue: bool,
    /// 蓝图被手动挪过：下次检查如果大片对不上，就当是换了地方
    pub moved: bool,
    pub dirty: bool,
    pub hotkey_note: String,
    /// 盖在游戏上面的别的窗口，和鼠标是不是正指着它们
    pub holes: Vec<ScreenRect>,
    pub hole: bool,
    /// 蓝图层页面里 1 个 CSS 像素是几个屏幕像素。系统把文字调大时，和显示器缩放不一样
    pub css: Option<f64>,
    /// 铺好的砖和蓝图大片对不上，连着多少次了
    pub odd: u32,
    /// 改地形：每格现在第几层，边改边更新
    pub ground: Arc<Vec<u8>>,
    pub ground_rev: u64,
    /// 谷地工坊物品蓝图：每个物品是否已摆好
    pub item_done: Vec<bool>,
    pub base: i32,
    /// 贴合时看的是哪里（蓝图格子坐标）
    pub spot: Option<(f64, f64)>,
    /// 贴合那一刻的地面；后来就算把那格垫高了，贴着的那层也没变
    pub spot_land: Arc<Vec<u8>>,
    /// 当前累计微调偏转角度（度）
    pub fine_deg: f64,
    /// 微调撤销栈：(变换矩阵, 累计偏转角度)
    pub pose_undo: Vec<(H3, f64)>,
}

/// 加锁顺序固定：先 tracker 后 core，避免互相等
#[derive(Default)]
pub(crate) struct App {
    pub tracker: Mutex<Follower>,
    pub core: Mutex<Core>,
    /// 小窗展开时为了不伸出屏幕挪过：原来放在哪、挪到了哪
    nudge: Mutex<HashMap<String, (Spot, Spot)>>,
}

type Spot = (i32, i32);

impl Core {
    pub fn rows(&self) -> (usize, usize) {
        let Some(bp) = &self.bp else { return (0, 0) };
        if !self.view.slice_on {
            return (0, bp.h);
        }
        let r0 = self.view.slice_start.min(bp.h.saturating_sub(1));
        (r0, (r0 + self.view.slice_size.max(4)).min(bp.h))
    }
    /// 当前这一块的列范围；只比一块宽一点点就不切，免得多出一条窄边
    pub fn cols(&self) -> (usize, usize) {
        let Some(bp) = &self.bp else { return (0, 0) };
        let n = self.view.slice_w.max(4);
        if !self.view.slice_on || bp.w <= n + 2 {
            return (0, bp.w);
        }
        let c0 = self.view.slice_col.min(bp.w - 1);
        (c0, (c0 + n).min(bp.w))
    }
    /// 整张蓝图的范围（格）
    pub fn whole(&self) -> (f64, f64, f64, f64) {
        self.bp.as_ref().map_or((0.0, 0.0, 1.0, 1.0), |b| (0.0, 0.0, b.w as f64, b.h as f64))
    }
    /// 当前这一块：左、上、右、下（格）
    pub fn area(&self) -> (f64, f64, f64, f64) {
        let (r, c) = (self.rows(), self.cols());
        (c.0 as f64, r.0 as f64, c.1 as f64, r.1 as f64)
    }
    /// 游戏画面像素 -> 蓝图层页面坐标
    pub fn to_css(&self) -> H3 {
        let (p, k) = (&self.place, self.scale());
        H3::scale(1.0 / k, 1.0 / k).mul(&H3::translate((p.game.x - p.ov_pos.x) as f64, (p.game.y - p.ov_pos.y) as f64))
    }
    pub fn scale(&self) -> f64 {
        self.css.unwrap_or(self.place.scale)
    }
    pub fn pose(&self) -> Pose {
        let (p, g, k) = (&self.place, &self.place.game, self.scale());
        let holes = self.holes.iter().map(|r| [(r.x - p.ov_pos.x) as f64 / k, (r.y - p.ov_pos.y) as f64 / k, r.width as f64 / k, r.height as f64 / k]).collect();
        let eye = [((g.x - p.ov_pos.x) as f64 + g.width as f64 * 0.5) / k, ((g.y - p.ov_pos.y) as f64 + g.height as f64 * 0.5) / k, FOCAL * g.height as f64 / k];
        Pose {
            m: self.h.map(|h| self.to_css().mul(&h).normalized().0),
            st: if self.st.is_empty() { "ok" } else { self.st },
            rev: self.rev,
            eye,
            base: self.base,
            holes,
            fine_deg: self.fine_deg,
            can_undo: !self.pose_undo.is_empty(),
        }
    }
    pub fn push_undo(&mut self) {
        if let Some(h) = self.h {
            self.pose_undo.push((h, self.fine_deg));
            if self.pose_undo.len() > 24 {
                self.pose_undo.remove(0);
            }
        }
    }
    pub fn land(&self) -> Option<&terrain::Terrain> {
        self.bp.as_ref()?.terrain.as_ref()
    }
    /// 蓝图格子 -> 贴住的那套格子，要挪多少
    pub fn offset(&self) -> f64 {
        if self.view.terrain && self.view.half { 0.5 } else { 0.0 }
    }
    pub fn relief(&self) -> Option<Relief> {
        let bp = self.bp.as_ref().filter(|b| b.terrain.is_some())?;
        Some(Relief::new(bp.w, bp.h, self.ground.clone(), self.base))
    }
    /// 画面正中间是蓝图的哪里
    pub fn center(&self) -> Option<(f64, f64)> {
        let g = &self.place.game;
        self.h?.inv().map(|i| i.at(g.width as f64 * 0.5, g.height as f64 * 0.5))
    }
    /// 蓝图挪过以后，贴着的那块地换成了另一格，层数跟着变
    pub fn rebase(&mut self) {
        let Some(mut r) = self.relief() else { return };
        if let Some(bp) = self.bp.as_ref().filter(|b| self.spot.is_some() && self.spot_land.len() == b.cells.len()) {
            r = Relief::new(bp.w, bp.h, self.spot_land.clone(), self.base);
        }
        if let Some(q) = self.spot.or_else(|| self.center()) {
            self.base = r.at(q.0, q.1).unwrap_or(0);
        }
    }
    /// 蓝图在格子里挪动、旋转
    pub fn nudge(&mut self, tr: &mut Follower, m: &H3) {
        self.h = self.h.map(|h| h.mul(m));
        self.live = self.live.map(|h| h.mul(m));
        tr.shift(m);
        self.spot = self.spot.and_then(|q| Some(m.inv()?.at(q.0, q.1)));
        self.edits += 1;
        self.moved = true;
        self.rebase();
    }
    pub fn progress(&self) -> Progress {
        let Some(bp) = &self.bp else { return Progress::default() };
        if let Some(t) = &bp.terrain {
            let (tt, tc) = t.count(&self.ground);
            let it = t.items.len();
            let ic = self.item_done.iter().take(it).filter(|v| **v).count();
            return Progress {
                total: tt + it,
                correct: tc + ic,
                ground: String::from_utf8(self.ground.to_vec()).ok(),
                item_done: if it > 0 { self.item_done.clone() } else { Vec::new() },
                ..Default::default()
            };
        }
        let mut p = Progress { left: bp.palette.iter().map(|_| 0).collect(), ..Default::default() };
        let have = self.mem.status.len() == bp.cells.len();
        if have {
            p.statuses.clone_from(&self.mem.status);
            p.detected.clone_from(&self.mem.detected);
            p.other.clone_from(&self.mem.other);
            if self.mem.locked.len() == bp.cells.len() && self.mem.locked.iter().any(|v| *v) {
                p.locked.clone_from(&self.mem.locked);
            }
        }
        for (i, c) in bp.cells.iter().enumerate() {
            if *c < 0 {
                continue;
            }
            p.total += 1;
            let s = if have { self.mem.status[i] } else { 0 };
            match s {
                1 => p.correct += 1,
                2 => p.wrong += 1,
                4 => p.unsure += 1,
                _ => {}
            }
            if s != CORRECT {
                if let Some(l) = p.left.get_mut(*c as usize) {
                    *l += 1;
                }
            }
        }
        // 印花是另外贴的，不查对错，只报总数
        for (i, it) in bp.palette.iter().enumerate() {
            if it.kind == "print" {
                p.left[i] = it.count;
            }
        }
        p
    }
    pub fn put_ground(&mut self, cells: &[(usize, u8)]) {
        let mut g = (*self.ground).clone();
        for (i, v) in cells {
            if let Some(x) = g.get_mut(*i).filter(|_| terrain::valid(*v)) {
                *x = *v;
            }
        }
        self.ground = Arc::new(g);
        self.ground_rev += 1;
        self.dirty = true;
    }
    pub fn put_items(&mut self, items: &[(usize, bool)]) {
        for &(i, done) in items {
            if let Some(x) = self.item_done.get_mut(i) {
                *x = done;
            }
        }
        self.dirty = true;
    }
    pub fn say(&mut self, kind: &'static str, text: impl Into<String>) {
        self.msg = Msg { text: text.into(), kind };
    }
    /// 开始找格子：过 wait 毫秒先认真找几次，找不到就等鼠标停到空地上
    pub fn look(&mut self, wait: u64) {
        self.view.looking = true;
        self.by_hand = false;
        self.want_snap = Some(std::time::Instant::now() + std::time::Duration::from_millis(wait));
        self.snap_tries = 7;
    }
    /// 贴住了
    pub fn found(&mut self) {
        self.view.snapped = true;
        self.stop();
        self.by_hand = false;
        self.fine_deg = 0.0;
    }
    /// 不找了
    pub fn stop(&mut self) {
        self.view.looking = false;
        self.want_snap = None;
        self.snap_tries = 0;
    }
    fn snapshot(&self) -> Snapshot {
        Snapshot { blueprint: self.bp.clone(), view: self.view.clone(), pose: self.pose(), progress: self.progress(), msg: self.msg.clone() }
    }
}

pub(crate) fn emit_all(app: &AppHandle) {
    let s = app.state::<App>().core.lock().unwrap().snapshot();
    let _ = app.emit("bp-snapshot", &s);
}
pub(crate) fn emit_view(app: &AppHandle) {
    #[derive(Serialize, Clone)]
    struct V {
        view: View,
        pose: Pose,
        msg: Msg,
    }
    let v = {
        let st = app.state::<App>();
        let c = st.core.lock().unwrap();
        V { view: c.view.clone(), pose: c.pose(), msg: c.msg.clone() }
    };
    let _ = app.emit("bp-view", &v);
}

// ---------- 窗口 ----------

/// 找到游戏窗口（窗口化、无边框、多屏、各种缩放都行）；没开游戏时按当前屏幕算
pub(crate) fn find_place(app: &AppHandle) -> Place {
    let game = capture::find_game_window_rect();
    let mon = match &game {
        Some(g) => {
            let (cx, cy) = (g.rect.x + g.rect.width as i32 / 2, g.rect.y + g.rect.height as i32 / 2);
            app.available_monitors()
                .ok()
                .and_then(|l| {
                    l.into_iter().find(|m| {
                        let (p, s) = (m.position(), m.size());
                        cx >= p.x && cx < p.x + s.width as i32 && cy >= p.y && cy < p.y + s.height as i32
                    })
                })
                .or_else(|| app.primary_monitor().ok().flatten())
        }
        None => app.get_webview_window("main").and_then(|w| w.current_monitor().ok().flatten()).or_else(|| app.primary_monitor().ok().flatten()),
    };
    let mut p = Place::default();
    if let Some(m) = mon {
        let (wa, full) = (m.work_area(), m.size());
        // 比整屏矮 2 像素，避开 Windows 把全屏透明窗口画成黑底的毛病
        let full_game = game.as_ref().is_some_and(|g| g.rect.height + 4 >= full.height);
        if full_game {
            p.ov_pos = *m.position();
            p.ov_size = PhysicalSize::new(full.width, full.height.saturating_sub(2));
        } else {
            p.ov_pos = wa.position;
            p.ov_size = PhysicalSize::new(wa.size.width, wa.size.height.min(full.height.saturating_sub(2)));
        }
        p.scale = m.scale_factor();
    }
    match game {
        Some(g) => {
            p.game = g.rect;
            p.hwnd = Some(g.hwnd);
        }
        None => p.game = ScreenRect { x: p.ov_pos.x, y: p.ov_pos.y, width: p.ov_size.width, height: p.ov_size.height },
    }
    p
}

/// 还没贴住格子时的初始位置：按镜头拉最远时一格的大小，摆在画面中间
fn default_pose(p: &Place, (c0, r0, c1, r1): (f64, f64, f64, f64)) -> H3 {
    let (gw, gh) = (p.game.width as f64, p.game.height as f64);
    let (top, bot) = (gh * 0.15, gh * 0.74);
    let (m, n) = ((c1 - c0).max(1.0), (r1 - r0).max(1.0));
    let t = (gh * FAR_TILE).min(gw * 0.9 / m).min((bot - top) / n).max(6.0);
    let x0 = (gw - t * m) * 0.5 - t * c0;
    let y0 = top + (bot - top - t * n) * 0.5;
    H3([t, 0.0, x0, 0.0, t, y0 - t * r0, 0.0, 0.0, 1.0])
}

pub(crate) fn hwnd(w: &WebviewWindow) -> *mut core::ffi::c_void {
    #[cfg(windows)]
    {
        w.hwnd().map(|h| h.0).unwrap_or(core::ptr::null_mut())
    }
    #[cfg(not(windows))]
    {
        let _ = w;
        core::ptr::null_mut()
    }
}

/// 控制条、编号图始终压在蓝图层上面
fn raise_panels(app: &AppHandle) {
    let ov = app.get_webview_window("overlay").map_or(core::ptr::null_mut(), |w| hwnd(&w));
    for l in ["legend", "dock"] {
        if let Some(w) = app.get_webview_window(l) {
            capture::bind_dock_above_overlay(hwnd(&w), ov);
        }
    }
}

pub(crate) fn apply_windows(app: &AppHandle, v: &View) {
    // 鼠标指着盖在游戏上的别的窗口时，要点得到它
    let (hole, has_items) = {
        let st = app.state::<App>();
        let c = st.core.lock().unwrap();
        (c.hole, c.land().is_some_and(|t| !t.items.is_empty()))
    };
    if let Some(ov) = app.get_webview_window("overlay") {
        let _ = ov.set_ignore_cursor_events(v.mode == "build" || v.looking || hole);
        let vis = ov.is_visible().unwrap_or(false);
        if v.visible && !vis {
            let _ = ov.show();
        } else if !v.visible && vis {
            let _ = ov.hide();
        }
    }
    if let Some(l) = app.get_webview_window("legend") {
        let vis = l.is_visible().unwrap_or(false);
        let want = v.legend && v.visible && (!v.terrain || has_items);
        if want != vis {
            let _ = if want { l.show() } else { l.hide() };
        }
    }
    for l in ["overlay", "dock", "legend"] {
        if let Some(w) = app.get_webview_window(l) {
            capture::set_exclude_from_capture(hwnd(&w), !v.recordable);
        }
    }
    raise_panels(app);
}

fn build_windows(app: &AppHandle, p: &Place) -> Result<(), String> {
    let log = |x: f64| x / p.scale;
    let (ox, oy) = (log(p.ov_pos.x as f64), log(p.ov_pos.y as f64));
    let (gx, gy, gw, gh) = (log(p.game.x as f64), log(p.game.y as f64), log(p.game.width as f64), log(p.game.height as f64));

    let float = |label: &str, page: &str, title: &str, w: f64, h: f64, x: f64, y: f64| -> Result<WebviewWindow, String> {
        WebviewWindowBuilder::new(app, label, WebviewUrl::App(page.into()))
            .title(title)
            .visible(false)
            .transparent(true)
            .background_color(Color(0, 0, 0, 0))
            .decorations(false)
            .shadow(false)
            .always_on_top(true)
            .skip_taskbar(true)
            .resizable(false)
            .inner_size(w, h)
            .position(x, y)
            .build()
            .map_err(|e| format!("创建{title}失败：{e}"))
    };

    if let Some(ov) = app.get_webview_window("overlay") {
        let _ = ov.set_position(p.ov_pos);
        let _ = ov.set_size(p.ov_size);
    } else {
        let ov = float("overlay", "overlay.html", "星布谷地蓝图叠加层", log(p.ov_size.width as f64), log(p.ov_size.height as f64), ox, oy)?;
        let _ = ov.set_position(p.ov_pos);
        let _ = ov.set_size(p.ov_size);
        let a = app.clone();
        ov.on_window_event(move |ev| {
            if matches!(ev, tauri::WindowEvent::Focused(true)) {
                raise_panels(&a);
            }
        });
    }
    if app.get_webview_window("dock").is_none() {
        let w = DOCK.min(gw - 20.0);
        let d = float("dock", "dock.html", "蓝图控制条", w, 120.0, gx + (gw - w) * 0.5, gy + 8.0)?;
        capture::set_no_activate(hwnd(&d));
    }
    if app.get_webview_window("legend").is_none() {
        // 左侧中部：避开左上角的建造页签和下面的物品栏
        let l = float("legend", "legend.html", "地砖编号图", 200.0, 420.0_f64.min(gh * 0.56), gx + 10.0, gy + gh * 0.16)?;
        capture::set_no_activate(hwnd(&l));
    }
    if let Some(ov) = app.get_webview_window("overlay") {
        let _ = ov.show();
    }
    if let Some(d) = app.get_webview_window("dock") {
        let _ = d.show();
        let _ = d.set_always_on_top(true);
    }
    raise_panels(app);
    Ok(())
}

// ---------- 存档 ----------

#[derive(Serialize, Deserialize)]
struct Save {
    blueprint: Blueprint,
    view: View,
    status: Vec<u8>,
    correct: usize,
    total: usize,
    /// 改地形时，每格现在第几层
    #[serde(default, skip_serializing_if = "Option::is_none")]
    ground: Option<String>,
    /// 谷地工坊物品蓝图：每个物品是否已摆好
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    item_done: Vec<bool>,
    /// 地砖画里按 F6 手动标对锁定的格子
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    locked: Vec<bool>,
    /// 固定或微调后的蓝图位置，继续上次时自动恢复
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pose: Option<[f64; 9]>,
    /// 存位置时的游戏画面宽高，分辨率变了就不套旧坐标
    #[serde(default, skip_serializing_if = "Option::is_none")]
    game_size: Option<(u32, u32)>,
    #[serde(default)]
    fine_deg: f64,
    #[serde(default)]
    by_hand: bool,
}

#[derive(Serialize)]
struct SaveInfo {
    w: usize,
    h: usize,
    correct: usize,
    total: usize,
    /// 距离上次保存过了多少分钟
    minutes: u64,
    terrain: bool,
}

fn save_dir(app: &AppHandle) -> Option<PathBuf> {
    let d = app.path().app_data_dir().ok()?.join("progress");
    std::fs::create_dir_all(&d).ok()?;
    Some(d)
}

/// 同一张蓝图认同一份进度
fn save_name(bp: &Blueprint) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    let mut eat = |b: u8| h = (h ^ b as u64).wrapping_mul(0x100_0000_01b3);
    for v in [bp.w as u32, bp.h as u32] {
        v.to_le_bytes().into_iter().for_each(&mut eat);
    }
    for c in &bp.cells {
        match bp.palette.get(*c as usize) {
            Some(p) if *c >= 0 => p.id.bytes().for_each(&mut eat),
            _ => eat(0),
        }
        eat(1);
    }
    if let Some(t) = &bp.terrain {
        t.now.bytes().chain(t.goal.bytes()).for_each(&mut eat);
        for it in &t.items {
            it.id.bytes().for_each(&mut eat);
            eat(2);
            for v in [it.x.to_bits(), it.y.to_bits(), it.lv as u64, it.rot as u64] {
                v.to_le_bytes().into_iter().for_each(&mut eat);
            }
        }
    }
    format!("{h:016x}.json")
}

pub(crate) fn save_now(app: &AppHandle) {
    let (bp, view, status, p, locked, pose, game_size, fine_deg, by_hand) = {
        let st = app.state::<App>();
        let mut c = st.core.lock().unwrap();
        if !c.dirty {
            return;
        }
        c.dirty = false;
        let Some(bp) = c.bp.clone() else { return };
        let status = if bp.terrain.is_some() { vec![0; bp.cells.len()] } else { c.mem.status.clone() };
        let locked = if bp.terrain.is_none() && c.mem.locked.iter().any(|v| *v) { c.mem.locked.clone() } else { Vec::new() };
        let keep_pose = !c.view.follow || c.by_hand || c.view.snapped;
        let pose = if keep_pose { c.h.map(|x| x.0) } else { None };
        let game_size = pose.map(|_| (c.place.game.width, c.place.game.height));
        (bp, c.view.clone(), status, c.progress(), locked, pose, game_size, c.fine_deg, c.by_hand)
    };
    // 还没动工、也没手动调过位置就不存
    let has_pose = pose.is_some() && (!view.follow || by_hand);
    let begun = match &bp.terrain {
        Some(t) => p.ground.as_ref().is_some_and(|g| *g != t.now) || p.item_done.iter().any(|v| *v) || has_pose,
        None => p.correct > 0 || !locked.is_empty() || has_pose,
    };
    if !begun {
        return;
    }
    let Some(dir) = save_dir(app) else { return };
    let name = save_name(&bp);
    let s = Save { blueprint: (*bp).clone(), view, status, correct: p.correct, total: p.total, ground: p.ground, item_done: p.item_done, locked, pose, game_size, fine_deg, by_hand };
    if let Ok(t) = serde_json::to_vec(&s) {
        // 先写临时文件再换名，断电也不会留下半截存档
        let tmp = dir.join(format!("{name}.tmp"));
        let to = dir.join(name);
        if std::fs::write(&tmp, &t).is_ok() && std::fs::rename(&tmp, &to).is_err() {
            // 有的环境不让改名覆盖，退一步直接写
            let _ = std::fs::write(&to, &t);
            let _ = std::fs::remove_file(&tmp);
        }
    }
    // 只留最近 12 份
    let mut all = saves(&dir);
    while all.len() > 12 {
        let _ = std::fs::remove_file(all.pop().unwrap().1);
    }
}

/// 新的在前
fn saves(dir: &PathBuf) -> Vec<(std::time::SystemTime, PathBuf)> {
    let mut v: Vec<_> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "json"))
        .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
        .collect();
    v.sort_by(|a, b| b.0.cmp(&a.0));
    v
}

fn load(path: &PathBuf) -> Option<Save> {
    let s: Save = serde_json::from_slice(&std::fs::read(path).ok()?).ok()?;
    if let Some(t) = &s.blueprint.terrain {
        let n = s.blueprint.cells.len();
        let g = s.ground.as_ref()?;
        if t.check(n).is_err() || g.len() != n || !g.bytes().all(terrain::valid) {
            return None;
        }
    }
    (s.status.len() == s.blueprint.cells.len() && s.blueprint.cells.len() == s.blueprint.w * s.blueprint.h).then_some(s)
}

#[tauri::command]
async fn saved_progress(app: AppHandle) -> Option<SaveInfo> {
    let (t, p) = saves(&save_dir(&app)?).into_iter().next()?;
    let s = load(&p)?;
    Some(SaveInfo { w: s.blueprint.w, h: s.blueprint.h, correct: s.correct, total: s.total, minutes: t.elapsed().map_or(0, |d| d.as_secs() / 60), terrain: s.blueprint.terrain.is_some() })
}

// ---------- 命令 ----------

fn check_blueprint(bp: &Blueprint) -> Result<(), String> {
    if bp.w == 0 || bp.h == 0 || bp.w * bp.h != bp.cells.len() || bp.cells.iter().any(|c| *c >= bp.palette.len() as i32) {
        return Err("蓝图数据不完整".into());
    }
    if let Some(t) = &bp.terrain {
        return t.check(bp.cells.len()).map_err(Into::into);
    }
    if !bp.cells.iter().any(|c| *c >= 0) {
        return Err("这张图没有要铺的砖".into());
    }
    Ok(())
}

async fn open_with(app: AppHandle, bp: Blueprint, saved: Option<Save>) -> Result<(), String> {
    check_blueprint(&bp)?;
    if capture::find_game_window_rect().is_none() && capture::wake_game() {
        std::thread::sleep(std::time::Duration::from_millis(500));
    }
    let place = find_place(&app);
    let saved = saved.or_else(|| load(&save_dir(&app)?.join(save_name(&bp))));
    {
        let st = app.state::<App>();
        let mut tr = st.tracker.lock().unwrap();
        let mut c = st.core.lock().unwrap();
        let same = c.bp.as_ref().is_some_and(|o| save_name(o) == save_name(&bp));
        let mut restored_pose = false;
        c.place = place;
        c.checker = Some(Arc::new(Checker::new(&bp)));
        if !same || c.h.is_none() {
            tr.clear();
            let old = c.view.clone();
            c.view = View { opacity: old.opacity, show_codes: old.show_codes, legend: old.legend, loose: old.loose, follow: old.follow, recordable: old.recordable, plain_hotkeys: old.plain_hotkeys, ..View::default() };
            c.mem = Memory::default();
            c.light = Light::default();
            c.fine_deg = 0.0;
            c.pose_undo.clear();
            // 一屏放得下就整张显示，放不下自动分块
            let per = ((0.74 - 0.15) / FAR_TILE) as usize;
            let wide = ((place.game.width as f64 * 0.86) / (place.game.height as f64 * FAR_TILE)) as usize;
            c.view.slice_w = wide.clamp(8, 60);
            c.view.slice_on = bp.h > per + 2 || bp.w > c.view.slice_w + 2;
            c.view.slice_size = per + 2;
            c.spot = None;
            c.live = None;
            c.odd = 0;
            c.base = 0;
            if let Some(t) = &bp.terrain {
                // 地形是立体的，画多少都只画看得见的，不用分块
                c.view.slice_on = false;
                c.view.terrain = true;
                c.view.part = "auto".into();
                c.ground = Arc::new(saved.as_ref().and_then(|s| s.ground.clone()).unwrap_or_else(|| t.now.clone()).into_bytes());
                c.ground_rev += 1;
                let mut done = saved.as_ref().map(|s| s.item_done.clone()).unwrap_or_default();
                done.resize(t.items.len(), false);
                c.item_done = done;
            } else {
                c.item_done.clear();
            }
            if let Some(s) = saved.as_ref().filter(|s| s.ground.is_some()) {
                c.view.part.clone_from(&s.view.part);
                c.view.half = s.view.half;
            } else if let Some(s) = &saved {
                c.mem.status.clone_from(&s.status);
                c.mem.detected = vec![-1; s.status.len()];
                c.mem.other = vec![None; s.status.len()];
                let mut lk = s.locked.clone();
                lk.resize(s.status.len(), false);
                c.mem.locked = lk;
                c.view.slice_on = s.view.slice_on;
                c.view.slice_size = s.view.slice_size;
                c.view.slice_start = s.view.slice_start;
                c.view.slice_w = s.view.slice_w;
                c.view.slice_col = s.view.slice_col;
                c.view.filter.clone_from(&s.view.filter);
                c.view.row = s.view.row;
                c.view.color = s.view.color;
            }
            let view = bp.terrain.as_ref().map(|t| t.focus(bp.w)).map(|(x, y)| (x as f64 - 11.5, y as f64 - 6.0, x as f64 + 12.5, y as f64 + 7.0));
            c.bp = Some(Arc::new(bp));
            if let Some(s) = saved.as_ref().filter(|s| {
                s.pose.is_some_and(|m| m.iter().all(|v| v.is_finite()) && H3(m).inv().is_some())
                    && s.game_size == Some((place.game.width, place.game.height))
                    && (!s.view.follow || s.by_hand)
            }) {
                c.h = s.pose.map(H3);
                c.fine_deg = s.fine_deg;
                c.by_hand = s.by_hand;
                if !s.view.follow {
                    c.view.follow = false;
                }
                restored_pose = true;
            } else {
                c.h = Some(default_pose(&place, view.unwrap_or_else(|| c.area())));
            }
            c.rebase();
        } else {
            c.bp = Some(Arc::new(bp));
        }
        c.view.visible = true;
        c.view.mode = "place".into();
        c.open = true;
        c.st = "ok";
        c.rev += 1;
        c.edits += 1;
        let note = c.hotkey_note.clone();
        if place.hwnd.is_none() {
            c.say("warn", "没找到星布谷地的窗口。先打开游戏、进入建造模式，再点「贴合格子」。");
        } else if !note.is_empty() {
            c.say("warn", note);
        } else if restored_pose {
            c.stop();
            c.say("ok", "已恢复上次摆好的蓝图位置。需要重新贴格时点「贴合格子」。");
        } else if !c.view.follow {
            c.stop();
            c.say("info", "蓝图已固定，不会跟着镜头移动。需要重新贴格时点「贴合格子」。");
        } else {
            c.say("info", "正在找游戏里的格子…");
        }
        if c.view.follow && !restored_pose {
            c.look(900);
        }
    }
    build_windows(&app, &place)?;
    mark_key(&app, true);
    let v = app.state::<App>().core.lock().unwrap().view.clone();
    apply_windows(&app, &v);
    // 趁自己还在最前面，先把游戏请上来，再收起主窗口。反过来的话，系统会挑别的窗口顶上来，把游戏挡住
    if let Some(h) = place.hwnd {
        capture::bring_to_front(h);
    }
    if let Some(m) = app.get_webview_window("main") {
        let _ = m.minimize();
    }
    if let Some(h) = place.hwnd {
        capture::bring_to_front(h);
        // 控制条第一次加载好时会把焦点抢过去，再还给游戏
        std::thread::spawn(move || {
            for ms in [600, 900, 1200] {
                std::thread::sleep(std::time::Duration::from_millis(ms));
                if capture::front_is_self() && !capture::mouse_down() {
                    capture::bring_to_front(h);
                }
            }
        });
    }
    emit_all(&app);
    Ok(())
}

/// 必须是 async：同步命令里建窗口会让 WebView2 卡死（wry#583）
#[tauri::command]
async fn open_overlay(app: AppHandle, blueprint: Blueprint) -> Result<(), String> {
    open_with(app, blueprint, None).await
}

/// 不用重新导入图片，直接接着上次的铺
#[tauri::command]
async fn resume_overlay(app: AppHandle) -> Result<(), String> {
    let s = save_dir(&app).and_then(|d| saves(&d).into_iter().next()).and_then(|x| load(&x.1)).ok_or("没有找到上次的进度")?;
    open_with(app, s.blueprint.clone(), Some(s)).await
}

/// 主界面改了图：蓝图跟着换。没变的格子保留进度。
#[tauri::command]
fn sync_overlay_blueprint(app: AppHandle, state: State<App>, blueprint: Blueprint) -> Result<(), String> {
    check_blueprint(&blueprint)?;
    {
        let mut c = state.core.lock().unwrap();
        // 正在改地形，和主界面那张图没关系
        if c.view.terrain {
            return Ok(());
        }
        if let Some(old) = c.bp.clone() {
            if save_name(&old) != save_name(&blueprint) {
                let id = |b: &Blueprint, i: usize| b.palette.get(b.cells[i] as usize).map(|p| p.id.clone());
                if old.w == blueprint.w && old.h == blueprint.h && c.mem.status.len() == old.cells.len() {
                    for i in 0..old.cells.len() {
                        if id(&old, i) != id(&blueprint, i) {
                            c.mem.status[i] = 0;
                            if let Some(lk) = c.mem.locked.get_mut(i) {
                                *lk = false;
                            }
                        }
                    }
                } else {
                    c.mem = Memory::default();
                    c.view.slice_start = 0;
                    c.view.slice_col = 0;
                }
                c.light = Light::default();
            }
        }
        c.mem.detected = vec![-1; c.mem.status.len()];
        c.mem.other = vec![None; c.mem.status.len()];
        c.view.row = c.view.row.min(blueprint.h - 1);
        c.view.color = c.view.color.min(blueprint.palette.len() as i32 - 1);
        c.view.slice_start = c.view.slice_start.min(blueprint.h - 1);
        c.view.slice_col = c.view.slice_col.min(blueprint.w - 1);
        c.checker = Some(Arc::new(Checker::new(&blueprint)));
        c.bp = Some(Arc::new(blueprint));
        c.dirty = true;
    }
    emit_all(&app);
    Ok(())
}

#[tauri::command]
fn get_snapshot(state: State<App>) -> serde_json::Value {
    serde_json::to_value(state.core.lock().unwrap().snapshot()).unwrap_or_default()
}

fn set_mode(c: &mut Core, build: bool) {
    c.view.mode = if build { "build" } else { "place" }.into();
    if build {
        c.view.visible = true;
        if c.view.snapped || !c.view.follow {
            c.stop();
            c.say("info", "");
        } else {
            // 接着等鼠标停到空地上，看到方框就贴
            c.view.looking = true;
            if c.by_hand {
                c.say("info", "照你对的位置铺。鼠标停到空地上、出现绿框时，会自动帮你对齐到格子。");
            } else {
                let how = how(c.view.terrain);
                c.say("warn", format!("蓝图还没贴住游戏格子。{how}"));
            }
        }
    } else {
        if c.by_hand || !c.view.follow {
            c.stop();
        }
        c.say("info", "");
    }
}

#[tauri::command]
fn update_view(app: AppHandle, state: State<App>, patch: Patch) {
    {
        let mut tr = state.tracker.lock().unwrap();
        let mut c = state.core.lock().unwrap();
        let (before, bcol) = (c.rows(), c.cols());
        if let Some(on) = patch.follow.filter(|on| *on != c.view.follow) {
            c.view.follow = on;
            c.live = None;
            c.want_rescue = false;
            c.st = "ok";
            tr.clear();
            if on {
                // 恢复跟随：留在当前位置重新锚定，不乱跳
                c.want_anchor = true;
                c.say("info", "蓝图已恢复跟随镜头。");
            } else {
                // 固定蓝图：彻底停掉自动找格和追踪，镜头怎么动都不会再移动
                c.stop();
                c.want_anchor = false;
                c.say("ok", "蓝图已固定，镜头怎么动都不会再移动。");
            }
            c.rev += 1;
        }
        if let Some(m) = &patch.mode {
            set_mode(&mut c, m == "build");
        }
        macro_rules! set {
            ($($f:ident),*) => { $(if let Some(x) = patch.$f.clone() { c.view.$f = x; })* };
        }
        set!(visible, filter, row, color, show_codes, verify, follow, slice_on, slice_start, slice_col, recordable, legend, part, item_pick);
        if let Some(on) = patch.half.filter(|on| c.view.terrain && *on != c.view.half) {
            c.view.half = on;
            let d = if on { -0.5 } else { 0.5 };
            c.nudge(&mut tr, &H3::translate(d, d));
            c.rev += 1;
        }
        if let Some(b) = patch.base.filter(|_| c.view.terrain) {
            c.base = b.clamp(0, terrain::TOP);
            c.edits += 1;
        }
        if let Some(x) = patch.opacity {
            c.view.opacity = x.clamp(0.15, 1.0);
        }
        if let Some(x) = patch.loose {
            c.view.loose = x.clamp(0.6, 1.8);
        }
        if let Some(x) = patch.slice_size {
            c.view.slice_size = x.clamp(4, 60);
        }
        if let Some(x) = patch.slice_w {
            c.view.slice_w = x.clamp(4, 80);
        }
        if patch.recordable == Some(false) {
            c.want_anchor = true;
        }
        if patch.recordable == Some(true) && c.view.solo {
            c.say("info", "录屏能拍到蓝图了，照常跟镜头、查对错。");
        } else if patch.recordable == Some(true) {
            c.say("warn", "录屏能拍到蓝图了。这期间不会跟随镜头、也不查对错，录完记得关掉。");
        } else if patch.recordable == Some(false) {
            c.say("info", "");
        }
        let (after, acol) = (c.rows(), c.cols());
        if before != after || bcol != acol {
            c.view.row = c.view.row.clamp(after.0, (after.1).max(after.0 + 1) - 1);
            // 没贴住格子时是手动摆的，新的一块放到原来那块的位置；贴住了就按真实位置，镜头移过去就能看到
            if !c.view.snapped && (before.0 != after.0 || bcol.0 != acol.0) {
                let m = H3::translate(bcol.0 as f64 - acol.0 as f64, before.0 as f64 - after.0 as f64);
                c.h = c.h.map(|h| h.mul(&m));
                tr.shift(&m);
            }
            c.rev += 1;
            c.edits += 1;
        }
        c.dirty = true;
        let want_plain = patch.plain_hotkeys.filter(|on| *on != c.view.plain_hotkeys);
        let v = c.view.clone();
        drop(c);
        drop(tr);
        if let Some(on) = want_plain {
            let (plain, note) = pick_hotkeys(&app, on);
            let mut c = state.core.lock().unwrap();
            c.view.plain_hotkeys = plain;
            c.hotkey_note = note.clone();
            if note.is_empty() {
                c.say("ok", format!("快捷键已换成 {}。", key_name(plain, "F7～F10")));
            } else {
                c.say("warn", note);
            }
        }
        apply_windows(&app, &v);
    }
    emit_view(&app);
}

/// 蓝图整格挪动 / 转 90°
#[tauri::command]
fn shift_cells(app: AppHandle, state: State<App>, dx: i32, dy: i32, turns: Option<usize>, rev: u64) {
    {
        let mut tr = state.tracker.lock().unwrap();
        let mut c = state.core.lock().unwrap();
        let mut m = H3::translate(dx as f64, dy as f64);
        if let Some(k) = turns.filter(|k| k % 4 > 0) {
            // 绕当前这一块的中心转，中心取整格，转完仍然对得上格子
            let a = c.area();
            let (cx, cy) = (((a.0 + a.2) * 0.5).floor(), ((a.1 + a.3) * 0.5).floor());
            m = m.mul(&H3::translate(cx, cy)).mul(&turn(k)).mul(&H3::translate(-cx, -cy));
        }
        c.nudge(&mut tr, &m);
        c.rev = c.rev.max(rev);
        c.dirty = true;
    }
    emit_view(&app);
}

/// 精细微调：任意角度地面旋转（度）、小步细移（格）、缩放倍率、3D 透视俯角（度）
#[tauri::command]
fn nudge_pose(
    app: AppHandle,
    state: State<App>,
    dx: Option<f64>,
    dy: Option<f64>,
    deg: Option<f64>,
    scale: Option<f64>,
    pitch: Option<f64>,
    rev: Option<u64>,
) {
    {
        let mut tr = state.tracker.lock().unwrap();
        let mut c = state.core.lock().unwrap();
        if c.h.is_none() {
            return;
        }
        let dx = dx.unwrap_or(0.0).clamp(-20.0, 20.0);
        let dy = dy.unwrap_or(0.0).clamp(-20.0, 20.0);
        let deg = deg.unwrap_or(0.0).clamp(-180.0, 180.0);
        let k = scale.unwrap_or(1.0).clamp(0.5, 2.0);
        let dp = pitch.unwrap_or(0.0).clamp(-30.0, 30.0);
        if ![dx, dy, deg, k, dp].iter().all(|v| v.is_finite()) {
            return;
        }
        let has_plane = dx.abs() > 1e-6 || dy.abs() > 1e-6 || deg.abs() > 1e-6 || (k - 1.0).abs() > 1e-6;
        let has_pitch = dp.abs() > 1e-6;
        if !has_plane && !has_pitch {
            return;
        }
        c.push_undo();
        if has_plane {
            let a = c.area();
            let (cx, cy) = ((a.0 + a.2) * 0.5, (a.1 + a.3) * 0.5);
            let mut m = H3::translate(dx, dy);
            if deg.abs() > 1e-6 {
                m = m.mul(&H3::around(cx, cy, &H3::rotate(deg.to_radians())));
                let mut d = (c.fine_deg + deg).rem_euclid(360.0);
                if d > 180.0 {
                    d -= 360.0;
                }
                c.fine_deg = (d * 10.0).round() / 10.0;
            }
            if (k - 1.0).abs() > 1e-6 {
                m = m.mul(&H3::around(cx, cy, &H3::scale(k, k)));
            }
            c.nudge(&mut tr, &m);
        }
        if has_pitch {
            let g = c.place.game;
            if let Some(nh) = c.h.and_then(|h| blueprint_core::geom::Camera::tilt(&h, g.width as f64, g.height as f64, dp)) {
                c.h = Some(nh);
                c.live = None;
                tr.clear();
                c.want_anchor = true;
                c.edits += 1;
                c.moved = true;
                c.rebase();
            }
        }
        c.by_hand = true;
        c.stop();
        c.rev = rev.map_or(c.rev + 1, |r| c.rev.max(r));
        c.dirty = true;
    }
    emit_view(&app);
}

/// 撤销上一步微调
#[tauri::command]
fn undo_pose(app: AppHandle, state: State<App>) {
    {
        let mut tr = state.tracker.lock().unwrap();
        let mut c = state.core.lock().unwrap();
        let Some((h, deg)) = c.pose_undo.pop() else { return };
        c.h = Some(h);
        c.fine_deg = deg;
        c.live = None;
        tr.clear();
        c.want_anchor = true;
        c.rev += 1;
        c.edits += 1;
        c.moved = true;
        c.dirty = true;
        c.rebase();
    }
    emit_view(&app);
}

/// 点了全图上的一格：把蓝图的这一格挪到画面正中间
#[tauri::command]
fn jump_to(app: AppHandle, state: State<App>, x: f64, y: f64) {
    {
        let mut tr = state.tracker.lock().unwrap();
        let mut c = state.core.lock().unwrap();
        // 高处的地面看着比贴住的那层近，按那一格自己的高度算
        let (Some(h), Some(r)) = (c.h, c.relief()) else { return };
        let g = c.place.game;
        let (w, hh) = (g.width as f64, g.height as f64);
        let q = match (r.at(x, y), blueprint_core::geom::Camera::from_h3(&h, w, hh)) {
            (Some(l), Some((cam, _))) => blueprint_core::mark::lift(&cam, (l - c.base) as f64).h3(w, hh).inv(),
            _ => h.inv(),
        };
        let Some(q) = q.map(|i| i.at(w * 0.5, hh * 0.5)) else { return };
        let m = H3::translate((q.0 - x).round(), (q.1 - y).round());
        c.nudge(&mut tr, &m);
        c.rev += 1;
        let zone = c.land().is_some_and(|t| t.area.is_some());
        c.say("info", if zone { "再拖动蓝图，让蓝图的虚线和游戏里的虚线重合，就可以开始改了。" } else { "再拖动蓝图，让白线正好压在游戏里的崖边上，就可以开始改了。" });
    }
    emit_view(&app);
}

/// 改好了（或者标错了要退回）的格子：[第几格, 现在是什么]
#[tauri::command]
fn set_ground(app: AppHandle, state: State<App>, cells: Vec<(usize, u8)>) {
    let p = {
        let mut c = state.core.lock().unwrap();
        if c.land().is_none() {
            return;
        }
        c.put_ground(&cells);
        c.progress()
    };
    let _ = app.emit("bp-progress", &p);
}

/// 物品摆好了（或取消标记）：[第几个物品, 是否已摆好]
#[tauri::command]
fn set_items(app: AppHandle, state: State<App>, items: Vec<(usize, bool)>) {
    let p = {
        let mut c = state.core.lock().unwrap();
        if c.land().is_none() {
            return;
        }
        c.put_items(&items);
        c.progress()
    };
    let _ = app.emit("bp-progress", &p);
}

/// 地砖画里按 F6 手动标对 / 取消锁定：[第几格, 是否锁定为已铺好]
#[tauri::command]
fn set_tiles(app: AppHandle, state: State<App>, cells: Vec<(usize, bool)>) {
    let p = {
        let mut c = state.core.lock().unwrap();
        let Some(bp) = c.bp.clone() else { return };
        if bp.terrain.is_some() {
            return;
        }
        c.mem.set_locked(&cells, &bp);
        c.dirty = true;
        c.progress()
    };
    let _ = app.emit("bp-progress", &p);
}

/// 手动摆放：直接给出 蓝图格子 -> 页面坐标
#[tauri::command]
fn set_pose(app: AppHandle, state: State<App>, m: [f64; 9], rev: u64) {
    {
        let mut tr = state.tracker.lock().unwrap();
        let mut c = state.core.lock().unwrap();
        let Some(inv) = c.to_css().inv() else { return };
        if !m.iter().all(|v| v.is_finite()) || H3(m).inv().is_none() {
            return;
        }
        c.h = Some(inv.mul(&H3(m)));
        c.live = None;
        c.view.snapped = false;
        c.stop();
        c.by_hand = true;
        c.rev = c.rev.max(rev);
        c.edits += 1;
        c.want_anchor = true;
        tr.clear();
        c.moved = true;
        c.dirty = true;
        c.spot = None;
        c.rebase();
    }
    emit_view(&app);
}

/// 贴合格子：重新从画面里认格子
#[tauri::command]
fn snap_now(app: AppHandle, state: State<App>, quiet: Option<bool>) {
    let v = {
        let mut c = state.core.lock().unwrap();
        request_snap(&mut c, quiet.unwrap_or(false));
        c.view.clone()
    };
    apply_windows(&app, &v);
    focus_game(&app);
    emit_view(&app);
}

/// 刚拖过蓝图的话，焦点还在蓝图上；还给游戏，它才理会鼠标
fn focus_game(app: &AppHandle) {
    let h = app.state::<App>().core.lock().unwrap().place.hwnd;
    if let Some(h) = h {
        capture::bring_to_front(h);
    }
}

/// 不自动找了，用户要自己对四个角
#[tauri::command]
fn stop_looking(app: AppHandle, state: State<App>) {
    let v = {
        let mut c = state.core.lock().unwrap();
        c.stop();
        if !c.view.snapped {
            c.say("info", "拖四个黄点，对到游戏里的格子角上。想让它自动找，就点「贴合格子」。");
        }
        c.view.clone()
    };
    apply_windows(&app, &v);
    emit_view(&app);
}

fn request_snap(c: &mut Core, quiet: bool) {
    if c.view.recordable && !c.view.solo {
        c.say("warn", "「录屏能拍到蓝图」开着时看不到干净的游戏画面，先在「更多」里关掉它。");
        return;
    }
    c.look(0);
    if !quiet {
        c.say("info", "正在找游戏里的格子…");
    }
}

/// 不管之前铺到哪，从零开始检查
#[tauri::command]
fn clear_progress(app: AppHandle, state: State<App>) {
    let file = {
        let mut c = state.core.lock().unwrap();
        c.mem = Memory::default();
        c.light = Light::default();
        c.dirty = false;
        if let Some(t) = c.land().map(|t| t.now.clone()) {
            c.ground = Arc::new(t.into_bytes());
            c.ground_rev += 1;
            c.item_done.fill(false);
        }
        let land = c.view.terrain;
        c.say("info", if land { "已清空，从头开始改。" } else { "已清空，重新开始检查。" });
        c.bp.as_ref().map(|b| save_name(b))
    };
    if let (Some(d), Some(f)) = (save_dir(&app), file) {
        let _ = std::fs::remove_file(d.join(f));
    }
    emit_all(&app);
}

/// 小窗跟着内容变大小。width、height 是屏幕像素：系统把文字调大时，按显示器缩放算会切掉一截
#[tauri::command]
fn resize_panel(app: AppHandle, state: State<App>, label: String, width: f64, height: f64) {
    if label != "dock" && label != "legend" {
        return;
    }
    let Some(w) = app.get_webview_window(&label) else { return };
    let (cw, ch) = (width.clamp(40.0, 5000.0) as i32, height.clamp(20.0, 4000.0) as i32);
    let _ = w.set_size(PhysicalSize::new(cw as u32, ch as u32));
    // 正拖着窗口走，别抢
    if capture::mouse_down() {
        return;
    }
    // 变大以后伸到屏幕外面的，挪回来；缩小以后再回到原来放的地方，不然贴边放的会越跑越远
    if let (Ok(now), Ok(Some(m))) = (w.outer_position(), w.current_monitor()) {
        let mut nudge = state.nudge.lock().unwrap();
        let p = nudge.remove(&label).filter(|(_, to)| *to == (now.x, now.y)).map_or(now, |(from, _)| PhysicalPosition::new(from.0, from.1));
        let (o, s) = (m.position(), m.size());
        let x = p.x.min(o.x + s.width as i32 - cw).max(o.x);
        let y = p.y.min(o.y + s.height as i32 - ch).max(o.y);
        if (x, y) != (now.x, now.y) {
            let _ = w.set_position(PhysicalPosition::new(x, y));
        }
        if (x, y) != (p.x, p.y) {
            nudge.insert(label, ((p.x, p.y), (x, y)));
        }
    }
}

/// 蓝图层页面报上来：1 个 CSS 像素是几个屏幕像素
#[tauri::command]
fn page_scale(app: AppHandle, state: State<App>, k: f64) {
    {
        let mut c = state.core.lock().unwrap();
        if !(0.4..=8.0).contains(&k) || c.css == Some(k) {
            return;
        }
        c.css = Some(k);
        c.rev += 1;
    }
    emit_view(&app);
}

/// 控制条和编号图拖丢了，放回默认位置
#[tauri::command]
fn reset_panels(app: AppHandle) {
    let p = find_place(&app);
    let (gx, gy) = (p.game.x as f64 / p.scale, p.game.y as f64 / p.scale);
    let (gw, gh) = (p.game.width as f64 / p.scale, p.game.height as f64 / p.scale);
    if let Some(d) = app.get_webview_window("dock") {
        let _ = d.set_position(LogicalPosition::new(gx + (gw - DOCK) * 0.5, gy + 8.0));
    }
    if let Some(l) = app.get_webview_window("legend") {
        let _ = l.set_position(LogicalPosition::new(gx + 10.0, gy + gh * 0.16));
    }
}

#[tauri::command]
fn show_main(app: AppHandle) {
    if let Some(m) = app.get_webview_window("main") {
        let _ = m.unminimize();
        let _ = m.show();
        bring_to_game_screen(&app, &m);
        let _ = m.set_focus();
    }
}

/// 主界面不在游戏那块屏幕上时挪过去，免得开在另一块屏幕上找不到
fn bring_to_game_screen(app: &AppHandle, m: &WebviewWindow) {
    let p = find_place(app);
    let (Ok(pos), Ok(size)) = (m.outer_position(), m.outer_size()) else { return };
    let (sw, sh) = (p.ov_size.width as i32, p.ov_size.height as i32);
    let (cx, cy) = (pos.x + size.width as i32 / 2, pos.y + size.height as i32 / 2);
    let inside = cx >= p.ov_pos.x && cx < p.ov_pos.x + sw && cy >= p.ov_pos.y && cy < p.ov_pos.y + sh;
    if inside || sw == 0 || sh == 0 {
        return;
    }
    let big = m.is_maximized().unwrap_or(false);
    if big {
        let _ = m.unmaximize();
    }
    // 两块屏幕缩放不同，窗口过去后大小会跟着变，先挪过去再按新大小摆正中
    let _ = m.set_position(p.ov_pos);
    let mut size = m.outer_size().unwrap_or(size);
    if size.width as i32 > sw || size.height as i32 > sh {
        // 竖着的屏幕放不下，缩到屏幕里面，右上角的 X 才点得到
        let inner = m.inner_size().unwrap_or(size);
        let (bw, bh) = (size.width.saturating_sub(inner.width), size.height.saturating_sub(inner.height));
        let _ = m.set_size(PhysicalSize::new(inner.width.min((sw as u32).saturating_sub(bw)), inner.height.min((sh as u32).saturating_sub(bh))));
        size = m.outer_size().unwrap_or(size);
    }
    let _ = m.set_position(PhysicalPosition::new(
        p.ov_pos.x + ((sw - size.width as i32) / 2).max(0),
        p.ov_pos.y + ((sh - size.height as i32) / 2).max(0),
    ));
    if big {
        let _ = m.maximize();
    }
}

/// 存好进度，退出整个软件
#[tauri::command]
fn quit_app(app: AppHandle) {
    save_now(&app);
    app.exit(0);
}

/// 右下角图标的「显示 / 隐藏蓝图」：开着就藏起来或显示，收起了就重新打开，没有蓝图就回主界面
fn toggle_blueprint(app: &AppHandle) {
    let (view, bp) = {
        let st = app.state::<App>();
        let mut c = st.core.lock().unwrap();
        if c.open {
            c.view.visible = !c.view.visible;
            (Some(c.view.clone()), None)
        } else {
            (None, c.bp.clone())
        }
    };
    if let Some(v) = view {
        apply_windows(app, &v);
        emit_view(app);
    } else if let Some(bp) = bp {
        let a = app.clone();
        tauri::async_runtime::spawn(async move {
            if open_with(a.clone(), (*bp).clone(), None).await.is_err() {
                show_main(a);
            }
        });
    } else {
        show_main(app.clone());
    }
}

/// 右下角的图标：左键打开主界面，右键出菜单
fn build_tray(app: &tauri::App) -> tauri::Result<()> {
    let menu = MenuBuilder::new(app).text("main", "打开主界面").text("toggle", "显示 / 隐藏蓝图").separator().text("quit", "退出").build()?;
    let mut tray = TrayIconBuilder::with_id("tray")
        .tooltip("星布谷地地砖画助手")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|a, e| match e.id().as_ref() {
            "main" => show_main(a.clone()),
            "toggle" => toggle_blueprint(a),
            "quit" => quit_app(a.clone()),
            _ => {}
        })
        .on_tray_icon_event(|t, e| {
            if matches!(e, TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. }) {
                show_main(t.app_handle().clone());
            }
        });
    if let Some(i) = app.default_window_icon() {
        tray = tray.icon(i.clone());
    }
    tray.build(app)?;
    Ok(())
}

#[tauri::command]
fn close_overlay(app: AppHandle) {
    let state = app.state::<App>();
    state.core.lock().unwrap().open = false;
    state.tracker.lock().unwrap().clear();
    state.core.lock().unwrap().want_anchor = true;
    save_now(&app);
    for l in ["overlay", "dock", "legend"] {
        if let Some(w) = app.get_webview_window(l) {
            let _ = w.hide();
        }
    }
    mark_key(&app, false);
    let _ = app.emit("bp-closed", ());
    show_main(app);
}

/// F6 在蓝图打开时用来标好格子/物品（地砖画手动标对、地形和工坊物品标完成），关掉蓝图就还给别的软件
fn mark_key(app: &AppHandle, open: bool) {
    let terrain = app.state::<App>().core.lock().unwrap().view.terrain;
    let g = app.global_shortcut();
    for k in [Shortcut::new(None, Code::F6), Shortcut::new(Some(Modifiers::SHIFT), Code::F6)] {
        if open != g.is_registered(k) {
            let r = if open { g.register(k) } else { g.unregister(k) };
            if r.is_err() && open && terrain {
                app.state::<App>().core.lock().unwrap().say("warn", "快捷键 F6 被别的程序占用了，改好的地方可以点「这一步都改好了」来标记。");
            }
        }
    }
}

fn on_hotkey(app: &AppHandle, key: Code) {
    let v = {
        let st = app.state::<App>();
        let mut c = st.core.lock().unwrap();
        if !c.open {
            return;
        }
        match key {
            Code::F7 => request_snap(&mut c, false),
            Code::F8 => {
                let b = c.view.mode != "build";
                set_mode(&mut c, b);
            }
            Code::F9 => c.view.verify = !c.view.verify,
            Code::F10 => c.view.visible = !c.view.visible,
            _ => return,
        }
        c.view.clone()
    };
    apply_windows(app, &v);
    if key == Code::F7 {
        focus_game(app);
    }
    emit_view(app);
}

/// 界面上写的键名
fn key_name(plain: bool, k: &str) -> String {
    if plain { k.into() } else { format!("Ctrl+{k}") }
}

/// 绑定 Ctrl+F7～F10 或单独的 F7～F10，返回没抢到的键名
fn bind_hotkeys(app: &AppHandle, plain: bool) -> Vec<String> {
    const KEYS: [(Code, &str); 4] = [(Code::F7, "F7"), (Code::F8, "F8"), (Code::F9, "F9"), (Code::F10, "F10")];
    let g = app.global_shortcut();
    for m in [None, Some(Modifiers::CONTROL)] {
        for (k, _) in KEYS {
            let s = Shortcut::new(m, k);
            if g.is_registered(s) {
                let _ = g.unregister(s);
            }
        }
    }
    let mods = (!plain).then_some(Modifiers::CONTROL);
    KEYS.iter().filter(|(k, _)| g.register(Shortcut::new(mods, *k)).is_err()).map(|(_, n)| key_name(plain, n)).collect()
}

/// 先用想要的那一组；有键被占、另一组又全空着，就自动换过去。返回实际用的是不是单独的 F 键，和要告诉用户的话
fn pick_hotkeys(app: &AppHandle, want: bool) -> (bool, String) {
    let bad = bind_hotkeys(app, want);
    if bad.is_empty() {
        return (want, String::new());
    }
    let bad = bad.join("、");
    if bind_hotkeys(app, !want).is_empty() {
        return (!want, format!("快捷键 {bad} 被别的程序占用了，现在用 {}。", key_name(!want, "F7～F10")));
    }
    let _ = bind_hotkeys(app, want);
    (want, format!("快捷键 {bad} 被别的程序占用了，先用按钮操作也一样。"))
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // 要赶在「只开一个」的检查之前，不然会以为旧版还开着
    update::tidy();
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| show_main(app.clone())))
        .manage(App::default())
        .setup(|app| {
            let h = app.handle().clone();
            app.handle().plugin(
                tauri_plugin_global_shortcut::Builder::new()
                    .with_handler(|a, s, e| {
                        if s.key == Code::F6 {
                            // 按住不放、鼠标划过去，就一路标过去；同时按着 Shift 是标整片
                            let _ = a.emit("bp-mark", (e.state() == ShortcutState::Pressed, s.mods.contains(Modifiers::SHIFT)));
                            return;
                        }
                        if e.state() == ShortcutState::Pressed {
                            on_hotkey(a, s.key);
                        }
                    })
                    .build(),
            )?;
            let (plain, note) = pick_hotkeys(&h, false);
            {
                let st = h.state::<App>();
                let mut c = st.core.lock().unwrap();
                c.view.plain_hotkeys = plain;
                c.hotkey_note = note;
            }
            // 图标放不上也不影响别的功能
            let _ = build_tray(app);
            worker::start(h);
            Ok(())
        })
        .on_window_event(|w, ev| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = ev {
                if w.label() == "main" {
                    // 关掉主窗口就是退出整个程序，不留看不见的后台
                    quit_app(w.app_handle().clone());
                } else {
                    // 蓝图窗口上按 Alt+F4：当作收起蓝图，窗口留着下次再用
                    api.prevent_close();
                    close_overlay(w.app_handle().clone());
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            update::check_update,
            update::install_update,
            open_overlay,
            resume_overlay,
            saved_progress,
            sync_overlay_blueprint,
            get_snapshot,
            update_view,
            shift_cells,
            nudge_pose,
            undo_pose,
            jump_to,
            set_ground,
            set_items,
            set_tiles,
            set_pose,
            snap_now,
            page_scale,
            stop_looking,
            clear_progress,
            resize_panel,
            reset_panels,
            show_main,
            close_overlay,
            quit_app,
        ])
        .run(tauri::generate_context!())
        .expect("启动星布谷地地砖画助手失败");
}
