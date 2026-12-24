//! 后台线程：截图、贴合格子、跟随镜头、检查对错。界面只负责画。

use crate::grab::{self, Got, Grabber, Shot};
use crate::{apply_windows, capture, emit_view, find_place, save_now, App, Place, Pose, HOW};
use blueprint_core::follow::Glide;
use blueprint_core::geom::{is_hud, Camera, H3};
use blueprint_core::locate::{locate, turn};
use blueprint_core::mark::{self, compare, Fits, Prior};
use blueprint_core::pins::{around, corners, Pin, Spot, Trust};
use blueprint_core::snap::{self, detect_any, fit_lines, from_marks, refine, support, thin_lines, Edges, Region};
use blueprint_core::track::Follow;
use blueprint_core::verify::CORRECT;
use std::sync::mpsc::{sync_channel, SyncSender};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};

const CHECK_EVERY: Duration = Duration::from_millis(550);
/// 算完以后，再传给界面、画出来、等屏幕刷新大约要这么久（秒）
const SHOW_LAG: f64 = 0.030;
/// 鼠标停这么久，才看它那里的方框
const REST: Duration = Duration::from_millis(80);

pub fn start(app: AppHandle) {
    // 查对错单独一个线程，免得查的那一下蓝图跟着卡一下
    let (send, todo) = sync_channel::<(Shot, H3, u64)>(0);
    let judge = app.clone();
    std::thread::spawn(move || {
        while let Ok((shot, h, rev)) = todo.recv() {
            check(&judge, &shot, h, rev);
        }
    });
    std::thread::spawn(move || {
        let mut w = Worker {
            app,
            send,
            eye: Grabber::default(),
            glide: Glide::default(),
            born: Instant::now(),
            rescue: false,
            last_place: Instant::now(),
            last_check: Instant::now(),
            last_save: Instant::now(),
            last_move: Instant::now(),
            still: None,
            lost_since: None,
            rescue_at: Instant::now(),
            rescues: 0,
            cursor: None,
            mouse: Mouse::default(),
            hunch: None,
            clash: None,
            settle: false,
            shown: None,
        };
        loop {
            let t = Instant::now();
            let rest = w.tick();
            std::thread::sleep(rest.saturating_sub(t.elapsed()).max(Duration::from_millis(1)));
        }
    });
}

/// 鼠标停在哪、停了多久
struct Mouse {
    /// 桌面像素
    at: Option<(i32, i32)>,
    since: Instant,
    /// 停在控制条、编号图上
    panel: bool,
    /// 停在这里以后看过几次方框，下次什么时候再看
    looks: u8,
    next: Instant,
    /// 这里已经看清了，不用再看
    done: bool,
}

impl Default for Mouse {
    fn default() -> Self {
        let t = Instant::now();
        Mouse { at: None, since: t, panel: false, looks: 0, next: t, done: false }
    }
}

impl Mouse {
    /// 鼠标或镜头动过，重新看
    fn again(&mut self) {
        (self.looks, self.next, self.done) = (0, Instant::now(), false);
    }
    /// 看了一次。没看清就过一会儿再看，越看越慢；已经贴住的，看几次都不行就等鼠标挪地方
    fn looked(&mut self, looking: bool) {
        self.looks = self.looks.saturating_add(1);
        self.next = Instant::now() + Duration::from_millis([250, 250, 600, 600, 600, 1500][self.looks.min(6) as usize - 1]);
        self.done |= !looking && self.looks >= 5;
    }
}

/// 找格子的几种情形
#[derive(Clone, Copy, PartialEq)]
enum How {
    /// 刚打开、按了 F7：先看鼠标那里的方框，不行再看整个画面
    Full,
    /// 一直没找到，等着：鼠标停到空地上就看一眼那里的方框，很快
    Wait,
    /// 跟丢后的自救，只有认回原位才算数
    Rescue,
}

/// 方框和蓝图对不上
#[derive(Clone, Copy)]
struct Clash {
    /// 鼠标当时在哪
    at: (i32, i32),
    what: Fits,
    /// 那一格的左上角落在蓝图格子的哪个位置（只看零头）
    part: (f64, f64),
    told: bool,
}

struct Worker {
    app: AppHandle,
    send: SyncSender<(Shot, H3, u64)>,
    eye: Grabber,
    glide: Glide,
    born: Instant,
    /// 下一帧凭已经铺好的砖重新找位置
    rescue: bool,
    last_place: Instant,
    last_check: Instant,
    last_save: Instant,
    last_move: Instant,
    /// 镜头停在哪、从什么时候起没挪开过（飘雪会让位置轻轻抖，抖一下不算动）
    still: Option<(H3, Instant)>,
    lost_since: Option<Instant>,
    rescue_at: Instant,
    rescues: u32,
    cursor: Option<(i64, i64)>,
    mouse: Mouse,
    /// 只看到一个方框、旁边没有线作证时先记下，再看到一次才算数
    hunch: Option<Camera>,
    clash: Option<Clash>,
    /// 镜头刚停下，趁静止再对一次格子
    settle: bool,
    /// 上次发给界面的位置
    shown: Option<[f64; 9]>,
}

impl Worker {
    fn tick(&mut self) -> Duration {
        let app = self.app.clone();
        let st = app.state::<App>();
        if !st.core.lock().unwrap().open {
            self.eye.close();
            return Duration::from_millis(200);
        }
        if self.last_place.elapsed() > Duration::from_millis(400) {
            self.last_place = Instant::now();
            self.watch_window();
        }
        if self.last_save.elapsed() > Duration::from_secs(8) {
            self.last_save = Instant::now();
            save_now(&app);
        }
        let held;
        let (snap, build, view, place, st_now) = {
            let mut c = st.core.lock().unwrap();
            // 正按着鼠标拖东西时别抢：贴住以后鼠标就归蓝图了，游戏会收不到松手
            held = c.view.looking && c.view.mode != "build" && capture::mouse_down();
            let due = !held && c.st != "paused" && c.view.visible && c.want_snap.is_some_and(|t| t <= Instant::now());
            if due {
                c.want_snap = None;
            }
            if std::mem::take(&mut c.want_rescue) && self.rescue_at.elapsed() > Duration::from_secs(4) {
                self.rescue_at = Instant::now();
                self.rescue = true;
            }
            (due, c.view.mode == "build", c.view.clone(), c.place, c.st)
        };
        if st_now == "paused" || !view.visible {
            return Duration::from_millis(150);
        }
        self.watch_mouse();
        if build {
            self.watch_cursor();
        }
        // 只抓游戏窗口时画面里没有蓝图，录屏能拍到蓝图也不碍事；抓整块屏幕就不行
        let blind = view.recordable && !(place.hwnd.is_some() && grab::supported());
        if blind || !(snap || view.looking || view.follow || view.verify) {
            return Duration::from_millis(60);
        }
        let judge = build && view.verify && self.lost_since.is_none() && {
            let t = self.last_check.elapsed();
            t > CHECK_EVERY * 3 || (t > CHECK_EVERY && self.last_move.elapsed() > Duration::from_millis(120))
        };
        let rescue = std::mem::take(&mut self.rescue);
        // 鼠标停稳了，就看一眼它那里的方框：还没贴住就凭它贴，贴住了就凭它修准
        let mouse = self.ground(&place);
        let calm = view.looking || (view.snapped && view.follow && self.lost_since.is_none() && self.rested(REST * 2));
        let look = mouse.is_some() && calm && !held && !self.mouse.done && self.mouse.since.elapsed() > REST && self.mouse.next <= Instant::now();
        let find = snap || rescue || (look && view.looking);
        let shot = match self.eye.next(place.hwnd, place.game, find || judge, mouse.filter(|_| find || look)) {
            Got::New(s) => s,
            Got::Same => return Duration::ZERO,
            Got::Fail => return Duration::from_millis(300),
        };
        if view.recordable && !self.eye.solo() {
            return Duration::from_millis(60);
        }
        if find {
            self.mouse.looked(true);
            self.snap(&shot, if snap { How::Full } else if rescue { How::Rescue } else { How::Wait });
            return Duration::from_millis(10);
        }
        if view.follow {
            self.follow(&shot);
        }
        if look && self.lost_since.is_none() && self.rested(REST) {
            self.mouse.looked(false);
            self.measure(&shot);
        }
        if judge && self.lost_since.is_none() {
            let (h, rev) = {
                let c = st.core.lock().unwrap();
                (c.h, c.edits)
            };
            if let Some(h) = h {
                // 上一次还没查完就下次再说
                if self.send.try_send((shot, h, rev)).is_ok() {
                    self.last_check = Instant::now();
                }
            }
        }
        // 镜头在动就一帧不落地跟；停久了歇着点
        let idle = self.last_move.elapsed();
        if idle < Duration::from_millis(1500) {
            Duration::from_millis(if self.eye.solo() { 0 } else { 12 })
        } else {
            Duration::from_millis(33)
        }
    }

    /// 镜头停下有这么久了
    fn rested(&self, t: Duration) -> bool {
        self.still.is_some_and(|s| s.1.elapsed() > t)
    }

    /// 游戏窗口被移动、缩放、切到后台时跟着变
    fn watch_window(&mut self) {
        let p = find_place(&self.app);
        let on_main = self.app.get_webview_window("main").is_some_and(|w| w.is_focused().unwrap_or(false));
        let st = self.app.state::<App>();
        let mut tr = st.tracker.lock().unwrap();
        let mut c = st.core.lock().unwrap();
        let mut changed = false;
        if p.hwnd.is_some() {
            let old = c.place;
            if p.game.width != old.game.width || p.game.height != old.game.height {
                // 分辨率变了：先按比例放大缩小，再重新贴格子
                let k = p.game.height as f64 / old.game.height.max(1) as f64;
                let m = H3::translate(p.game.width as f64 * 0.5, p.game.height as f64 * 0.5)
                    .mul(&H3::scale(k, k))
                    .mul(&H3::translate(old.game.width as f64 * -0.5, old.game.height as f64 * -0.5));
                c.h = c.h.map(|h| m.mul(&h));
                tr.clear();
                self.glide.clear();
                c.want_anchor = true;
                if old.hwnd.is_some() || c.view.snapped {
                    c.want_snap = Some(Instant::now() + Duration::from_millis(500));
                    c.snap_tries = 4;
                }
                changed = true;
            }
            if p.game != old.game || p.ov_pos != old.ov_pos || p.ov_size != old.ov_size {
                if p.ov_pos != old.ov_pos || p.ov_size != old.ov_size {
                    if let Some(ov) = self.app.get_webview_window("overlay") {
                        let _ = ov.set_position(p.ov_pos);
                        let _ = ov.set_size(p.ov_size);
                    }
                }
                changed = true;
            }
            c.place = p;
        }
        // 切去看别的窗口时把蓝图收起来，免得盖在网页上
        let away = on_main || p.hwnd.is_some_and(|h| !capture::front_is_game_or_self(h));
        if away != (c.st == "paused") {
            c.st = if away { "paused" } else { "ok" };
            changed = true;
        }
        drop(c);
        drop(tr);
        if changed {
            emit_view(&self.app);
        }
    }

    /// 鼠标动没动、是不是停在悬浮窗上
    fn watch_mouse(&mut self) {
        let p = capture::cursor_pos();
        let near = p.zip(self.mouse.at).is_some_and(|(a, b)| (a.0 - b.0).abs().max((a.1 - b.1).abs()) <= 2);
        if near || (p.is_none() && self.mouse.at.is_none()) {
            return;
        }
        // 问窗口状态要等界面线程回话，必须在拿锁之前问完，否则会和界面互相等死
        let panel = p.is_some_and(|(x, y)| {
            ["dock", "legend"].iter().any(|l| {
                self.app.get_webview_window(l).is_some_and(|w| {
                    w.is_visible().unwrap_or(false)
                        && w.outer_position().is_ok_and(|o| w.outer_size().is_ok_and(|s| x >= o.x && y >= o.y && x < o.x + s.width as i32 && y < o.y + s.height as i32))
                })
            })
        });
        self.mouse = Mouse { at: p, panel, ..Mouse::default() };
    }

    /// 鼠标指着的地面，在游戏画面里的像素位置；指着按钮、悬浮窗、别的窗口就是 None
    fn ground(&self, place: &Place) -> Option<(f64, f64)> {
        let (x, y) = self.mouse.at.filter(|_| !self.mouse.panel)?;
        let g = place.game;
        let (p, w, h) = (((x - g.x) as f64, (y - g.y) as f64), g.width as f64, g.height as f64);
        (p.0 >= 0.0 && p.1 >= 0.0 && p.0 < w && p.1 < h && !is_hud(p.0, p.1, w, h)).then_some(p)
    }

    /// 鼠标指着哪一格
    fn watch_cursor(&mut self) {
        let Some((x, y)) = self.mouse.at else { return };
        let hit = {
            let st = self.app.state::<App>();
            let c = st.core.lock().unwrap();
            let g = c.place.game;
            let p = ((x - g.x) as f64, (y - g.y) as f64);
            let (r, k) = (c.rows(), c.cols());
            c.h.and_then(|h| h.inv()).filter(|_| !self.mouse.panel && c.st != "lost").and_then(|i| {
                let q = i.at(p.0, p.1);
                let (cx, cy) = (q.0.floor() as i64, q.1.floor() as i64);
                (cx >= k.0 as i64 && cx < k.1 as i64 && cy >= r.0 as i64 && cy < r.1 as i64).then_some((cx, cy))
            })
        };
        if hit != self.cursor {
            self.cursor = hit;
            let _ = self.app.emit("bp-cursor", hit);
        }
    }

    /// 跟随镜头
    fn follow(&mut self, s: &Shot) {
        let st = self.app.state::<App>();
        let mut tr = st.tracker.lock().unwrap();
        let (h, area, anchor) = {
            let mut c = st.core.lock().unwrap();
            let Some(h) = c.h else { return };
            let a = c.want_anchor || !tr.active();
            c.want_anchor = false;
            (H3::scale(s.s, s.s).mul(&h), c.whole(), a)
        };
        if anchor {
            tr.anchor(&s.g, h);
            self.still = Some((h, Instant::now()));
            self.glide.clear();
            self.lost_since = None;
            drop(tr);
            self.set_state("ok");
            return;
        }
        let (f, pose) = tr.step(&s.g, area);
        let (Some(p), true) = (pose, f != Follow::Lost) else {
            drop(tr);
            self.glide.clear();
            if tr_lost_long(&self.lost_since) {
                self.set_state("lost");
            }
            let since = *self.lost_since.get_or_insert_with(Instant::now);
            // 跟丢一会儿还没回来：凭已铺好的砖重新找
            if since.elapsed() > Duration::from_secs(2) && self.rescue_at.elapsed() > Duration::from_secs(4) && self.rescues < 8 {
                self.rescue_at = Instant::now();
                self.rescues += 1;
                self.rescue = true;
            }
            return;
        };
        if self.lost_since.take().is_some() {
            self.glide.clear();
        }
        self.rescues = 0;
        // 画的时候镜头又往前走了一点，提前补上
        if let Some(c) = tr.camera() {
            self.glide.push(s.at.saturating_duration_since(self.born).as_secs_f64(), &c);
        }
        let next = self.glide.ahead(s.at.elapsed().as_secs_f64() + SHOW_LAG).and_then(|c| tr.pose_of(&c)).unwrap_or(p);
        let (gw, gh) = (s.g.w as f64, s.g.h as f64);
        let back = H3::scale(1.0 / s.s, 1.0 / s.s);
        let mut c = st.core.lock().unwrap();
        let was = c.st;
        c.st = "ok";
        // 很小的晃动不理会，免得蓝图发抖
        if shift_px(&h, &p, gw, gh) > 0.25 {
            c.h = Some(back.mul(&p).normalized());
            self.last_move = Instant::now();
        }
        if self.still.is_none_or(|o| shift_px(&o.0, &p, gw, gh) > 1.0) {
            self.still = Some((p, Instant::now()));
            self.settle = true;
            self.mouse.again();
        }
        let Some(real) = c.h else { return };
        // 停下时回到算准的位置
        let show = if shift_px(&p, &next, gw, gh) > 0.25 { back.mul(&next) } else { real };
        let pose = Pose { m: Some(c.to_css().mul(&show).normalized().0), ..c.pose() };
        drop(c);
        drop(tr);
        let same = |a: &[f64; 9], b: &[f64; 9]| a.iter().zip(b).all(|(x, y)| (x - y).abs() <= 1e-9 * (1.0 + x.abs()));
        if was != "ok" || self.shown.as_ref().zip(pose.m.as_ref()).is_none_or(|(a, b)| !same(a, b)) {
            self.shown = pose.m;
            let _ = self.app.emit("bp-pose", &pose);
        }
        if self.settle && self.rested(Duration::from_millis(350)) {
            self.settle = false;
            self.touch_up(s);
        }
    }

    fn set_state(&self, s: &'static str) {
        let p = {
            let st = self.app.state::<App>();
            let mut c = st.core.lock().unwrap();
            if c.st == s {
                return;
            }
            c.st = s;
            c.pose()
        };
        let _ = self.app.emit("bp-pose", &p);
    }

    /// 蓝图现在贴在哪（缩小后的画面）：(位置, 镜头, 被挪过几次)。还没贴住、被手动拉变形了就是 None
    fn now(&self, s: &Shot) -> Option<(H3, Camera, u64)> {
        let (h, rev) = {
            let st = self.app.state::<App>();
            let c = st.core.lock().unwrap();
            (c.h.filter(|_| c.view.snapped)?, c.edits)
        };
        let hw = H3::scale(s.s, s.s).mul(&h);
        let (cam, rms) = Camera::from_h3(&hw, s.g.w as f64, s.g.h as f64)?;
        (rms < 1.0).then_some((hw, cam, rev))
    }

    /// 鼠标停稳了：拿它那里的方框核对蓝图，差一点就修准，差得多说明贴错了
    fn measure(&mut self, s: &Shot) {
        let (Some(p), Some((hw, cam, rev))) = (&s.near, self.now(s)) else { return };
        let (gw, gh) = (s.g.w as f64, s.g.h as f64);
        let mut cell = mark::near(p, &cam);
        let mut seen = cell.map(|c| c.1);
        // 头一次没看清很常见（鼠标刚停、正在铺）；第二次还不行，再到旁边找：方框可能落在别的格子上，也可能是蓝图贴错了
        if seen.is_none() && self.mouse.looks == 2 {
            seen = mark::seek(p, Prior { pitch: cam.pitch, sd: 0.1 }).into_iter().find(|m| m.strong());
            let at = seen.and_then(|m| cell_of(&m.cam, &hw, gw, gh));
            cell = at.and_then(|q| mark::on(p, &cam, &[(q.0.round(), q.1.round())], 2.0));
        }
        let Some(m) = cell.map(|c| c.1).or(seen) else { return };
        self.mouse.done = true;
        let mid = m.cam.h3(gw, gh).at(0.5, 0.5);
        let what = compare(&m.cam, &cam, mid, gw, gh);
        if !matches!(what, Fits::Same(d) if d < 0.34) {
            self.odd(what, cell_of(&m.cam, &hw, gw, gh));
            return;
        }
        if self.clash.take().is_some_and(|c| c.told) {
            self.hush();
        }
        let Some((cell, m)) = cell else { return };
        self.settle = false;
        let id = (cell.0 as i64, cell.1 as i64);
        let mut pins = corners(&hw, &m.cam, id, gw, gh);
        // 旁边有看得清的线就一起记，远处更准
        if let Some(l) = fit_lines(&s.g, &Edges::new(&thin_lines(&s.g, p.at)), m.cam, p.at).filter(|l| l.sure > 0.6 && m.off(&l.cam, gw, gh) < 0.12) {
            let c = Camera { tx: l.cam.tx + cell.0, ty: l.cam.ty + cell.1, ..l.cam };
            pins.extend(around(&hw, &c, cell, &[3.0, 6.0], Trust::LINES, gw, gh));
        }
        self.mend(s, rev, Spot::Cell(id.0, id.1), pins, cell);
    }

    /// 方框和蓝图对不上。换个地方又看到一次一样的，才当真。at 是那一格在蓝图里的位置
    fn odd(&mut self, what: Fits, at: Option<(f64, f64)>) {
        let (Some(q), Some(here)) = (at, self.mouse.at) else { return };
        let st = self.app.state::<App>();
        let b = st.core.lock().unwrap().whole();
        if q.0 < b.0 - 1.0 || q.1 < b.1 - 1.0 || q.0 > b.2 || q.1 > b.3 {
            return; // 在蓝图外面，不碍事
        }
        let part = (q.0 - q.0.floor(), q.1 - q.1.floor());
        let old = self.clash.take();
        let sure = old.is_some_and(|c| {
            let d = |a: f64, b: f64| (a - b - (a - b).round()).abs();
            (c.at.0 - here.0).abs().max((c.at.1 - here.1).abs()) > 12
                && match (c.what, what) {
                    (Fits::Same(_), Fits::Same(_)) => d(c.part.0, part.0).max(d(c.part.1, part.1)) < 0.15,
                    (a, b) => a == b,
                }
        });
        let told = old.is_some_and(|c| c.told);
        self.clash = Some(Clash { at: here, what, part, told: told || sure });
        if !sure || told {
            return;
        }
        {
            let mut c = st.core.lock().unwrap();
            let how = match what {
                Fits::Same(_) => {
                    // 同一层地面，只是贴偏了：重新贴
                    self.clash = None;
                    c.want_snap = Some(Instant::now());
                    c.snap_tries = 1;
                    return;
                }
                Fits::Layer(z) => format!("比蓝图{}{}层，格子对不上", if z > 0 { "高" } else { "低" }, ["", "一", "两", "三"][z.unsigned_abs().min(3) as usize]),
                Fits::Odd => "和蓝图的格子对不上".into(),
            };
            c.say("warn", format!("鼠标这里的地{how}。要铺在这里就按 F7 重新贴。"));
        }
        emit_view(&self.app);
    }

    /// 刚才那句提醒不用再说了
    fn hush(&self) {
        self.app.state::<App>().core.lock().unwrap().say("info", "");
        emit_view(&self.app);
    }

    /// 记下新量的格点；看得出差别就把蓝图修准
    fn mend(&mut self, s: &Shot, rev: u64, spot: Spot, pins: Vec<Pin>, eye: (f64, f64)) {
        let (gw, gh) = (s.g.w as f64, s.g.h as f64);
        let p = {
            let st = self.app.state::<App>();
            let mut tr = st.tracker.lock().unwrap();
            let mut c = st.core.lock().unwrap();
            // 量的过程中用户又动了蓝图，就不算
            let Some(h) = c.h.filter(|_| c.edits == rev && tr.active()) else { return };
            tr.pins.add(spot, pins);
            let Some((m, d)) = tr.pins.solve(&H3::scale(s.s, s.s).mul(&h), eye, gw, gh) else { return };
            if !(0.02..0.5).contains(&d) {
                return;
            }
            tr.correct(&s.g, &m, d > 0.08);
            let new = h.mul(&m).normalized();
            c.h = Some(new);
            // 是蓝图自己挪的，不算镜头动了
            self.still = self.still.map(|o| (H3::scale(s.s, s.s).mul(&new), o.1));
            c.pose()
        };
        self.glide.clear();
        self.shown = p.m;
        let _ = self.app.emit("bp-pose", &p);
    }

    /// 镜头停稳后，鼠标那里又没有方框可看：用地上的砖缝、网格线把误差修掉
    fn touch_up(&mut self, s: &Shot) {
        let Some((hw, cam, rev)) = self.now(s) else { return };
        let (gw, gh) = (s.g.w as f64, s.g.h as f64);
        let (place, b) = {
            let st = self.app.state::<App>();
            let c = st.core.lock().unwrap();
            (c.place, c.whole())
        };
        // 鼠标附近有游戏画的网格线就按线对，雪地上也准
        let at = self.ground(&place).map(|p| (p.0 * s.s, p.1 * s.s));
        if let Some((f, l)) = at.and_then(|f| fit_lines(&s.g, &Edges::new(&thin_lines(&s.g, f)), cam, f).filter(|l| l.sure > 0.6).map(|l| (f, l))) {
            if !matches!(compare(&l.cam, &cam, f, gw, gh), Fits::Same(d) if d < 0.34) {
                return;
            }
            let Some(q) = hw.inv().map(|i| i.at(f.0, f.1)) else { return };
            let q = (q.0.floor(), q.1.floor());
            self.mend(s, rev, Spot::Cell(q.0 as i64, q.1 as i64), around(&hw, &l.cam, q, &[2.0, 5.0], Trust::LINES, gw, gh), q);
            return;
        }
        let Some(raw) = hw.inv().map(|i| i.at(gw * 0.5, gh * 0.45)) else { return };
        // 优先用蓝图范围里的地面（平的）；蓝图不在画面里就用画面中间
        let mid = (raw.0.clamp(b.0, b.2), raw.1.clamp(b.1, b.3));
        let q = hw.at(mid.0, mid.1);
        let mid = if hw.w(mid.0, mid.1) > 0.05 && q.0 > gw * 0.1 && q.0 < gw * 0.9 && q.1 > gh * 0.12 && q.1 < gh * 0.75 { mid } else { raw };
        let e = Edges::new(&s.g);
        // 已经铺了一大片：用整个画面的砖缝，连角度一起修；不然看蓝图附近的
        let new = snap::settle(&s.g, &e, cam).or_else(|| {
            let r = refine(&e, cam, &Region::around(mid, 8), 0.04);
            let q = r.cam.h3(gw, gh).at(mid.0, mid.1);
            // 看得见的线太少，说明贴的是花印、台阶，宁可不动
            (r.score > 0.6 && support(&e, &r.cam, q, 3) >= 0.4).then_some(r.cam)
        });
        let Some(new) = new else { return };
        self.mend(s, rev, Spot::Wide, around(&hw, &new, mid, &[4.0, 10.0], Trust::WIDE, gw, gh), mid);
    }

    /// 从画面里认格子，把蓝图贴上去
    fn snap(&mut self, s: &Shot, how: How) {
        let st = self.app.state::<App>();
        let (h, bp, area, status, rev, place, snapped, hand) = {
            let c = st.core.lock().unwrap();
            let (Some(h), Some(bp)) = (c.h, c.bp.clone()) else { return };
            (h, bp, c.area(), c.mem.status.clone(), c.edits, c.place, c.view.snapped, c.by_hand)
        };
        let (gw, gh) = (s.g.w as f64, s.g.h as f64);
        let mid_cell = ((area.0 + area.2) * 0.5, (area.1 + area.3) * 0.5);
        let mid = h.at(mid_cell.0, mid_cell.1);
        let e = Edges::new(&s.g);
        // 先看鼠标那里的方框：雪地上看不见网格线，方框也清清楚楚
        let mut found = None;
        if let Some(p) = &s.near {
            let marks = mark::seek(p, Prior::default());
            if let Some(f) = from_marks(&s.g, &e, &marks, p.at) {
                let twice = self.hunch.is_some_and(|c| marks[0].off(&c, gw, gh) < 0.1);
                if f.sure > 0.0 || twice {
                    found = Some((f.cam, p.at, if f.sure > 0.0 { Trust::LINES } else { Trust::MARK }));
                } else {
                    // 旁边没有线作证，马上再看一次
                    self.hunch = Some(f.cam);
                    self.mouse.next = Instant::now() + Duration::from_millis(60);
                    if how == How::Full {
                        st.core.lock().unwrap().want_snap = Some(Instant::now() + Duration::from_millis(400));
                    }
                    if how != How::Rescue {
                        return;
                    }
                }
            } else {
                self.hunch = None;
            }
        }
        if found.is_none() && how != How::Wait {
            let safe = |p: (f64, f64)| ((p.0 * s.s).clamp(gw * 0.18, gw * 0.82), (p.1 * s.s).clamp(gh * 0.24, gh * 0.62));
            // 游戏只在鼠标附近画线，鼠标指着地面就先看那里
            let mut foci: Vec<_> = self.ground(&place).map(|p| (p.0 * s.s, p.1 * s.s)).into_iter().collect();
            foci.push(safe(mid));
            foci.extend([(0.5, 0.45), (0.3, 0.4), (0.7, 0.4), (0.5, 0.6)].map(|p| (gw * p.0, gh * p.1)));
            // 已经贴着的话，现在的位置也参加比较，不会被花纹带跑
            let now = Camera::from_h3(&H3::scale(s.s, s.s).mul(&h), gw, gh).filter(|_| snapped && how == How::Full).map(|c| c.0);
            found = detect_any(&s.g, &e, &foci, now).map(|f| (f.cam, foci[0], Trust::WIDE));
        }
        let Some((cam, at, trust)) = found else {
            if how == How::Full {
                self.missed();
            }
            return;
        };
        let grid = H3::scale(1.0 / s.s, 1.0 / s.s).mul(&cam.h3(gw, gh));
        let done = status.iter().filter(|v| **v == CORRECT).count();
        let back = if done >= 8 { s.px.as_ref().and_then(|p| locate(&bp, &status, &grid, &p.rgba(), s.w, s.h)) } else { None };
        if how == How::Rescue && back.is_none() {
            return;
        }
        let new = match &back {
            Some((m, _)) => grid.mul(m),
            None => nearest(&grid, &h, mid_cell),
        };
        // 四个角是用户自己对的：只帮着对齐，不另外挑地方
        if hand && how == How::Wait && back.is_none() && !close(&h, &new, mid_cell) {
            return;
        }
        let v = {
            let mut tr = st.tracker.lock().unwrap();
            let mut c = st.core.lock().unwrap();
            if c.edits != rev {
                return; // 认的过程中用户又动了蓝图
            }
            let hw = H3::scale(s.s, s.s).mul(&new);
            c.h = Some(new.normalized());
            c.found();
            c.st = "ok";
            tr.anchor(&s.g, hw);
            if let Some(i) = hw.inv() {
                tr.pins.start(i.at(at.0, at.1), trust);
            }
            if back.is_some() {
                c.say("ok", format!("找到上次铺的位置了，已经铺好 {done} 块，接着铺吧。"));
            } else if done >= 8 {
                c.say("warn", "贴住格子了，但没认出上次铺到哪。把镜头对着已经铺好的部分再点一次「贴合格子」，或直接拖到位。");
            } else if c.view.mode == "build" {
                c.say("ok", "已贴住游戏格子。");
            } else {
                c.say("ok", "已贴住游戏格子。拖到要铺的地方，再点「开始铺砖」。");
            }
            c.view.clone()
        };
        self.glide.clear();
        self.still = None;
        self.shown = None;
        self.lost_since = None;
        self.rescues = 0;
        self.hunch = None;
        self.clash = None;
        self.mouse.again();
        apply_windows(&self.app, &v);
        emit_view(&self.app);
    }

    /// 这次没认出来：过一会儿再试；试够了就等鼠标停到空地上
    fn missed(&mut self) {
        let v = {
            let st = self.app.state::<App>();
            let mut c = st.core.lock().unwrap();
            if c.snap_tries > 0 {
                c.snap_tries -= 1;
                // 越试越慢，留出空来看鼠标那里的方框
                c.want_snap = Some(Instant::now() + Duration::from_millis(600 + 500 * 6u64.saturating_sub(c.snap_tries as u64)));
                // 界面切换、提示弹窗挡一下很常见，先不急着提醒
                if c.snap_tries != 5 {
                    return;
                }
                c.say("info", format!("还没看清格子。{HOW}"));
            } else if c.view.snapped {
                // 本来就贴着，只是想重新贴：维持原样
                c.view.looking = false;
                c.say("warn", format!("没认出格子，蓝图还在原来的位置。{HOW}再按 F7。"));
            } else {
                c.say("warn", format!("还没贴住格子。{HOW}实在不行就点「手动对四角」。"));
            }
            c.view.clone()
        };
        apply_windows(&self.app, &v);
        emit_view(&self.app);
    }
}

/// 查对错。h 是这张画面里蓝图的位置，rev 是当时蓝图被挪过几次
fn check(app: &AppHandle, s: &Shot, h: H3, rev: u64) {
    let Some(px) = &s.px else { return };
    let st = app.state::<App>();
    let (bp, ck, r, mut light, loose) = {
        let c = st.core.lock().unwrap();
        let (Some(bp), Some(ck)) = (c.bp.clone(), c.checker.clone()) else { return };
        (bp, ck, c.rows(), c.light.clone(), c.view.loose)
    };
    let mut raw = ck.check(&bp, &h, &px.rgba(), s.w, s.h, r.0, r.1, &mut light, loose);
    if !raw.ready {
        return;
    }
    let p = {
        let mut c = st.core.lock().unwrap();
        if c.edits != rev || c.bp.as_ref().map_or(true, |b| !std::sync::Arc::ptr_eq(b, &bp)) {
            return;
        }
        // 铺好的砖突然大片「变脸」：多半是位置跟偏了，不能拿来判对错
        if c.moved && c.mem.broken(&raw) {
            c.mem = Default::default();
        }
        c.moved = false;
        if c.mem.broken(&raw) {
            c.want_rescue = true;
            return;
        }
        let before = c.mem.status.clone();
        c.light = light;
        c.mem.merge(&mut raw, &bp);
        if before == c.mem.status {
            return;
        }
        c.dirty = true;
        c.progress()
    };
    let _ = app.emit("bp-progress", &p);
}

/// 量到的那一格（左上角）落在蓝图格子的哪个位置
fn cell_of(m: &Camera, hw: &H3, w: f64, h: f64) -> Option<(f64, f64)> {
    let p = m.h3(w, h).at(0.5, 0.5);
    let q = hw.inv()?.at(p.0, p.1);
    Some((q.0 - 0.5, q.1 - 0.5))
}

fn tr_lost_long(since: &Option<Instant>) -> bool {
    since.is_some_and(|t| t.elapsed() > Duration::from_millis(350))
}

/// 画面上看得到的地面最多移动了多少像素。按画面取点，蓝图跑到画面外也算得准
fn shift_px(a: &H3, b: &H3, w: f64, h: f64) -> f64 {
    let Some(i) = a.inv() else { return f64::MAX };
    let mut m: f64 = 0.0;
    for x in 0..=4 {
        for y in 0..=3 {
            let p = (w * (0.1 + 0.2 * x as f64), h * (0.15 + 0.2 * y as f64));
            let c = i.at(p.0, p.1);
            let q = b.at(c.0, c.1);
            m = m.max((p.0 - q.0).hypot(p.1 - q.1));
        }
    }
    m
}

/// 两个位置是不是差不多：没差到一格，方向、大小也接近
fn close(a: &H3, b: &H3, mid: (f64, f64)) -> bool {
    let arm = |m: &H3| {
        let (p, q) = (m.at(mid.0 - 2.0, mid.1), m.at(mid.0 + 2.0, mid.1));
        (m.at(mid.0, mid.1), (q.0 - p.0, q.1 - p.1))
    };
    let ((p, u), (q, v)) = (arm(a), arm(b));
    let (l, k) = (u.0.hypot(u.1), v.0.hypot(v.1));
    let turn = (u.0 * v.1 - u.1 * v.0).atan2(u.0 * v.0 + u.1 * v.1).abs();
    (p.0 - q.0).hypot(p.1 - q.1) < k * 0.25 * 0.75 && turn < 0.25 && (l / k).ln().abs() < 0.2
}

/// 在认出来的格子上，选离蓝图当前位置最近的整格（方向也取最接近的）
fn nearest(grid: &H3, h: &H3, mid: (f64, f64)) -> H3 {
    let dir = |m: &H3| {
        let (a, b) = (m.at(mid.0, mid.1), m.at(mid.0 + 1.0, mid.1));
        (b.1 - a.1).atan2(b.0 - a.0)
    };
    let p = h.at(mid.0, mid.1);
    let want = dir(h);
    let mut best = (f64::MAX, *grid);
    for k in 0..4 {
        let g = grid.mul(&turn(k));
        let Some(i) = g.inv() else { continue };
        let q = i.at(p.0, p.1);
        let m = g.mul(&H3::translate((q.0 - mid.0).round(), (q.1 - mid.1).round()));
        let d = (dir(&m) - want + std::f64::consts::PI).rem_euclid(std::f64::consts::TAU) - std::f64::consts::PI;
        if d.abs() < best.0 {
            best = (d.abs(), m);
        }
    }
    best.1
}
