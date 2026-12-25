//! 网格吸附：从画面里找出游戏地面的格子（白色网格线或砖缝都行），算出真实镜头。

use crate::geom::{is_hud, slack, solve5, Camera, H3};
use crate::img::Gray;
use crate::mark::Mark;

/// 识别时统一缩到的画面高度
pub const WORK_H: usize = 720;

pub struct Edges {
    pub w: usize,
    pub h: usize,
    gx: Vec<f32>,
    gy: Vec<f32>,
}

const CAP: f32 = 12.0;
/// 低于这个清晰度就当没找到，不硬贴
pub const MIN_SCORE: f64 = 0.5;

impl Edges {
    pub fn new(g: &Gray) -> Self {
        let (w, h) = (g.w, g.h);
        let mut gx = vec![0.0; w * h];
        let mut gy = vec![0.0; w * h];
        for y in 1..h.saturating_sub(1) {
            for x in 1..w - 1 {
                let i = y * w + x;
                gx[i] = (g.d[i + 1] - g.d[i - 1]) * 0.5 + (g.d[i + 1 + w] - g.d[i - 1 + w] + g.d[i + 1 - w] - g.d[i - 1 - w]) * 0.25;
                gy[i] = (g.d[i + w] - g.d[i - w]) * 0.5 + (g.d[i + w + 1] - g.d[i - w + 1] + g.d[i + w - 1] - g.d[i - w - 1]) * 0.25;
            }
        }
        Edges { w, h, gx, gy }
    }
    #[inline]
    fn line_at(&self, x: f64, y: f64, nx: f32, ny: f32) -> Option<f32> {
        if !(x >= 1.0 && y >= 1.0) || x >= (self.w - 2) as f64 || y >= (self.h - 2) as f64 {
            return None;
        }
        let i = (y + 0.5) as usize * self.w + (x + 0.5) as usize;
        let (a, b) = (self.gx[i], self.gy[i]);
        Some((((a * nx + b * ny).abs() - 0.8 * (a * ny - b * nx).abs()).max(0.0)).min(CAP))
    }
    /// 线中心两侧各看一点：砖缝（单侧突变）和网格白线（细亮线）都会在正中取到最大
    #[inline]
    fn line(&self, x: f64, y: f64, nx: f64, ny: f64) -> Option<f32> {
        let (fx, fy) = (nx as f32, ny as f32);
        let a = self.line_at(x, y, fx, fy)?;
        let b = self.line_at(x + nx * 1.3, y + ny * 1.3, fx, fy)?;
        let c = self.line_at(x - nx * 1.3, y - ny * 1.3, fx, fy)?;
        Some((a + b + c) / 3.0)
    }
}

/// 只留下「比两边都亮的细线」。游戏的网格线都是这样，哪怕在雪地上只亮一两级；
/// 花印、云雾、台阶只有单侧突变，会被滤掉。强弱按 focus 附近的情况拉平，淡线也够看。
pub fn thin_lines(g: &Gray, focus: (f64, f64)) -> Gray {
    let (w, h) = (g.w, g.h);
    let mut o = Gray::new(w, h);
    const D: usize = 3;
    if w <= 2 * D || h <= 2 * D {
        return o;
    }
    let dirs = [D as isize, (D * w) as isize, (2 * w + 2) as isize, (2 * w) as isize - 2];
    for y in D..h - D {
        for x in D..w - D {
            let i = y * w + x;
            let c = (g.d[i] * 2.0 + g.d[i - 1] + g.d[i + 1] + g.d[i - w] + g.d[i + w]) / 6.0;
            let v = dirs.iter().map(|d| c - g.d[(i as isize - d) as usize].max(g.d[(i as isize + d) as usize])).fold(0.0f32, f32::max);
            o.d[i] = v;
        }
    }
    let r = (h / 6) as isize;
    let (fx, fy) = (focus.0 as isize, focus.1 as isize);
    let mut v = Vec::new();
    for y in (fy - r).max(0)..(fy + r).min(h as isize) {
        for x in ((fx - r).max(0)..(fx + r).min(w as isize)).step_by(2) {
            v.push(o.d[y as usize * w + x as usize]);
        }
    }
    v.sort_by(|a, b| a.total_cmp(b));
    let cap = v.get(v.len() * 96 / 100).copied().unwrap_or(1.0).clamp(0.4, 20.0);
    for a in &mut o.d {
        *a = a.min(cap) / cap * 24.0;
    }
    o
}

/// 参与打分的格子范围（格子坐标）
#[derive(Debug, Clone, Copy)]
pub struct Region {
    pub x0: i32,
    pub y0: i32,
    pub x1: i32,
    pub y1: i32,
}

impl Region {
    pub fn around(c: (f64, f64), r: i32) -> Self {
        let (x, y) = (c.0.round() as i32, c.1.round() as i32);
        Region { x0: x - r, y0: y - r, x1: x + r, y1: y + r }
    }
}

/// 线上能量 与 线间能量；offset 用于检查半格
fn lattice(e: &Edges, h: &H3, rg: &Region, off: (f64, f64), step: i32) -> (f64, usize) {
    let (mut s, mut n) = (0.0f64, 0usize);
    const K: usize = 5;
    for dir in 0..2 {
        let (a0, a1, b0, b1) = if dir == 0 { (rg.x0, rg.x1, rg.y0, rg.y1) } else { (rg.y0, rg.y1, rg.x0, rg.x1) };
        let o = if dir == 0 { off.0 } else { off.1 };
        let mut a = a0;
        while a <= a1 {
            let la = a as f64 + o;
            for b in b0..b1 {
                let g = |t: f64| if dir == 0 { (la, b as f64 + t) } else { (b as f64 + t, la) };
                let (p, q) = (g(0.0), g(1.0));
                if h.w(p.0, p.1) <= 1e-6 || h.w(q.0, q.1) <= 1e-6 {
                    continue;
                }
                let (p, q) = (h.at(p.0, p.1), h.at(q.0, q.1));
                let (dx, dy) = (q.0 - p.0, q.1 - p.1);
                let l = dx.hypot(dy);
                if l < 5.0 || l > 260.0 {
                    continue;
                }
                let (nx, ny) = (-dy / l, dx / l);
                for k in 0..K {
                    let t = 0.12 + 0.76 * k as f64 / (K - 1) as f64;
                    let (x, y) = (p.0 + dx * t, p.1 + dy * t);
                    if is_hud(x, y, e.w as f64, e.h as f64) {
                        continue;
                    }
                    if let Some(v) = e.line(x, y, nx, ny) {
                        s += v as f64;
                        n += 1;
                    }
                }
            }
            a += step;
        }
    }
    (if n > 0 { s / n as f64 } else { 0.0 }, n)
}

fn contrast(e: &Edges, h: &H3, rg: &Region) -> f64 {
    let (on, n) = lattice(e, h, rg, (0.0, 0.0), 1);
    if n < 60 {
        return -1.0;
    }
    let (a, _) = lattice(e, h, rg, (0.31, 0.31), 1);
    let (b, _) = lattice(e, h, rg, (-0.31, -0.31), 1);
    on - 0.5 * (a + b)
}

#[derive(Debug, Clone, Copy)]
pub struct Snap {
    pub cam: Camera,
    /// 线上比线间清楚多少倍左右（越大越可信）
    pub score: f64,
    /// 看得见的格线占多少（0~1）
    pub sure: f64,
}

/// 从已有的大致镜头出发，把格线精确贴到画面上
pub fn refine(e: &Edges, cam: Camera, rg: &Region, reach: f64) -> Snap {
    let (w, h) = (e.w as f64, e.h as f64);
    let f = |x: &[f64; 5]| contrast(e, &Camera::from_arr(x).h3(w, h), rg);
    // 以离区域中心为原点改写位置参数，减少耦合
    let span = ((rg.x1 - rg.x0).max(rg.y1 - rg.y0) as f64 * 0.5).max(3.0);
    let mut x = cam.arr();
    let mut best = f(&x);
    let unit = [0.6 / span, 1.0 / span, cam.dist / span, 1.0, 1.0];
    let mut s = reach;
    while s > 0.0015 {
        let mut improved = false;
        for i in [3usize, 4, 1, 2, 0] {
            for sg in [1.0, -1.0] {
                let mut y = x;
                y[i] += sg * s * unit[i];
                if y[0] > 1.5707 || y[0] < 0.5 {
                    continue;
                }
                // 转角/远近/俯角变化时保持区域中心不动
                if i < 3 {
                    keep_center(&x, &mut y, rg, w, h);
                }
                let v = f(&y);
                if v > best + 1e-6 {
                    best = v;
                    x = y;
                    improved = true;
                    break;
                }
            }
        }
        if !improved {
            s *= 0.5;
        }
    }
    let c = Camera::from_arr(&x);
    let (off, _) = lattice(e, &c.h3(w, h), rg, (0.31, 0.31), 1);
    Snap { cam: c, score: best / (off + 0.35), sure: 0.0 }
}

fn keep_center(old: &[f64; 5], new: &mut [f64; 5], rg: &Region, w: f64, h: f64) {
    let c = ((rg.x0 + rg.x1) as f64 * 0.5, (rg.y0 + rg.y1) as f64 * 0.5);
    let p = Camera::from_arr(old).h3(w, h).at(c.0, c.1);
    if let Some(i) = Camera::from_arr(new).h3(w, h).inv() {
        let q = i.at(p.0, p.1);
        new[3] += c.0 - q.0;
        new[4] += c.1 - q.1;
    }
}

/// 在多大一块地面里找线（单位见 scan 的 ST），以及依次用多大范围精修
struct Window {
    nx: usize,
    ny: usize,
    min: usize,
    r: [i32; 3],
}
/// 铺好的砖、大片网格：看得宽，角度准
const WIDE: Window = Window { nx: 300, ny: 220, min: 60, r: [5, 8, 12] };
/// 游戏只在光标附近画几格淡淡的白线（雪地上更淡），看宽了会被花印、云雾、地形边缘盖过去
const NEAR: Window = Window { nx: 130, ny: 130, min: 40, r: [3, 3, 4] };

struct Cand {
    z: f64,
    cam: Camera,
}

/// 证据够这么多才算铺了一大片砖，可以凭整个画面定夺；只有光标旁几格淡线时远远不到
const RICH: f64 = 5000.0;

/// 是不是同一套格子（方向、大小一样，整格错开也算同一套）
fn same_grid(a: &Camera, b: &Camera, w: f64, h: f64) -> bool {
    let q = std::f64::consts::FRAC_PI_2;
    let d = (a.yaw - b.yaw).rem_euclid(q);
    if d.min(q - d) > 0.06 || (a.dist / b.dist).ln().abs() > 0.05 {
        return false;
    }
    let (Some(i), hb) = (a.h3(w, h).inv(), b.h3(w, h)) else { return false };
    let Some(j) = hb.inv() else { return false };
    let k = (((a.yaw - b.yaw) / q).round() as i32).rem_euclid(4) as usize;
    // 同一个屏幕点在两套格子里的小数部分要一样
    let p = (w * 0.5, h * 0.4);
    let (u, v) = (i.at(p.0, p.1), j.at(p.0, p.1));
    let u = crate::locate::turn(k).at(u.0, u.1);
    let f = |x: f64| (x - x.round()).abs();
    f(u.0 - v.0) < 0.2 && f(u.1 - v.1) < 0.2
}

/// 是不是同一个镜头看出去的（朝向、俯角一样，不管远近）
fn same_way(a: &Camera, b: &Camera) -> bool {
    let q = std::f64::consts::FRAC_PI_2;
    let d = (a.yaw - b.yaw).rem_euclid(q);
    d.min(q - d) < 0.035 && (a.pitch - b.pitch).abs() < 0.14
}

/// 依次在几个位置找网格（游戏只在光标附近显示白线），没把握就返回 None，不硬贴。
///
/// 铺了砖以后，花砖会拼出斜着的菱形，单看一小块很像格子。所以几个位置的候选要放在一起，
/// 看整个画面更支持哪一套，领先得多才提前收工。`hint` 是现在蓝图摆着的位置，也一起参加比较。
/// `foci` 的第一个最要紧，鼠标指着地面时就放鼠标。
pub fn detect_any(g: &Gray, e: &Edges, foci: &[(f64, f64)], hint: Option<Camera>) -> Option<Snap> {
    let (w, h) = (g.w as f64, g.h as f64);
    let sm = g.blur5();
    let mut all: Vec<(Snap, f64)> = Vec::new();
    let mut lines: Option<Snap> = None;
    let top = |all: &[(Snap, f64)]| -> Option<(Snap, f64, f64)> {
        let b = all.iter().max_by(|a, b| a.1.total_cmp(&b.1))?;
        let other = all.iter().filter(|c| !same_grid(&c.0.cam, &b.0.cam, w, h)).map(|c| c.1).fold(0.0, f64::max);
        Some((b.0, b.1, other))
    };
    // 几个位置同时算，省时间
    let each = |part: &[(f64, f64)], job: &(dyn Fn((f64, f64)) -> Vec<Snap> + Sync)| -> Vec<Vec<(Snap, f64)>> {
        std::thread::scope(|sc| {
            let run: Vec<_> = part.iter().map(|f| sc.spawn(move || job(*f).into_iter().map(|s| (s, evidence(e, &s.cam))).collect::<Vec<_>>())).collect();
            run.into_iter().map(|t| t.join().unwrap_or_default()).collect()
        })
    };
    // 地上没铺砖：光标附近的细线清清楚楚就够了
    let clear = |lines: &Option<Snap>, all: &[(Snap, f64)]| lines.is_some_and(|s| s.sure > 0.6) && all.iter().all(|c| c.1 < RICH);
    // 第一个位置自己看得清的线
    let mut here: Option<Snap> = None;
    for (i, part) in foci.chunks(3).enumerate() {
        let got = each(part, &|f| detect_lines(g, f, None).into_iter().collect());
        if i == 0 {
            here = got[0].first().map(|c| c.0).filter(|s| s.sure > 0.6);
        }
        for c in got.into_iter().flatten() {
            if lines.map_or(true, |b| c.0.sure > b.sure) {
                lines = Some(c.0);
            }
            all.push(c);
        }
        if clear(&lines, &all) {
            break;
        }
    }
    lines = here.or(lines);
    if let Some(c) = hint {
        let at = c.h3(w, h).inv().map_or((0.0, 0.0), |i| i.at(foci[0].0, foci[0].1));
        let s = refine(e, c, &Region::around(at, 8), 0.05);
        all.push((Snap { sure: support(e, &s.cam, foci[0], 3), ..s }, evidence(e, &s.cam)));
    }
    // 只有几格细线、别处什么都没有时，不用到处找砖缝
    let few = if clear(&lines, &all) { 1 } else { foci.len() };
    for part in foci[..few.min(foci.len())].chunks(3) {
        all.extend(each(part, &|f| {
            find(&sm, e, f, None, &WIDE).into_iter().map(|s| Snap { sure: support(e, &s.cam, f, 3), ..s }).collect()
        }).into_iter().flatten());
        if top(&all).is_some_and(|t| t.1 > RICH * 1.6 && t.2 < t.1 * 0.7) {
            break;
        }
    }
    if let Some((s, ev, other)) = top(&all) {
        // 高低两层地面的格子朝向一样、大小差一截。整个画面更支持的那套可能在另一层，要铺的是眼前这层
        if let Some(l) = here.filter(|l| ev > RICH && evidence(e, &l.cam) > ev * 0.2 && !same_grid(&l.cam, &s.cam, w, h) && same_way(&l.cam, &s.cam)) {
            return Some(l);
        }
        if ev > RICH && other < ev * 0.92 {
            let cam = polish_wide(g, e, s.cam, ev);
            return Some(Snap { cam, score: s.score.max(1.0), sure: s.sure.max(0.7) });
        }
    }
    let seams = all.iter().map(|c| c.0).filter(|s| s.score >= MIN_SCORE && s.sure >= MIN_SURE).max_by(|a, b| a.sure.total_cmp(&b.sure));
    match (lines, seams) {
        (Some(a), Some(b)) if b.sure > a.sure && a.sure <= 0.6 => Some(b),
        (Some(a), _) => Some(a),
        (None, b) => b,
    }
}

/// 从光标方框出发：顺着它把旁边看得见的网格线也贴上；没有线可看、但铺了一大片砖，就用整个画面修准。
/// 方框错不了，别的线和它对不上就不用。sure 为 0 表示只有方框，没有别的线作证，远处可能差一点。
pub fn from_marks(g: &Gray, e: &Edges, marks: &[Mark], at: (f64, f64)) -> Option<Snap> {
    let (w, h) = (g.w as f64, g.h as f64);
    let first = marks.first()?;
    let tl = Edges::new(&thin_lines(g, at));
    let line = |m: &Mark| {
        // 方框有一边被花草挡住时自己会偏一点；线很清楚就信线
        fit_lines(g, &tl, m.cam, at).filter(|s| m.off(&s.cam, w, h) < if s.sure > 0.65 && m.strong() { 0.25 } else { 0.1 })
    };
    if !first.strong() {
        return marks.iter().filter_map(line).max_by(|a, b| a.sure.total_cmp(&b.sure)).filter(|s| s.sure > 0.6);
    }
    let sure = || marks.iter().filter(|m| m.strong());
    if let Some(s) = sure().find_map(line) {
        return Some(s);
    }
    let ev = evidence(e, &first.cam);
    if ev > RICH {
        let c = polish_wide(g, e, first.cam, ev);
        if first.off(&c, w, h) < 0.12 {
            return Some(Snap { cam: c, score: 1.0, sure: 0.7 });
        }
    }
    Some(Snap { cam: first.cam, score: 1.0, sure: 0.0 })
}

/// 用整个画面里看得见的砖边把镜头再修准。修完证据变少就不要。
fn polish_wide(g: &Gray, e: &Edges, cam: Camera, ev: f64) -> Camera {
    let (w, h) = (g.w as f64, g.h as f64);
    let sm = g.blur5();
    let mut best = (cam, ev);
    let mut x = cam.arr();
    for reach in [4.0f64, 3.0, 2.0, 2.0, 1.5] {
        let hm = Camera::from_arr(&x).h3(w, h);
        let Some(inv) = hm.inv() else { break };
        let c = inv.at(w * 0.5, h * 0.4);
        let c = (c.0.round(), c.1.round());
        let mut seg: Vec<((f64, f64), (f64, f64), f64, f64)> = Vec::new();
        for dir in 0..2 {
            for a in -18i32..=18 {
                for b in -18i32..18 {
                    let q = |t: f64| if dir == 0 { (c.0 + a as f64, c.1 + b as f64 + t) } else { (c.0 + b as f64 + t, c.1 + a as f64) };
                    let (m0, m1) = (q(0.15), q(0.85));
                    if hm.w(m0.0, m0.1) < 0.05 || hm.w(m1.0, m1.1) < 0.05 {
                        continue;
                    }
                    let (p, z) = (hm.at(m0.0, m0.1), hm.at(m1.0, m1.1));
                    let (dx, dy) = (z.0 - p.0, z.1 - p.1);
                    let l = dx.hypot(dy);
                    if !(8.0..200.0).contains(&l) || is_hud(p.0, p.1, w, h) || is_hud(z.0, z.1, w, h) {
                        continue;
                    }
                    let nr = (-dy / l, dx / l);
                    const ST: f64 = 0.5;
                    let k = (reach / ST) as usize + 2;
                    let mut prof = vec![0.0f64; 2 * k + 1];
                    let ok = prof.iter_mut().enumerate().all(|(i, v)| {
                        let o = (i as f64 - k as f64) * ST;
                        (0..12).all(|j| {
                            let t = j as f64 / 11.0;
                            sm.bil(p.0 + dx * t + nr.0 * o, p.1 + dy * t + nr.1 * o).map(|b| *v += b as f64 / 12.0).is_some()
                        })
                    });
                    if !ok {
                        continue;
                    }
                    let d1 = |i: usize| (prof[i + 1] - prof[i - 1]).abs();
                    let Some(i) = (2..prof.len() - 2).max_by(|a, b| d1(*a).total_cmp(&d1(*b))) else { continue };
                    if i == 2 || i == prof.len() - 3 {
                        continue;
                    }
                    let (l0, m, r0) = (d1(i - 1), d1(i), d1(i + 1));
                    let dd = l0 - 2.0 * m + r0;
                    let sub = if dd < -1e-9 { (0.5 * (l0 - r0) / dd).clamp(-0.5, 0.5) } else { 0.0 };
                    if m > 1.2 {
                        seg.push((q(0.5), nr, (i as f64 - k as f64 + sub) * ST, m));
                    }
                }
            }
        }
        if seg.len() < 30 {
            break;
        }
        for _ in 0..5 {
            let now = Camera::from_arr(&x).h3(w, h);
            let unit = [0.01, 0.01, 0.1, 0.05, 0.05];
            let step: Vec<H3> = (0..5)
                .map(|i| {
                    let mut y = x;
                    y[i] += unit[i];
                    Camera::from_arr(&y).h3(w, h)
                })
                .collect();
            let (mut at, mut bt) = ([[0.0; 5]; 5], [0.0; 5]);
            for (m, nr, o, a) in &seg {
                let p0 = hm.at(m.0, m.1);
                let off = |k: &H3| {
                    let q = k.at(m.0, m.1);
                    (q.0 - p0.0) * nr.0 + (q.1 - p0.1) * nr.1
                };
                let f = off(&now);
                let r = o - f;
                let wt = a.min(12.0) / (1.0 + (r / 0.8).powi(2)).powi(2);
                let j: Vec<f64> = step.iter().map(|s| off(s) - f).collect();
                for u in 0..5 {
                    bt[u] += wt * j[u] * r;
                    for v in 0..5 {
                        at[u][v] += wt * j[u] * j[v];
                    }
                }
            }
            for (u, row) in at.iter_mut().enumerate() {
                row[u] += 1e-6 + row[u] * 1e-6;
            }
            let Some(d) = solve5(at, bt) else { break };
            for i in 0..5 {
                x[i] += d[i].clamp(-6.0, 6.0) * unit[i];
            }
            x[0] = x[0].clamp(0.6, 1.5707);
        }
        let c = Camera::from_arr(&x);
        let v = evidence(e, &c);
        if v > best.1 * 0.97 {
            best = (c, v.max(best.1));
        }
    }
    best.0
}

/// 看得见的格线占比低于这个数，就是碰巧压在了花纹、台阶上（实机截图里真格子多在 0.55 以上，假的最高 0.47）
const MIN_SURE: f64 = 0.5;

/// 在 focus 附近找游戏画的网格线
pub fn detect_lines(g: &Gray, focus: (f64, f64), yaw_hint: Option<f64>) -> Option<Snap> {
    let tl = thin_lines(g, focus);
    let e = Edges::new(&tl);
    let mut c = find(&tl.blur5(), &e, focus, yaw_hint, &NEAR);
    c.retain(|s| s.score > 1.1);
    c.sort_by(|a, b| b.score.total_cmp(&a.score));
    c.truncate(4);
    c.into_iter().filter_map(|s| fit_lines(g, &e, s.cam, focus)).max_by(|a, b| a.sure.total_cmp(&b.sure))
}

/// 从大致镜头出发贴准游戏的网格线；线段不够、误差大、看得见的太少都不算
pub fn fit_lines(g: &Gray, tl: &Edges, cam: Camera, focus: (f64, f64)) -> Option<Snap> {
    let (cam, n, err) = polish(g, cam, focus);
    let sure = support(tl, &cam, focus, 2).min(support(tl, &cam, focus, 3) + 0.12);
    (n >= 14 && err < 0.4 && sure >= MIN_SURE && in_range(g, &cam, focus) && !doubled(g, &cam, focus)).then_some(Snap { cam, score: 1.0, sure })
}

/// 在 focus 附近的一大块地面里找格子或砖缝，返回几个精修过的候选
fn find(sm: &Gray, e: &Edges, focus: (f64, f64), yaw_hint: Option<f64>, win: &Window) -> Vec<Snap> {
    let (w, h) = (sm.w as f64, sm.h as f64);
    let pitches: Vec<f64> = (0..15).map(|i| (42.0 + 3.2 * i as f64).to_radians()).collect();
    let jobs: Vec<(f64, f64)> = pitches
        .iter()
        .flat_map(|&p| {
            let c = yaw_hint.unwrap_or(0.0);
            (-22..=22).map(move |k| (p, c + (k as f64 * 2.0).to_radians()))
        })
        .collect();
    let nt = std::thread::available_parallelism().map_or(4, |n| n.get()).clamp(1, 10);
    let mut cands: Vec<Cand> = std::thread::scope(|sc| {
        let hs: Vec<_> = (0..nt)
            .map(|t| {
                let jobs = &jobs;
                sc.spawn(move || jobs.iter().skip(t).step_by(nt).filter_map(|j| scan(sm, w, h, focus, j.0, j.1, win)).collect::<Vec<_>>())
            })
            .collect();
        hs.into_iter().flat_map(|h| h.join().unwrap_or_default()).collect()
    });
    cands.sort_by(|a, b| b.z.total_cmp(&a.z));
    cands.truncate(10);
    std::thread::scope(|sc| {
        let hs: Vec<_> = cands
            .iter()
            .map(|c| {
                let cam = c.cam;
                sc.spawn(move || {
                    let at = |c: &Camera, d: (f64, f64)| c.h3(w, h).inv().map_or(d, |i| i.at(focus.0, focus.1));
                    let p = at(&cam, (0.0, 0.0));
                    let a = refine(e, cam, &Region::around(p, win.r[0]), 0.12);
                    let p = at(&a.cam, p);
                    let raw = refine(e, a.cam, &Region::around(p, win.r[1]), 0.05);
                    let b = fix_half(e, raw, focus);
                    let end = |b: Snap| {
                        let p = at(&b.cam, p);
                        let c = refine(e, b.cam, &Region::around(p, win.r[2]), 0.03);
                        // 可信度看近处；远处常常没有网格，只借它把角度修得更准
                        Snap { cam: if c.score > 0.45 { c.cam } else { b.cam }, score: b.score, sure: 0.0 }
                    };
                    // 折半可能折错了，两种都留着，后面再看哪种说得通
                    let both = win.nx == NEAR.nx && b.cam.dist < raw.cam.dist * 0.75 && raw.cam.dist < DEEP;
                    [Some(end(b)), both.then(|| end(raw))]
                })
            })
            .collect();
        hs.into_iter().filter_map(|h| h.join().ok()).flatten().flatten().filter(|s| in_range(sm, &s.cam, focus)).collect()
    })
}

/// 逐段量出细亮线的真实位置，再按最小二乘把镜头对上去。只用看得见的线段，所以网格只露出一小块也不会被别的东西带歪。
/// 返回 (镜头, 用上的线段数, 平均误差像素)
pub fn polish(g: &Gray, cam: Camera, focus: (f64, f64)) -> (Camera, usize, f64) {
    let (w, h) = (g.w as f64, g.h as f64);
    let mut x = cam.arr();
    let mut out = (cam, 0, f64::MAX);
    for (r, reach) in [(2, 4.0f64), (3, 3.0), (4, 2.5), (5, 2.0), (6, 2.0), (8, 1.6), (8, 1.6), (8, 1.2)] {
        let hm = Camera::from_arr(&x).h3(w, h);
        let Some(inv) = hm.inv() else { break };
        let c = inv.at(focus.0, focus.1);
        // 把格子原点挪到附近，减少参数之间的牵连
        let c = (c.0.round(), c.1.round());
        // (格子上的点, 法线方向, 量到的偏移, 亮度)
        let mut seg: Vec<((f64, f64), (f64, f64), f64, f64)> = Vec::new();
        for dir in 0..2 {
            for a in -r..=r {
                for b in -r..r {
                    let q = |t: f64| if dir == 0 { (c.0 + a as f64, c.1 + b as f64 + t) } else { (c.0 + b as f64 + t, c.1 + a as f64) };
                    let (m0, m1) = (q(0.14), q(0.86));
                    if hm.w(m0.0, m0.1) < 0.05 || hm.w(m1.0, m1.1) < 0.05 {
                        continue;
                    }
                    let (p, z) = (hm.at(m0.0, m0.1), hm.at(m1.0, m1.1));
                    let (dx, dy) = (z.0 - p.0, z.1 - p.1);
                    let l = dx.hypot(dy);
                    if !(8.0..200.0).contains(&l) || is_hud(p.0, p.1, w, h) || is_hud(z.0, z.1, w, h) {
                        continue;
                    }
                    let nr = (-dy / l, dx / l);
                    const ST: f64 = 0.5;
                    const SIDE: usize = 5;
                    let k = (reach / ST) as usize;
                    let n = (l / 1.5) as usize + 1;
                    let mut prof = vec![0.0f64; 2 * (k + SIDE) + 1];
                    let ok = prof.iter_mut().enumerate().all(|(i, v)| {
                        let o = (i as f64 - (k + SIDE) as f64) * ST;
                        (0..n).all(|j| {
                            let t = j as f64 / (n - 1).max(1) as f64;
                            g.bil(p.0 + dx * t + nr.0 * o, p.1 + dy * t + nr.1 * o).map(|b| *v += b as f64 / n as f64).is_some()
                        })
                    });
                    if !ok {
                        continue;
                    }
                    let q1 = |i: usize| prof[i] - prof[i - SIDE].max(prof[i + SIDE]);
                    let Some(i) = (SIDE..prof.len() - SIDE).max_by(|a, b| q1(*a).total_cmp(&q1(*b))) else { continue };
                    if i == SIDE || i == prof.len() - SIDE - 1 {
                        continue;
                    }
                    let (l0, m, r0) = (q1(i - 1), q1(i), q1(i + 1));
                    let d = l0 - 2.0 * m + r0;
                    let sub = if d < -1e-9 { (0.5 * (l0 - r0) / d).clamp(-0.5, 0.5) } else { 0.0 };
                    if m > 0.15 {
                        seg.push((q(0.5), nr, (i as f64 - (k + SIDE) as f64 + sub) * ST, m));
                    }
                }
            }
        }
        if seg.len() < 8 {
            break;
        }
        let mut v: Vec<f64> = seg.iter().map(|s| s.3).collect();
        v.sort_by(|a, b| b.total_cmp(a));
        let top = v[(v.len() / 5).min(12)];
        seg.retain(|s| s.3 > top * 0.3);
        for _ in 0..4 {
            let cam = Camera::from_arr(&x).h3(w, h);
            let mut at = [[0.0; 5]; 5];
            let mut bt = [0.0; 5];
            let unit = [0.02, 0.01, 0.2, 0.05, 0.05];
            let step: Vec<H3> = (0..5)
                .map(|i| {
                    let mut y = x;
                    y[i] += unit[i];
                    Camera::from_arr(&y).h3(w, h)
                })
                .collect();
            for (m, nr, o, a) in &seg {
                let p0 = hm.at(m.0, m.1);
                let now = |k: &H3| {
                    let q = k.at(m.0, m.1);
                    (q.0 - p0.0) * nr.0 + (q.1 - p0.1) * nr.1
                };
                let f = now(&cam);
                let e = o - f;
                let wt = (a / top).min(1.0) / (1.0 + (e / 0.7).powi(2));
                let j: Vec<f64> = step.iter().map(|s| now(s) - f).collect();
                for u in 0..5 {
                    bt[u] += wt * j[u] * e;
                    for v in 0..5 {
                        at[u][v] += wt * j[u] * j[v];
                    }
                }
            }
            for (u, row) in at.iter_mut().enumerate() {
                row[u] += 1e-3 + row[u] * 1e-6;
            }
            let Some(d) = solve5(at, bt) else { break };
            for i in 0..5 {
                x[i] += d[i].clamp(-6.0, 6.0) * unit[i];
            }
            x[0] = x[0].clamp(0.6, 1.5707);
        }
        let cam = Camera::from_arr(&x);
        let hn = cam.h3(w, h);
        let mut er: Vec<f64> = seg
            .iter()
            .map(|(m, nr, o, _)| {
                let (p, q) = (hm.at(m.0, m.1), hn.at(m.0, m.1));
                ((q.0 - p.0) * nr.0 + (q.1 - p.1) * nr.1 - o).abs()
            })
            .collect();
        er.sort_by(|a, b| a.total_cmp(b));
        out = (cam, seg.len(), er[er.len() / 2]);
    }
    out
}

/// 游戏里镜头拉到最远就是这么远。算出来更远，说明把砖里的小花纹当成格子了
const FARTHEST: f64 = 33.1;

/// 整个画面替这套格子说了多少话：每段格线比两旁（错开三分之一格）清楚就加分，反过来扣分，按长度算。
/// 花砖拼出来的斜菱形只在那一片有线，真格子到处都有，放在一起比就分得开。
pub fn evidence(e: &Edges, cam: &Camera) -> f64 {
    let (w, h) = (e.w as f64, e.h as f64);
    let hm = cam.h3(w, h);
    let Some(i) = hm.inv() else { return 0.0 };
    let q: Vec<_> = [(0.0, 0.0), (w, 0.0), (0.0, h * 0.75), (w, h * 0.75)].iter().map(|p| i.at(p.0, p.1)).collect();
    let mid = i.at(w * 0.5, h * 0.4);
    let lim = |f: fn(&(f64, f64)) -> f64, c: f64| {
        let (a, b) = q.iter().map(f).fold((f64::MAX, f64::MIN), |m, v| (m.0.min(v), m.1.max(v)));
        (a.max(c - 24.0).floor() as i32, b.min(c + 24.0).ceil() as i32)
    };
    let (x, y) = (lim(|p| p.0, mid.0), lim(|p| p.1, mid.1));
    let mut sum = [0.0f64; 2];
    for dir in 0..2 {
        let (a, b) = if dir == 0 { (x, y) } else { (y, x) };
        for u in a.0..=a.1 {
            for v in b.0..b.1 {
                let pt = |o: f64, t: f64| if dir == 0 { (u as f64 + o, v as f64 + t) } else { (v as f64 + t, u as f64 + o) };
                let (m0, m1) = (pt(0.0, 0.0), pt(0.0, 1.0));
                if hm.w(m0.0, m0.1) < 0.05 || hm.w(m1.0, m1.1) < 0.05 {
                    continue;
                }
                let (p, r) = (hm.at(m0.0, m0.1), hm.at(m1.0, m1.1));
                let l = (r.0 - p.0).hypot(r.1 - p.1);
                if !(6.0..260.0).contains(&l) {
                    continue;
                }
                let nr = (-(r.1 - p.1) / l, (r.0 - p.0) / l);
                let seg = |o: f64| -> Option<f64> {
                    let mut s = 0.0;
                    for k in 0..6 {
                        let c = pt(o, 0.12 + 0.152 * k as f64);
                        let z = hm.at(c.0, c.1);
                        if is_hud(z.0, z.1, w, h) {
                            return None;
                        }
                        s += e.line(z.0, z.1, nr.0, nr.1)? as f64;
                    }
                    Some(s / 6.0)
                };
                if let (Some(on), Some(a), Some(b)) = (seg(0.0), seg(0.33), seg(-0.33)) {
                    sum[dir] += l * (on - a.max(b)).clamp(-2.0, 5.0);
                }
            }
        }
    }
    // 横竖两个方向都要有，只有一个方向的是台阶、栅栏
    let v = sum[0].min(sum[1]) * 1.4 + sum[0].max(sum[1]) * 0.6;
    if cam.dist > FARTHEST * 1.06 { v * 0.3 } else { v }
}

/// 镜头能拉到的最近和最远（实机录像里 18.4~35.6，越平视越远）。
/// 最近时的半格线算出来是 36.9，刚好出界，不会再被当成一格
const RANGE: std::ops::Range<f64> = 17.9..36.3;
/// 地面挖低以后离镜头更远，能到四十出头。这么远时要看清楚不是半格线
const DEEP: f64 = 45.0;
fn in_range(g: &Gray, c: &Camera, focus: (f64, f64)) -> bool {
    let far = DEEP.max(RANGE.end * slack(g.w as f64, g.h as f64));
    RANGE.contains(&c.dist) || (RANGE.end..far).contains(&c.dist) && !halved(g, c, focus)
}

/// 格子正中间也有一条一样亮的线：把两格当成一格了（真的半格线要淡得多）
fn doubled(g: &Gray, cam: &Camera, focus: (f64, f64)) -> bool {
    if cam.dist * 2.0 > DEEP {
        return false;
    }
    let hm = cam.h3(g.w as f64, g.h as f64);
    let Some(q) = hm.inv().map(|i| i.at(focus.0, focus.1)) else { return true };
    let (cx, cy) = (q.0.floor(), q.1.floor());
    (0..2).all(|dir| {
        let line = |o: f64| {
            let (mut s, mut n) = (0.0f64, 1e-6f64);
            let (u0, v0) = if dir == 0 { (cx, cy) } else { (cy, cx) };
            for u in -1..=1 {
                for k in 0..36 {
                    let (u, v) = (u0 + u as f64 + o, v0 - 1.0 + (k as f64 + 0.5) / 12.0);
                    let at = |d: f64| {
                        let p = if dir == 0 { hm.at(u + d, v) } else { hm.at(v, u + d) };
                        g.bil(p.0, p.1).map(|v| v as f64)
                    };
                    if let (Some(on), Some(a), Some(b)) = (at(0.0), at(0.08), at(-0.08)) {
                        s += (on - 0.5 * (a + b)).clamp(-10.0, 40.0);
                        n += 1.0;
                    }
                }
            }
            s / n
        };
        let (on, mid) = (line(0.0), line(0.5));
        on > 0.0 && mid > 0.7 * on
    })
}

/// 线一条亮一条淡，隔着来：亮的是整格线，淡的是半格线，把半格当成一格了。
/// 离鼠标越远线越淡，所以每条线都和左右两条的平均比
fn halved(g: &Gray, cam: &Camera, focus: (f64, f64)) -> bool {
    let hm = cam.h3(g.w as f64, g.h as f64);
    let Some(q) = hm.inv().map(|i| i.at(focus.0, focus.1)) else { return true };
    let (cx, cy) = (q.0.round() as i32, q.1.round() as i32);
    const R: i32 = 4;
    let mut least = f64::MAX;
    for dir in 0..2 {
        let (u0, v0) = if dir == 0 { (cx, cy) } else { (cy, cx) };
        let line = |u: i32| {
            let mut v: Vec<f64> = (0..48)
                .filter_map(|k| {
                    let v = v0 as f64 - 4.0 + (k as f64 + 0.5) / 6.0;
                    let at = |o: f64| {
                        let p = if dir == 0 { hm.at((u0 + u) as f64 + o, v) } else { hm.at(v, (u0 + u) as f64 + o) };
                        g.bil(p.0, p.1).map(|v| v as f64)
                    };
                    Some((at(0.0)? - 0.5 * (at(0.16)? + at(-0.16)?)).clamp(-20.0, 60.0))
                })
                .collect();
            v.sort_by(|a, b| a.total_cmp(b));
            // 花瓣、图标、方框边只占一小段，取中间那些
            let m = &v[v.len() / 4..v.len() - v.len() / 4];
            m.iter().sum::<f64>() / m.len().max(1) as f64
        };
        let v: Vec<f64> = (-R..=R).map(line).collect();
        let (mut odd, mut all) = (0.0, 1e-6);
        for i in 1..v.len() - 1 {
            odd += if i % 2 == 0 { 0.5 } else { -0.5 } * (v[i] - 0.5 * (v[i - 1] + v[i + 1]));
            all += v[i].max(0.0);
        }
        least = least.min(odd.abs() / all);
    }
    // 亮淡差三成以上
    least > 0.13
}

/// 有多少段格线真的看得见（横竖两个方向里较差的那个）。认错的格子往往只有一两条线碰巧压在花纹、台阶边上。
pub fn support(e: &Edges, cam: &Camera, focus: (f64, f64), r: i32) -> f64 {
    let hm = cam.h3(e.w as f64, e.h as f64);
    let Some(i) = hm.inv() else { return 0.0 };
    let c = i.at(focus.0, focus.1);
    let c = (c.0.round() as i32, c.1.round() as i32);
    let mut out = 1.0f64;
    for dir in 0..2 {
        let (mut hit, mut n) = (0, 0);
        for a in -r..=r {
            for b in -r..r {
                let seg = |o: f64| -> Option<f32> {
                    let mut s = 0.0;
                    for k in 0..7 {
                        let t = b as f64 + 0.14 + 0.12 * k as f64;
                        let q = |t: f64| if dir == 0 { (c.0 as f64 + a as f64 + o, c.1 as f64 + t) } else { (c.0 as f64 + t, c.1 as f64 + a as f64 + o) };
                        let (p0, p1) = (q(t), q(t + 0.05));
                        let (p, p1) = (hm.at(p0.0, p0.1), hm.at(p1.0, p1.1));
                        if is_hud(p.0, p.1, e.w as f64, e.h as f64) {
                            return None;
                        }
                        let (dx, dy) = (p1.0 - p.0, p1.1 - p.1);
                        let l = dx.hypot(dy).max(1e-6);
                        s += e.line(p.0, p.1, -dy / l, dx / l)?;
                    }
                    Some(s / 7.0)
                };
                let (Some(on), Some(x), Some(y)) = (seg(0.0), seg(0.31), seg(-0.31)) else { continue };
                n += 1;
                hit += (on > 1.2 * x.max(y) + 0.12) as i32;
            }
        }
        out = out.min(if n >= 8 { hit as f64 / n as f64 } else { 0.0 });
    }
    out
}

/// 游戏在整格线之间还画了较淡的半格线，避免把半格认成一格
fn fix_half(e: &Edges, s: Snap, focus: (f64, f64)) -> Snap {
    let (w, h) = (e.w as f64, e.h as f64);
    if s.cam.dist < RANGE.end {
        return s;
    }
    let mut best = s;
    let mut top = f64::MIN;
    for (ox, oy) in [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)] {
        let c = Camera { dist: s.cam.dist * 0.5, tx: (s.cam.tx + ox) * 0.5, ty: (s.cam.ty + oy) * 0.5, ..s.cam };
        let hm = c.h3(w, h);
        let Some(i) = hm.inv() else { continue };
        let rg = Region::around(i.at(focus.0, focus.1), 5);
        let (on, _) = lattice(e, &hm, &rg, (0.0, 0.0), 1);
        let (mid, _) = lattice(e, &hm, &rg, (0.5, 0.5), 1);
        if on - mid > top {
            top = on - mid;
            // 半格线明显更淡，或者按半格算镜头远得不合理。两种线一样清楚的多半是花砖拼的斜菱形，留着原样，后面会因为太远被筛掉
            if on > mid * 1.22 || s.cam.dist > 48.0 {
                best = Snap { cam: c, ..s };
            }
        }
    }
    best
}

/// 把画面按假定的俯角/转角拉平成俯视图，看横竖方向有没有等间距的线
fn scan(g: &Gray, w: f64, h: f64, focus: (f64, f64), pitch: f64, yaw: f64, win: &Window) -> Option<Cand> {
    let base = Camera { pitch, yaw, dist: 1.0, tx: 0.0, ty: 0.0 };
    let hm = base.h3(w, h);
    let c = hm.inv()?.at(focus.0, focus.1);
    const ST: f64 = 0.0018;
    let (nx, ny) = (win.nx, win.ny);
    let mut buf = vec![f32::NAN; nx * ny];
    for j in 0..ny {
        let v = c.1 + (j as f64 - ny as f64 * 0.5) * ST;
        for i in 0..nx {
            let u = c.0 + (i as f64 - nx as f64 * 0.5) * ST;
            if hm.w(u, v) <= 0.05 {
                continue;
            }
            let p = hm.at(u, v);
            if is_hud(p.0, p.1, w, h) {
                continue;
            }
            if let Some(x) = g.bil(p.0, p.1) {
                buf[j * nx + i] = x;
            }
        }
    }
    let mut cx = vec![(0.0f32, 0u32); nx];
    let mut cy = vec![(0.0f32, 0u32); ny];
    for j in 1..ny - 1 {
        for i in 1..nx - 1 {
            let k = j * nx + i;
            let dx = (buf[k + 1] - buf[k - 1]).abs();
            let dy = (buf[k + nx] - buf[k - nx]).abs();
            if dx.is_nan() || dy.is_nan() {
                continue;
            }
            let a = (dx - 0.8 * dy).clamp(0.0, CAP);
            let b = (dy - 0.8 * dx).clamp(0.0, CAP);
            cx[i].0 += a;
            cx[i].1 += 1;
            cy[j].0 += b;
            cy[j].1 += 1;
        }
    }
    let prof = |v: &[(f32, u32)], min: u32| -> Vec<f32> {
        let p: Vec<f32> = v.iter().map(|a| if a.1 >= min { a.0 / a.1 as f32 } else { f32::NAN }).collect();
        // 去掉缓慢变化的底，剩下尖峰
        (0..p.len())
            .map(|i| {
                let (mut s, mut n) = (0.0, 0.0);
                for q in &p[i.saturating_sub(9)..(i + 10).min(p.len())] {
                    if !q.is_nan() {
                        s += q;
                        n += 1.0;
                    }
                }
                if p[i].is_nan() || n < 4.0 { f32::NAN } else { p[i] - s / n }
            })
            .collect()
    };
    let px = prof(&cx, win.ny as u32 / 7);
    let py = prof(&cy, win.nx as u32 / 7);
    let std = |p: &[f32]| {
        let v: Vec<f32> = p.iter().copied().filter(|a| !a.is_nan()).collect();
        if v.len() < win.min {
            return None;
        }
        Some((v.iter().map(|a| a * a).sum::<f32>() / v.len() as f32).sqrt().max(0.02))
    };
    let (sx, sy) = (std(&px)?, std(&py)?);
    let comb = |p: &[f32], t: f32, s: f32| -> (f32, f32) {
        let mut best = (f32::MIN, 0.0);
        let steps = (t * 1.5) as usize;
        for k in 0..steps {
            let ph = k as f32 * t / steps as f32;
            let (mut a, mut n) = (0.0, 0.0f32);
            let mut x = ph;
            while (x as usize) + 1 < p.len() {
                let i = x as usize;
                let f = x - i as f32;
                let v = p[i] * (1.0 - f) + p[i + 1] * f;
                if !v.is_nan() {
                    a += v;
                    n += 1.0;
                }
                x += t;
            }
            if n >= 4.0 {
                let z = a / n / s * n.sqrt();
                if z > best.0 {
                    best = (z, ph);
                }
            }
        }
        best
    };
    let mut best: Option<Cand> = None;
    let mut t = 1.0 / (62.0 * ST as f32);
    while t < 1.0 / (17.0 * ST as f32) {
        let (zx, ax) = comb(&px, t, sx);
        let (zy, ay) = comb(&py, t, sy);
        // 两个方向都要有线，单方向的条纹（台阶、栅栏）不算
        let z = (zx.min(zy) * 1.4 + zx.max(zy) * 0.6) as f64;
        if best.as_ref().map_or(true, |b| z > b.z) {
            let cell = t as f64 * ST;
            let u0 = c.0 + (ax as f64 - nx as f64 * 0.5) * ST;
            let v0 = c.1 + (ay as f64 - ny as f64 * 0.5) * ST;
            // 旋转后的平面坐标：scan 在 base 的 (X,Y) 上取样，格子原点放到 (u0,v0)
            let cam = Camera { pitch, yaw, dist: 1.0 / cell, tx: -u0 / cell, ty: -v0 / cell };
            best = Some(Cand { z, cam });
        }
        t *= 1.012;
    }
    best
}


/// 镜头停稳后，铺好的砖够多就用整个画面把位置和角度一起修准；砖不够多返回 None
pub fn settle(g: &Gray, e: &Edges, cam: Camera) -> Option<Camera> {
    let ev = evidence(e, &cam);
    (ev > RICH).then(|| polish_wide(g, e, cam, ev))
}
