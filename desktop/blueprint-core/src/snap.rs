//! 网格吸附：从画面里找出游戏地面的格子（白色网格线或砖缝都行），算出真实镜头。

use crate::geom::{is_hud, Camera, H3};
use crate::img::Gray;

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
    Snap { cam: c, score: best / (off + 0.35) }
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

struct Cand {
    z: f64,
    cam: Camera,
}

/// 依次在几个位置找网格（游戏只在光标附近显示白线），取最清楚的一处。
pub fn detect_any(g: &Gray, e: &Edges, foci: &[(f64, f64)], yaw_hint: Option<f64>) -> Option<Snap> {
    let mut best: Option<Snap> = None;
    for f in foci {
        if let Some(s) = detect(g, e, *f, yaw_hint) {
            if best.map_or(true, |b| s.score > b.score) {
                best = Some(s);
            }
            if s.score > 0.95 {
                break;
            }
        }
    }
    best
}

/// 不靠任何初值，在整幅画面里找网格。`focus` 是优先贴合的屏幕位置（工作分辨率）。
pub fn detect(g: &Gray, e: &Edges, focus: (f64, f64), yaw_hint: Option<f64>) -> Option<Snap> {
    let (w, h) = (g.w as f64, g.h as f64);
    let sm = g.blur5();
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
                let (jobs, sm) = (&jobs, &sm);
                sc.spawn(move || {
                    let mut out = Vec::new();
                    for j in jobs.iter().skip(t).step_by(nt) {
                        if let Some(c) = scan(sm, w, h, focus, j.0, j.1) {
                            out.push(c);
                        }
                    }
                    out
                })
            })
            .collect();
        hs.into_iter().flat_map(|h| h.join().unwrap_or_default()).collect()
    });
    cands.sort_by(|a, b| b.z.total_cmp(&a.z));
    cands.truncate(10);
    let snaps: Vec<Snap> = std::thread::scope(|sc| {
        let hs: Vec<_> = cands
            .iter()
            .map(|c| {
                let cam = c.cam;
                sc.spawn(move || {
                    let at = cam.h3(w, h).inv().map(|i| i.at(focus.0, focus.1)).unwrap_or((0.0, 0.0));
                    let a = refine(e, cam, &Region::around(at, 5), 0.12);
                    let at = a.cam.h3(w, h).inv().map(|i| i.at(focus.0, focus.1)).unwrap_or(at);
                    let b = fix_half(e, refine(e, a.cam, &Region::around(at, 8), 0.05), focus);
                    let at = b.cam.h3(w, h).inv().map(|i| i.at(focus.0, focus.1)).unwrap_or(at);
                    let c = refine(e, b.cam, &Region::around(at, 12), 0.03);
                    // 可信度看近处；远处常常没有网格，只借它把角度修得更准
                    Snap { cam: if c.score > 0.45 { c.cam } else { b.cam }, score: b.score }
                })
            })
            .collect();
        hs.into_iter().filter_map(|h| h.join().ok()).collect()
    });
    snaps
        .into_iter()
        .filter(|s| s.cam.dist > 17.0 && s.cam.dist < 75.0 && s.score >= MIN_SCORE)
        .max_by(|a, b| a.score.total_cmp(&b.score))
}

/// 游戏在整格线之间还画了较淡的半格线，避免把半格认成一格
fn fix_half(e: &Edges, s: Snap, focus: (f64, f64)) -> Snap {
    let (w, h) = (e.w as f64, e.h as f64);
    if s.cam.dist < 38.0 {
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
            // 半格线明显更淡，或者按半格算镜头远得不合理
            if on > mid * 1.22 || s.cam.dist > 48.0 {
                best = Snap { cam: c, score: s.score };
            }
        }
    }
    best
}

/// 把画面按假定的俯角/转角拉平成俯视图，看横竖方向有没有等间距的线
fn scan(g: &Gray, w: f64, h: f64, focus: (f64, f64), pitch: f64, yaw: f64) -> Option<Cand> {
    let base = Camera { pitch, yaw, dist: 1.0, tx: 0.0, ty: 0.0 };
    let hm = base.h3(w, h);
    let c = hm.inv()?.at(focus.0, focus.1);
    const ST: f64 = 0.0018;
    const NX: usize = 300;
    const NY: usize = 220;
    let mut buf = vec![f32::NAN; NX * NY];
    for j in 0..NY {
        let v = c.1 + (j as f64 - NY as f64 * 0.5) * ST;
        for i in 0..NX {
            let u = c.0 + (i as f64 - NX as f64 * 0.5) * ST;
            if hm.w(u, v) <= 0.05 {
                continue;
            }
            let p = hm.at(u, v);
            if is_hud(p.0, p.1, w, h) {
                continue;
            }
            if let Some(x) = g.bil(p.0, p.1) {
                buf[j * NX + i] = x;
            }
        }
    }
    let mut cx = vec![(0.0f32, 0u32); NX];
    let mut cy = vec![(0.0f32, 0u32); NY];
    for j in 1..NY - 1 {
        for i in 1..NX - 1 {
            let k = j * NX + i;
            let dx = (buf[k + 1] - buf[k - 1]).abs();
            let dy = (buf[k + NX] - buf[k - NX]).abs();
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
    let px = prof(&cx, 30);
    let py = prof(&cy, 40);
    let std = |p: &[f32]| {
        let v: Vec<f32> = p.iter().copied().filter(|a| !a.is_nan()).collect();
        if v.len() < 60 {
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
            let u0 = c.0 + (ax as f64 - NX as f64 * 0.5) * ST;
            let v0 = c.1 + (ay as f64 - NY as f64 * 0.5) * ST;
            // 旋转后的平面坐标：scan 在 base 的 (X,Y) 上取样，格子原点放到 (u0,v0)
            let cam = Camera { pitch, yaw, dist: 1.0 / cell, tx: -u0 / cell, ty: -v0 / cell };
            best = Some(Cand { z, cam });
        }
        t *= 1.012;
    }
    best
}
