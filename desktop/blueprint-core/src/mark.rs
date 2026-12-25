//! 光标格：选着画笔、橡皮、剪刀时，游戏会在鼠标那一格画一个绿色（不能放时是红色）方框。
//!
//! 雪地上白色网格线几乎看不见，但这个方框总是清清楚楚，而且正好是一格。先认出它，
//! 就知道一格有多大、朝哪边、在哪里，再顺着它去量淡得看不清的线。

use crate::geom::{is_hud, slack, solve5, Camera, H3};
use crate::img::Gray;

/// 框线的中心比格子边线往里缩这么多格（实机截图量的）
pub const INSET: f64 = 0.029;
/// 鼠标周围看多大（缩小后的像素）
const REACH: f64 = 118.0;
/// 镜头拉到最近、最远时的距离（实机录像量到 18.4~36，地面挖低以后还会更远）。更近的多半是大笔刷、家具占的两格宽的框
const CLOSE: f64 = 18.0;
const FAR: f64 = 36.6;
/// 地面挖低以后，离镜头能到这么远
const DEEP: f64 = 45.0;

/// 鼠标附近一小块彩色画面，缩到识别用的大小
pub struct Patch {
    /// 左上角在缩小后画面里的位置
    pub x0: f64,
    pub y0: f64,
    /// 整幅画面缩小后的大小
    pub w: f64,
    pub h: f64,
    /// 鼠标在缩小后画面里的位置
    pub at: (f64, f64),
    rgb: [Gray; 3],
    /// 越绿越大 / 越红越大
    hue: [Gray; 2],
}

impl Patch {
    /// px 每像素 4 字节，rgb 是红绿蓝各在第几个字节；at 是缩小后的鼠标位置，s 是缩小的比例
    pub fn cut(px: &[u8], stride: usize, w: usize, h: usize, rgb: [usize; 3], s: f64, at: (f64, f64)) -> Option<Patch> {
        let (gw, gh) = ((w as f64 * s).round(), (h as f64 * s).round());
        let x0 = (at.0 - REACH).floor().max(0.0);
        let y0 = (at.1 - REACH).floor().max(0.0);
        let (x1, y1) = ((at.0 + REACH).ceil().min(gw - 1.0), (at.1 + REACH).ceil().min(gh - 1.0));
        if x1 - x0 < 40.0 || y1 - y0 < 40.0 {
            return None;
        }
        let (n, m) = ((x1 - x0) as usize, (y1 - y0) as usize);
        let mut hue = [Gray::new(n, m), Gray::new(n, m)];
        let mut all = [Gray::new(n, m), Gray::new(n, m), Gray::new(n, m)];
        let span = |a: f64, max: usize| {
            let i = ((a / s) as usize).min(max - 1);
            (i, (((a + 1.0) / s) as usize).clamp(i + 1, max))
        };
        for y in 0..m {
            let (r0, r1) = span(y0 + y as f64, h);
            for x in 0..n {
                let (c0, c1) = span(x0 + x as f64, w);
                let mut c = [0u32; 3];
                for r in r0..r1 {
                    for q in px[r * stride + c0 * 4..r * stride + c1 * 4].chunks_exact(4) {
                        for k in 0..3 {
                            c[k] += q[rgb[k]] as u32;
                        }
                    }
                }
                let k = 1.0 / ((r1 - r0) * (c1 - c0)) as f32;
                let c = c.map(|v| v as f32 * k);
                hue[0].d[y * n + x] = c[1] - 0.5 * (c[0] + c[2]);
                hue[1].d[y * n + x] = c[0] - 0.5 * (c[1] + c[2]);
                for k in 0..3 {
                    all[k].d[y * n + x] = c[k];
                }
            }
        }
        Some(Patch { x0, y0, w: gw, h: gh, at, rgb: all, hue })
    }

    #[inline]
    fn at(&self, k: usize, x: f64, y: f64) -> Option<f32> {
        self.hue[k].bil(x - self.x0, y - self.y0)
    }

    /// 只留下真的是绿色（红色）的地方，抹匀一点压住噪点。没有够多的细亮线就返回 None，不用往下找
    fn thread(&self, k: usize) -> Option<Gray> {
        let hue = &self.hue[k];
        let (n, m) = (hue.w, hue.h);
        let mut g = Gray::new(n, m);
        for i in 0..n * m {
            let [r, gr, b] = [0, 1, 2].map(|c| self.rgb[c].d[i]);
            let is = if k == 0 { gr - r > 10.0 && gr - b > 10.0 } else { r - gr > 30.0 && r - b > 30.0 };
            g.d[i] = if is { hue.d[i].max(0.0) } else { 0.0 };
        }
        let sm = g.blur5();
        g.d.iter_mut().zip(&sm.d).for_each(|(a, b)| *a = 0.5 * (*a + b));
        const D: usize = 4;
        let mut c = 0;
        for y in D..m - D {
            for x in D..n - D {
                let i = y * n + x;
                let v = g.d[i];
                c += (v > 6.0 && (v - g.d[i - D].max(g.d[i + D]) > 5.0 || v - g.d[i - D * n].max(g.d[i + D * n]) > 5.0)) as usize;
            }
        }
        (c >= 60).then_some(g)
    }
}

/// 量到的一小段框线：在哪（格子坐标）、法线方向、偏了多少像素、有多清楚
struct Dash {
    side: usize,
    cell: (f64, f64),
    nr: (f64, f64),
    off: f64,
    clear: f64,
}

#[derive(Debug, Clone, Copy)]
pub struct Mark {
    /// 这一格正好是 [0,1]×[0,1] 的镜头
    pub cam: Camera,
    /// 四条边各有多少看得见
    pub hit: [f64; 4],
    /// 平均误差（像素）
    pub err: f64,
    /// 绿 0 / 红 1
    pub hue: usize,
    /// 框线的颜色，和它比两旁鲜艳多少
    pub rgb: [f32; 3],
    pub top: f64,
}

impl Mark {
    pub fn seen(&self) -> f64 {
        self.hit.iter().sum::<f64>() / 4.0
    }
    pub fn worst(&self) -> f64 {
        self.hit.iter().copied().fold(1.0, f64::min)
    }
    /// 四条边都清清楚楚，单凭它就能认定；不然（被花盆、栅栏、鼠标挡住一边）要有别的线作证
    pub fn strong(&self) -> bool {
        self.seen() >= 0.75 && self.worst() >= 0.5 && self.err < 0.16 && self.top > 20.0
    }
    /// 另一套格子在这个方框上差多少格（整格错开不算差）
    pub fn off(&self, cam: &Camera, w: f64, h: f64) -> f64 {
        let (me, Some(i)) = (self.cam.h3(w, h), cam.h3(w, h).inv()) else { return f64::MAX };
        let q = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)].map(|c: (f64, f64)| {
            let p = me.at(c.0, c.1);
            i.at(p.0, p.1)
        });
        let mut d = q.iter().map(|q| (q.0 - q.0.round()).hypot(q.1 - q.1.round())).fold(0.0, f64::max);
        for k in 0..4 {
            let (a, b) = (q[k], q[(k + 1) % 4]);
            d = d.max(((a.0 - b.0).hypot(a.1 - b.1) - 1.0).abs());
        }
        d
    }
    fn score(&self) -> f64 {
        self.seen() + 0.5 * self.worst() - 2.0 * self.err
    }
    /// 值得拿去和旁边的线核对
    fn fair(&self, w: f64, h: f64, top: f64) -> bool {
        // 横竖两个方向至少各看清一条边
        let two = self.hit[0].max(self.hit[1]).min(self.hit[2].max(self.hit[3])) >= 0.6;
        two && self.seen() >= 0.5 && self.err < 0.25 && self.top > 12.0 && self.tinted() && (CLOSE..top * slack(w, h)).contains(&self.cam.dist)
    }
    /// 框线真的是绿的或红的（橙黄的家具、砖缝不算）
    fn tinted(&self) -> bool {
        let [r, g, b] = self.rgb;
        if self.hue == 0 { g - r > 18.0 && g - b > 18.0 } else { r > 150.0 && r - g > 50.0 && r - b > 75.0 && g - b < 0.75 * (r - g) }
    }
}

/// 鼠标尖在方框外面多远（格），在里面是 0
fn apart(c: &Camera, m: (f64, f64), w: f64, h: f64) -> f64 {
    c.h3(w, h).inv().map_or(f64::MAX, |i| {
        let q = i.at(m.0, m.1);
        let d = |v: f64| (-v).max(v - 1.0).max(0.0);
        d(q.0).max(d(q.1))
    })
}

/// 四条边：(起点, 沿边的方向, 往里缩的方向)
const SIDES: [((f64, f64), (f64, f64), (f64, f64)); 4] =
    [((0.0, 0.0), (0.0, 1.0), (1.0, 0.0)), ((1.0, 0.0), (0.0, 1.0), (-1.0, 0.0)), ((0.0, 0.0), (1.0, 0.0), (0.0, 1.0)), ((0.0, 1.0), (1.0, 0.0), (0.0, -1.0))];
/// 每条边量几段
const PER: usize = 10;

/// 顺着方框四条边量细亮线的真实位置
fn dashes(p: &Patch, k: usize, cam: &Camera, reach: f64) -> Vec<Dash> {
    const ST: f64 = 0.5;
    const SIDE: usize = 6;
    let hm = cam.h3(p.w, p.h);
    let m = (reach / ST).ceil() as usize;
    let mut out = Vec::with_capacity(4 * PER);
    for (side, (o, d, inn)) in SIDES.iter().enumerate() {
        for i in 0..PER {
            let t = 0.17 + 0.66 * (i as f64 + 0.5) / PER as f64;
            let g = |t: f64| (o.0 + d.0 * t + inn.0 * INSET, o.1 + d.1 * t + inn.1 * INSET);
            let (a, b) = (g(t - 0.03), g(t + 0.03));
            let (a, b) = (hm.at(a.0, a.1), hm.at(b.0, b.1));
            let (dx, dy) = (b.0 - a.0, b.1 - a.1);
            let l = dx.hypot(dy);
            if l < 0.5 {
                continue;
            }
            let nr = (-dy / l, dx / l);
            let mut prof = vec![0.0f64; 2 * (m + SIDE) + 1];
            let ok = prof.iter_mut().enumerate().all(|(j, v)| {
                let o = (j as f64 - (m + SIDE) as f64) * ST;
                (0..4).all(|q| {
                    let u = q as f64 / 3.0;
                    p.at(k, a.0 + dx * u + nr.0 * o, a.1 + dy * u + nr.1 * o).map(|b| *v += b as f64 * 0.25).is_some()
                })
            });
            if !ok {
                continue;
            }
            let q1 = |i: usize| prof[i] - prof[i - SIDE].max(prof[i + SIDE]);
            let Some(i) = (SIDE..prof.len() - SIDE).max_by(|a, b| q1(*a).total_cmp(&q1(*b))) else { continue };
            let c = q1(i);
            let edge = i == SIDE || i == prof.len() - SIDE - 1;
            let sub = if edge {
                0.0
            } else {
                let (l0, r0) = (q1(i - 1), q1(i + 1));
                let d = l0 - 2.0 * c + r0;
                if d < -1e-9 { (0.5 * (l0 - r0) / d).clamp(-0.5, 0.5) } else { 0.0 }
            };
            let off = (i as f64 - (m + SIDE) as f64 + sub) * ST;
            out.push(Dash { side, cell: g(t), nr, off, clear: if edge { 0.0 } else { c } });
        }
    }
    out
}

/// 俯角光凭一格量不太准，差得不多时往这里靠
#[derive(Debug, Clone, Copy)]
pub struct Prior {
    pub pitch: f64,
    pub sd: f64,
}

impl Default for Prior {
    fn default() -> Self {
        Prior { pitch: 1.3, sd: 0.4 }
    }
}

/// 从大致镜头出发，把方框贴准。far 是一开始最多差多少像素
fn fit(p: &Patch, k: usize, cam: Camera, prior: Prior, far: f64) -> Option<Mark> {
    let mut x = cam.arr();
    let mut last = None;
    for reach in [far, 3.0, 2.0, 1.5, 1.5] {
        let cam0 = Camera::from_arr(&x);
        let hm = cam0.h3(p.w, p.h);
        let ds = dashes(p, k, &cam0, reach);
        if ds.len() < 24 {
            return None;
        }
        let mut v: Vec<f64> = ds.iter().map(|d| d.clear).collect();
        v.sort_by(|a, b| b.total_cmp(a));
        // 大约半数清楚的那一档当标准，箭头、栅栏挡住的不算
        let top = v[v.len() / 4].max(3.0);
        for turn in 0..5 {
            // 先看大方向，再只信贴得近的
            let soft = (reach * 0.5f64.powi(turn + 1)).max(0.6);
            let now = Camera::from_arr(&x).h3(p.w, p.h);
            let unit = [0.02, 0.01, 0.2, 0.02, 0.02];
            let step: Vec<H3> = (0..5)
                .map(|i| {
                    let mut y = x;
                    y[i] += unit[i];
                    Camera::from_arr(&y).h3(p.w, p.h)
                })
                .collect();
            let (mut at, mut bt) = ([[0.0; 5]; 5], [0.0; 5]);
            for d in &ds {
                if d.clear < (top * 0.22).max(4.0) {
                    continue;
                }
                let p0 = hm.at(d.cell.0, d.cell.1);
                let f = |h: &H3| {
                    let q = h.at(d.cell.0, d.cell.1);
                    (q.0 - p0.0) * d.nr.0 + (q.1 - p0.1) * d.nr.1
                };
                let f0 = f(&now);
                let r = d.off - f0;
                let wt = (d.clear / top).min(1.0) / (1.0 + (r / soft).powi(2));
                let j: Vec<f64> = step.iter().map(|s| f(s) - f0).collect();
                for u in 0..5 {
                    bt[u] += wt * j[u] * r;
                    for v in 0..5 {
                        at[u][v] += wt * j[u] * j[v];
                    }
                }
            }
            // 单个方框的误差约 0.12 像素
            let w = (0.12 * unit[0] / prior.sd).powi(2);
            at[0][0] += w;
            bt[0] += w * (prior.pitch - x[0]) / unit[0];
            for (u, row) in at.iter_mut().enumerate() {
                row[u] += 1e-6 + row[u] * 1e-6;
            }
            let s = solve5(at, bt)?;
            // 几个量互相牵着，步子太大时要一起缩，不能单独截断
            let k = (6.0 / s.iter().fold(0.0f64, |m, v| m.max(v.abs()))).min(1.0);
            for i in 0..5 {
                x[i] += s[i] * k * unit[i];
            }
            x[0] = x[0].clamp(0.58, 1.5707);
            x[2] = x[2].clamp(8.0, 90.0);
        }
        let hn = Camera::from_arr(&x).h3(p.w, p.h);
        let mut er = Vec::new();
        let mut hit = [0usize; 4];
        let mut rgb = [0.0f32; 3];
        for d in &ds {
            let (a, b) = (hm.at(d.cell.0, d.cell.1), hn.at(d.cell.0, d.cell.1));
            let r = ((b.0 - a.0) * d.nr.0 + (b.1 - a.1) * d.nr.1 - d.off).abs();
            if d.clear > (top * 0.22).max(4.0) && r < 0.9 {
                hit[d.side] += 1;
                er.push(r);
                for (c, g) in rgb.iter_mut().zip(&p.rgb) {
                    *c += g.bil(a.0 + d.nr.0 * d.off - p.x0, a.1 + d.nr.1 * d.off - p.y0).unwrap_or(0.0);
                }
            }
        }
        if er.len() < 12 {
            return None;
        }
        er.sort_by(|a, b| a.total_cmp(b));
        let n = er.len() as f32;
        last = Some(Mark { cam: Camera::from_arr(&x), hit: hit.map(|n| n as f64 / PER as f64), err: er[er.len() / 2], hue: k, rgb: rgb.map(|v| v / n), top });
    }
    last
}

/// 在鼠标旁边找方框，最像的排在前面。第一个 strong() 就基本不会错；其余的只是可能，要拿别的线核对
pub fn seek(p: &Patch, prior: Prior) -> Vec<Mark> {
    if is_hud(p.at.0, p.at.1, p.w, p.h) {
        return Vec::new();
    }
    let mut out = seek_to(p, prior, FAR);
    if !out.iter().any(|m| m.strong()) {
        let deep = seek_to(p, prior, DEEP);
        // 平常距离里没有像样的，才看更远的
        if deep.first().is_some_and(|m| m.strong()) {
            return deep;
        }
        out.extend(deep.into_iter().filter(|m| m.cam.dist > FAR));
    }
    out
}
fn seek_to(p: &Patch, prior: Prior, top: f64) -> Vec<Mark> {
    let mut out: Vec<Mark> = Vec::new();
    let mid = |m: &Mark| m.cam.h3(p.w, p.h).at(0.5, 0.5);
    let g = [p.thread(0), p.thread(1)];
    // 先看鼠标底下；没有再看旁边：鼠标划得快、指着高处的屋檐栅栏时，方框会落在旁边的格子上
    for far in [0.3, 1.5] {
        for (k, g) in g.iter().enumerate() {
            let Some(g) = g else { continue };
            for m in rough(p, g, far, top).into_iter().filter_map(|c| fit(p, k, c, prior, 5.0)) {
                if !m.fair(p.w, p.h, top) || apart(&m.cam, p.at, p.w, p.h) > far + 0.1 {
                    continue;
                }
                let c = mid(&m);
                let same = out.iter().position(|o| {
                    let d = mid(o);
                    (d.0 - c.0).hypot(d.1 - c.1) < 4.0 && (o.cam.dist / m.cam.dist).ln().abs() < 0.03
                });
                match same {
                    Some(i) if m.score() > out[i].score() => out[i] = m,
                    Some(_) => {}
                    None => out.push(m),
                }
            }
        }
        if out.iter().any(|m| m.strong()) {
            break;
        }
    }
    out.sort_by(|a, b| (b.strong(), b.score()).partial_cmp(&(a.strong(), a.score())).unwrap_or(std::cmp::Ordering::Equal));
    out.truncate(5);
    out
}

/// 已经大致知道镜头时，只看鼠标所在的那一格（最多差三分之一格）。
/// 返回那一格的坐标，和以它为原点的方框。看不清就返回 None
pub fn near(p: &Patch, cam: &Camera) -> Option<((f64, f64), Mark)> {
    let q = cam.h3(p.w, p.h).inv()?.at(p.at.0, p.at.1);
    // 鼠标尖靠着边时，方框可能是隔壁那格
    let side = |v: f64| {
        let f = v - v.floor();
        [0.0, if f < 0.34 { -1.0 } else if f > 0.66 { 1.0 } else { 0.0 }].map(|d| v.floor() + d)
    };
    let (xs, ys) = (side(q.0), side(q.1));
    let mut cells = vec![(xs[0], ys[0]), (xs[1], ys[0]), (xs[0], ys[1]), (xs[1], ys[1])];
    cells.dedup();
    on(p, cam, &cells, 0.4)
}

/// 方框是不是画在这几格里的某一格上。鼠标最多在它外面 out 格
pub fn on(p: &Patch, cam: &Camera, cells: &[(f64, f64)], out: f64) -> Option<((f64, f64), Mark)> {
    if is_hud(p.at.0, p.at.1, p.w, p.h) {
        return None;
    }
    let hm = cam.h3(p.w, p.h);
    let q = hm.inv()?.at(p.at.0, p.at.1);
    let (a, b) = (hm.at(q.0 - 0.5, q.1), hm.at(q.0 + 0.5, q.1));
    let far = 0.3 * (a.0 - b.0).hypot(a.1 - b.1);
    let prior = Prior { pitch: cam.pitch, sd: 0.04 };
    let mut best: Option<((f64, f64), Mark)> = None;
    for k in 0..2 {
        for c in cells {
            let start = Camera { tx: cam.tx - c.0, ty: cam.ty - c.1, ..*cam };
            let Some(m) = fit(p, k, start, prior, far) else { continue };
            // 指着高处的台子，方框会显得特别近；大小和蓝图说的一样就信
            let fair = m.fair(p.w, p.h, DEEP) || (m.cam.dist / cam.dist).ln().abs() < 0.05;
            if m.strong() && fair && apart(&m.cam, p.at, p.w, p.h) < out && best.as_ref().is_none_or(|b| m.score() > b.1.score()) {
                best = Some((*c, m));
            }
        }
        if best.is_some() {
            break;
        }
    }
    best
}

/// 镜头不动，高 up 层的地面上那套格子长什么样（一层正好一格高）
pub fn lift(c: &Camera, up: f64) -> Camera {
    let (s, k) = c.yaw.sin_cos();
    Camera { dist: c.dist - up / c.pitch.sin(), tx: c.tx + s * up / c.pitch.tan(), ty: c.ty + k * up / c.pitch.tan(), ..*c }
}

/// 在画面某处量到的格子，和蓝图贴着的那套格子比，是怎么回事
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Fits {
    /// 同一层地面，差这么多格（整格错开不算）
    Same(f64),
    /// 在高几层的地面上，负数是低几层
    Layer(i32),
    /// 对不上，也说不清为什么
    Odd,
}

/// 在画面 at 那里量到的一格，四个角落在画面哪里
fn quad(new: &Camera, at: (f64, f64), w: f64, h: f64) -> Option<[(f64, f64); 4]> {
    let me = new.h3(w, h);
    let q = me.inv()?.at(at.0, at.1);
    let c = (q.0.floor(), q.1.floor());
    Some([(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)].map(|d: (f64, f64)| me.at(c.0 + d.0, c.1 + d.1)))
}

/// 这一格放到 k 的格子里：离整格差多少、大小差多少
fn gap(px: &[(f64, f64); 4], k: &Camera, w: f64, h: f64) -> (f64, f64) {
    let Some(i) = k.h3(w, h).inv() else { return (f64::MAX, f64::MAX) };
    let q = px.map(|p| i.at(p.0, p.1));
    let d = q.iter().map(|q| (q.0 - q.0.round()).hypot(q.1 - q.1.round())).fold(0.0, f64::max);
    let area = (0..4).map(|i| q[i].0 * q[(i + 1) % 4].1 - q[(i + 1) % 4].0 * q[i].1).sum::<f64>() * 0.5;
    (d, (area.abs().sqrt() - 1.0).abs())
}

/// 量到的这一格在蓝图贴着的那层上面几层（负数是下面）。高低差得再多也认；两种都说得通就返回 None
pub fn storey(new: &Camera, cam: &Camera, at: (f64, f64), span: std::ops::RangeInclusive<i32>, w: f64, h: f64) -> Option<i32> {
    let px = quad(new, at, w, h)?;
    let mut v: Vec<(f64, i32)> = span
        .map(|z| {
            let g = gap(&px, &lift(cam, z as f64), w, h);
            ((g.0 / 0.1).hypot(g.1 / 0.012), z)
        })
        .collect();
    v.sort_by(|a, b| a.0.total_cmp(&b.0));
    let sure = v.get(1).is_none_or(|b| b.0 > v[0].0 * 1.6 + 0.4);
    v.first().filter(|a| a.0 < 2.2 && sure).map(|a| a.1)
}

/// new 是在画面 at 那里量到的格子，cam 是蓝图贴着的格子
pub fn compare(new: &Camera, cam: &Camera, at: (f64, f64), w: f64, h: f64) -> Fits {
    let Some(px) = quad(new, at, w, h) else { return Fits::Odd };
    let gap = |k: &Camera| gap(&px, k, w, h);
    let (d, k) = gap(cam);
    // 高一层，格子会大百分之三到七，位置也跟着错开；蓝图的俯角差几度，大小也会差一点，所以位置要正好对上才算
    let up = [1, -1, 2, -2, 3, -3].map(|z| (z, gap(&lift(cam, z as f64)))).into_iter().min_by(|a, b| {
        let f = |g: (f64, f64)| (g.0 / 0.08).hypot(g.1 / 0.01);
        f(a.1).total_cmp(&f(b.1))
    });
    if let Some((z, g)) = up.filter(|(_, g)| k > 0.02 && g.0 < 0.08 && g.1 < 0.013 && g.0 < d * 0.6) {
        let _ = g;
        return Fits::Layer(z);
    }
    if d < 0.3 || k < 0.02 { Fits::Same(d) } else { Fits::Odd }
}

/// 粗找：按假定的俯角、转角把鼠标附近拉平，看哪里有四条边都亮的正方形。鼠标最多在它外面 out 格
fn rough(p: &Patch, g: &Gray, out: f64, top: f64) -> Vec<Camera> {
    let sins: [f64; 8] = [0.60, 0.645, 0.695, 0.75, 0.805, 0.865, 0.925, 0.985];
    let jobs: Vec<(f64, f64)> = sins.iter().flat_map(|s| (-15..15).map(move |a| (s.asin(), (a as f64 * 3.0).to_radians()))).collect();
    let nt = std::thread::available_parallelism().map_or(4, |n| n.get()).clamp(1, 10);
    let mut all: Vec<(f32, Camera)> = std::thread::scope(|sc| {
        let run: Vec<_> = (0..nt)
            .map(|t| {
                let jobs = &jobs;
                sc.spawn(move || jobs.iter().skip(t).step_by(nt).filter_map(|j| squares(p, g, j.0, j.1, out, top)).collect::<Vec<_>>())
            })
            .collect();
        run.into_iter().flat_map(|h| h.join().unwrap_or_default()).collect()
    });
    all.sort_by(|a, b| b.0.total_cmp(&a.0));
    // 同一个方框留一两个就够，多给别的机会
    let mut out: Vec<(Camera, (f64, f64))> = Vec::new();
    for (_, c) in all {
        let m = c.h3(p.w, p.h).at(0.5, 0.5);
        if out.iter().filter(|o| (o.1.0 - m.0).hypot(o.1.1 - m.1) < 4.0 && (o.0.dist / c.dist).ln().abs() < 0.08).count() < 2 {
            out.push((c, m));
            if out.len() == 6 {
                break;
            }
        }
    }
    out.into_iter().map(|c| c.0).collect()
}

fn squares(p: &Patch, g: &Gray, pitch: f64, yaw: f64, out: f64, top: f64) -> Option<(f32, Camera)> {
    const ST: f64 = 0.0012;
    const N: usize = 168;
    const D: usize = 2;
    let hm = Camera { pitch, yaw, dist: 1.0, tx: 0.0, ty: 0.0 }.h3(p.w, p.h);
    let c = hm.inv()?.at(p.at.0, p.at.1);
    let mut buf = vec![f32::NAN; N * N];
    for j in 0..N {
        let v = c.1 + (j as f64 - N as f64 * 0.5) * ST;
        for i in 0..N {
            let u = c.0 + (i as f64 - N as f64 * 0.5) * ST;
            if hm.w(u, v) > 0.05 {
                let q = hm.at(u, v);
                if let Some(x) = g.bil(q.0 - p.x0, q.1 - p.y0) {
                    buf[j * N + i] = x;
                }
            }
        }
    }
    // 竖线、横线各自的清楚程度，沿着线累加好，之后每条边一减就得
    let (mut cv, mut ch) = (vec![0.0f32; (N + 1) * N], vec![0.0f32; (N + 1) * N]);
    for a in D..N - D {
        let (mut sv, mut sh) = (0.0, 0.0);
        for b in 0..N {
            let r = |k: usize, s: usize| {
                let v = buf[k] - buf[k - D * s].max(buf[k + D * s]);
                if v.is_nan() { 0.0 } else { v.clamp(0.0, 40.0) }
            };
            // cv[x][y]：第 x 列前 y 个；ch[y][x]：第 y 行前 x 个
            sv += r(b * N + a, 1);
            sh += r(a * N + b, N);
            cv[a * (N + 1) + b + 1] = sv;
            ch[a * (N + 1) + b + 1] = sh;
        }
    }
    let mut best = (12.0f32, 0, 0, 0);
    // 框线中心围成的正方形边长 n 个取样点
    let size = |dist: f64| (1.0 - 2.0 * INSET) / dist / ST;
    let (lo, hi) = (size(top * slack(p.w, p.h) * 0.98) as usize, size(CLOSE).ceil() as usize);
    let mid = N / 2;
    for n in lo..=hi {
        let cut = (n as f64 * 0.16) as usize;
        let far = (n as f64 * out) as usize;
        let from = (mid + D).saturating_sub(n + far).max(D);
        let to = (mid + far).min(N - D - n - 1);
        let k = 1.0 / (n - 2 * cut) as f32;
        let line = |c: &[f32], a: usize, b: usize| (c[a * (N + 1) + b + n - cut] - c[a * (N + 1) + b + cut]) * k;
        for x in from..=to {
            for y in from..=to {
                let (a, b) = (line(&cv, x, y), line(&cv, x + n, y));
                if a.max(b) < 3.0 {
                    continue;
                }
                let e = [a, b, line(&ch, y, x), line(&ch, y + n, x)];
                let z = e.iter().sum::<f32>() + 3.0 * e.iter().copied().fold(f32::MAX, f32::min);
                if z > best.0 {
                    best = (z, x, y, n);
                }
            }
        }
    }
    let (z, x, y, n) = best;
    if n == 0 {
        return None;
    }
    let cell = n as f64 * ST / (1.0 - 2.0 * INSET);
    let u0 = c.0 + (x as f64 - N as f64 * 0.5) * ST - cell * INSET;
    let v0 = c.1 + (y as f64 - N as f64 * 0.5) * ST - cell * INSET;
    Some((z, Camera { pitch, yaw, dist: 1.0 / cell, tx: -u0 / cell, ty: -v0 / cell }))
}
