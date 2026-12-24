//! 后台线程：截图、贴合格子、跟随镜头、检查对错。界面只负责画。

use crate::{capture, emit_view, find_place, save_now, App};
use blueprint_core::geom::{is_hud, Camera, H3};
use blueprint_core::img::Gray;
use blueprint_core::locate::{locate, turn};
use blueprint_core::snap::{detect_any, fit_lines, refine, support, thin_lines, Edges, Region, Snap, WORK_H};
use blueprint_core::track::{Follow, Frame};
use blueprint_core::verify::CORRECT;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};

const CHECK_EVERY: Duration = Duration::from_millis(550);

pub fn start(app: AppHandle) {
    std::thread::spawn(move || {
        let mut w = Worker {
            app,
            last_place: Instant::now(),
            last_check: Instant::now(),
            last_save: Instant::now(),
            last_move: Instant::now(),
            lost_since: None,
            rescue_at: Instant::now(),
            rescues: 0,
            cursor: None,
            settle: false,
        };
        loop {
            let t = Instant::now();
            let rest = w.tick();
            std::thread::sleep(rest.saturating_sub(t.elapsed()).max(Duration::from_millis(8)));
        }
    });
}

struct Shot {
    rgba: Vec<u8>,
    w: usize,
    h: usize,
    g: Gray,
    /// 识别画面 = 原画面 × s
    s: f64,
}

struct Worker {
    app: AppHandle,
    last_place: Instant,
    last_check: Instant,
    last_save: Instant,
    last_move: Instant,
    lost_since: Option<Instant>,
    rescue_at: Instant,
    rescues: u32,
    cursor: Option<(i64, i64)>,
    /// 镜头刚停下，趁静止再对一次格子
    settle: bool,
}

impl Worker {
    fn tick(&mut self) -> Duration {
        let app = self.app.clone();
        let st = app.state::<App>();
        if !st.core.lock().unwrap().open {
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
        let (snap, build, view, rect, st_now) = {
            let mut c = st.core.lock().unwrap();
            let due = c.st != "paused" && c.view.visible && c.want_snap.is_some_and(|t| t <= Instant::now());
            if due {
                c.want_snap = None;
            }
            (due, c.view.mode == "build", c.view.clone(), c.place.game, c.st)
        };
        if st_now == "paused" || !view.visible {
            return Duration::from_millis(150);
        }
        if build {
            self.watch_cursor();
        }
        let active = !view.recordable && (view.follow || view.verify);
        if view.recordable || !(snap || active) {
            return Duration::from_millis(60);
        }
        let Some(shot) = grab(rect) else { return Duration::from_millis(300) };
        if snap {
            self.snap(&shot, false);
            return Duration::from_millis(10);
        }
        let moving = view.follow && self.follow(&shot);
        let due = self.last_check.elapsed() > CHECK_EVERY;
        if build && view.verify && due && self.lost_since.is_none() && (!moving || self.last_check.elapsed() > CHECK_EVERY * 3) {
            self.last_check = Instant::now();
            self.check(&shot);
        }
        if self.last_move.elapsed() < Duration::from_millis(1500) {
            Duration::from_millis(45)
        } else {
            Duration::from_millis(90)
        }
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

    /// 鼠标指着哪一格
    fn watch_cursor(&mut self) {
        let Some((x, y)) = capture::cursor_pos() else { return };
        // 问窗口状态要等界面线程回话，必须在拿锁之前问完，否则会和界面互相等死
        let on_panel = ["dock", "legend"].iter().any(|l| {
            self.app.get_webview_window(l).is_some_and(|w| {
                w.is_visible().unwrap_or(false)
                    && w.outer_position().is_ok_and(|o| w.outer_size().is_ok_and(|s| x >= o.x && y >= o.y && x < o.x + s.width as i32 && y < o.y + s.height as i32))
            })
        });
        let hit = {
            let st = self.app.state::<App>();
            let c = st.core.lock().unwrap();
            let g = c.place.game;
            let p = ((x - g.x) as f64, (y - g.y) as f64);
            let (r, k) = (c.rows(), c.cols());
            c.h.and_then(|h| h.inv()).filter(|_| !on_panel && c.st != "lost").and_then(|i| {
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

    /// 跟随镜头。返回这一帧镜头是否在动。
    fn follow(&mut self, s: &Shot) -> bool {
        let st = self.app.state::<App>();
        let mut tr = st.tracker.lock().unwrap();
        let (h, area, anchor) = {
            let mut c = st.core.lock().unwrap();
            let Some(h) = c.h else { return false };
            let a = c.want_anchor || !tr.active();
            c.want_anchor = false;
            (H3::scale(s.s, s.s).mul(&h), c.whole(), a)
        };
        if anchor {
            tr.anchor(Frame::new(&s.g), h);
            self.lost_since = None;
            self.set_state("ok");
            return false;
        }
        if tr.still(&s.g) {
            if self.settle && self.last_move.elapsed() > Duration::from_millis(350) {
                self.settle = false;
                drop(tr);
                self.touch_up(s);
            }
            return false;
        }
        let (f, pose) = tr.step(Frame::new(&s.g), area);
        match (f, pose) {
            (Follow::Lost, _) | (_, None) => {
                drop(tr);
                if tr_lost_long(&self.lost_since) {
                    self.set_state("lost");
                }
                let since = *self.lost_since.get_or_insert_with(Instant::now);
                // 跟丢一会儿还没回来：凭已铺好的砖重新找
                if since.elapsed() > Duration::from_secs(2) && self.rescue_at.elapsed() > Duration::from_secs(4) && self.rescues < 8 {
                    self.rescue_at = Instant::now();
                    self.rescues += 1;
                    self.snap(s, true);
                }
                true
            }
            (_, Some(p)) => {
                let moved = shift_px(&h, &p, s.g.w as f64, s.g.h as f64);
                let mut c = st.core.lock().unwrap();
                // 很小的晃动不理会，免得蓝图发抖
                let real = moved > 0.7;
                if real {
                    c.h = Some(H3::scale(1.0 / s.s, 1.0 / s.s).mul(&p).normalized());
                    self.last_move = Instant::now();
                    self.settle = true;
                }
                let was_lost = self.lost_since.take().is_some();
                self.rescues = 0;
                c.st = "ok";
                let pose = c.pose();
                drop(c);
                drop(tr);
                if real || was_lost {
                    let _ = self.app.emit("bp-pose", &pose);
                }
                real
            }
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

    /// 镜头停稳后，用地上的砖缝/网格线把误差修掉
    fn touch_up(&mut self, s: &Shot) {
        let mouse = capture::cursor_pos();
        let st = self.app.state::<App>();
        let mut tr = st.tracker.lock().unwrap();
        let mut c = st.core.lock().unwrap();
        if !c.view.snapped {
            return;
        }
        let Some(h) = c.h else { return };
        let hw = H3::scale(s.s, s.s).mul(&h);
        let (gw, gh) = (s.g.w as f64, s.g.h as f64);
        let Some((cam, rms)) = Camera::from_h3(&hw, gw, gh) else { return };
        if rms > 3.0 {
            return;
        }
        let Some(inv) = hw.inv() else { return };
        let raw = inv.at(gw * 0.5, gh * 0.45);
        // 优先用蓝图范围里的地面（平的）；蓝图不在画面里就用画面中间
        let b = c.whole();
        let mid = (raw.0.clamp(b.0, b.2), raw.1.clamp(b.1, b.3));
        let q = hw.at(mid.0, mid.1);
        let mid = if hw.w(mid.0, mid.1) > 0.05 && q.0 > gw * 0.1 && q.0 < gw * 0.9 && q.1 > gh * 0.12 && q.1 < gh * 0.75 { mid } else { raw };
        // 光标附近有游戏画的网格线就按线对，雪地上也准；没有再看砖缝
        let place = c.place.game;
        let at = mouse.map(|(x, y)| ((x - place.x) as f64 * s.s, (y - place.y) as f64 * s.s)).filter(|p| !is_hud(p.0, p.1, gw, gh));
        let lines = at.and_then(|f| fit_lines(&s.g, &Edges::new(&thin_lines(&s.g, f)), cam, f));
        let snap = lines.unwrap_or_else(|| {
            let e = Edges::new(&s.g);
            let r = refine(&e, cam, &Region::around(mid, 8), 0.04);
            let q = r.cam.h3(gw, gh).at(mid.0, mid.1);
            // 看得见的线太少，说明贴的是花印、台阶，宁可不动
            if support(&e, &r.cam, q, 3) < 0.4 { Snap { score: 0.0, ..r } } else { r }
        });
        let new = snap.cam.h3(gw, gh);
        let d = shift_px(&hw, &new, gw, gh);
        // 只接受小修正；修正太大说明认错了线
        let cell = gh * 0.05;
        if snap.score > 0.6 && d > 0.4 && d < cell * 0.22 {
            if let Some(hi) = hw.inv() {
                let m = hi.mul(&new).normalized();
                tr.shift(&m);
                c.h = Some(H3::scale(1.0 / s.s, 1.0 / s.s).mul(&new).normalized());
                let p = c.pose();
                drop(c);
                drop(tr);
                let _ = self.app.emit("bp-pose", &p);
            }
        }
    }

    /// 从画面里认格子，把蓝图贴上去。rescue：跟丢后的自救，只有认回原位才算数。
    fn snap(&mut self, s: &Shot, rescue: bool) {
        let st = self.app.state::<App>();
        let (h, bp, area, status, rev, place) = {
            let c = st.core.lock().unwrap();
            let (Some(h), Some(bp)) = (c.h, c.bp.clone()) else { return };
            (h, bp, c.area(), c.mem.status.clone(), c.edits, c.place)
        };
        let (gw, gh) = (s.g.w as f64, s.g.h as f64);
        let mid_cell = ((area.0 + area.2) * 0.5, (area.1 + area.3) * 0.5);
        let mid = h.at(mid_cell.0, mid_cell.1);
        let safe = |p: (f64, f64)| ((p.0 * s.s).clamp(gw * 0.18, gw * 0.82), (p.1 * s.s).clamp(gh * 0.24, gh * 0.62));
        let mut foci = vec![safe(mid)];
        if let Some((x, y)) = capture::cursor_pos() {
            foci.push(safe(((x - place.game.x) as f64, (y - place.game.y) as f64)));
        }
        foci.extend([(0.5, 0.45), (0.3, 0.4), (0.7, 0.4), (0.5, 0.6)].map(|p| (gw * p.0, gh * p.1)));
        let e = Edges::new(&s.g);
        let found = detect_any(&s.g, &e, &foci, None);
        let Some(found) = found else {
            if !rescue {
                let mut c = st.core.lock().unwrap();
                if c.snap_tries > 0 {
                    c.snap_tries -= 1;
                    c.want_snap = Some(Instant::now() + Duration::from_millis(600));
                    // 游戏只在鼠标附近画网格，点完按钮鼠标还停在面板上时看不到
                    if c.snap_tries == 5 {
                        c.say("info", "还没看清格子。把鼠标移到要铺的空地上停一下，会自动贴上。");
                        drop(c);
                        emit_view(&self.app);
                    }
                    return;
                }
                c.say("warn", "没认出格子。把鼠标停在要铺的空地上，等游戏显示出网格，再按 F7。也可以拖四个角手动对。");
                drop(c);
                emit_view(&self.app);
            }
            return;
        };
        let grid = H3::scale(1.0 / s.s, 1.0 / s.s).mul(&found.cam.h3(gw, gh));
        let done = status.iter().filter(|v| **v == CORRECT).count();
        let back = if done >= 8 { locate(&bp, &status, &grid, &s.rgba, s.w, s.h) } else { None };
        if rescue && back.is_none() {
            return;
        }
        let new = match &back {
            Some((m, _)) => grid.mul(m),
            None => nearest(&grid, &h, mid_cell),
        };
        let mut tr = st.tracker.lock().unwrap();
        let mut c = st.core.lock().unwrap();
        if c.edits != rev {
            return; // 认的过程中用户又动了蓝图
        }
        c.h = Some(new.normalized());
        c.view.snapped = true;
        c.st = "ok";
        tr.anchor(Frame::new(&s.g), H3::scale(s.s, s.s).mul(&new));
        self.lost_since = None;
        self.rescues = 0;
        if back.is_some() {
            c.say("ok", format!("找到上次铺的位置了，已经铺好 {done} 块，接着铺吧。"));
        } else if done >= 8 {
            c.say("warn", "贴住格子了，但没认出上次铺到哪。把镜头对着已经铺好的部分再点一次「贴合格子」，或直接拖到位。");
        } else if c.view.mode == "build" {
            c.say("ok", "已贴住游戏格子。");
        } else {
            c.say("ok", "已贴住游戏格子。拖到要铺的地方，再点「开始铺砖」。");
        }
        drop(c);
        drop(tr);
        emit_view(&self.app);
    }

    fn check(&mut self, s: &Shot) {
        let st = self.app.state::<App>();
        let (bp, ck, h, r, mut light, loose, rev) = {
            let c = st.core.lock().unwrap();
            let (Some(bp), Some(ck), Some(h)) = (c.bp.clone(), c.checker.clone(), c.h) else { return };
            (bp, ck, h, c.rows(), c.light.clone(), c.view.loose, c.edits)
        };
        let mut raw = ck.check(&bp, &h, &s.rgba, s.w, s.h, r.0, r.1, &mut light, loose);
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
                drop(c);
                if self.rescue_at.elapsed() > Duration::from_secs(4) {
                    self.rescue_at = Instant::now();
                    self.snap(s, true);
                }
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
        let _ = self.app.emit("bp-progress", &p);
    }
}

fn tr_lost_long(since: &Option<Instant>) -> bool {
    since.is_some_and(|t| t.elapsed() > Duration::from_millis(350))
}

fn grab(rect: capture::ScreenRect) -> Option<Shot> {
    let rgba = capture::capture_region_rgba(rect).ok()?;
    let (w, h) = (rect.width as usize, rect.height as usize);
    let (g, s) = Gray::from_rgba(&rgba, w, h, WORK_H);
    Some(Shot { rgba, w, h, g, s })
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
