//! 快速跟随：把记住的画面直接对到当前画面上，只求真实镜头的 5 个量（俯角、转角、远近、左右、前后）。
//!
//! 游戏镜头从不左右倾斜，实机录像里这 5 个量和画面只差约 0.1 像素，所以不需要把镜头摆正。
//! 一帧只要几毫秒，比逐点找特征快得多；镜头猛地一甩、对不上时才退回特征匹配。

use crate::geom::{is_hud, solve5, Camera, H3};
use crate::img::Gray;
use crate::mark::lift;
use crate::pins::Pins;
use crate::terrain::Relief;
use crate::track::{match_frames, moved, Focus, Follow, Frame};

const LEVELS: usize = 4;
/// 每个小块取 4×4 个点
const N: usize = 16;
const MAX_KEYS: usize = 12;

/// 逐层缩小一半的画面
#[derive(Clone)]
pub struct Pyramid(Vec<Gray>);

impl Pyramid {
    pub fn new(g: &Gray) -> Pyramid {
        let mut v = vec![g.clone()];
        for i in 1..LEVELS {
            let n = v[i - 1].half();
            v.push(n);
        }
        Pyramid(v)
    }
}

/// 一小块地面：16 个点的格子坐标和亮度（已减去平均，天色变化、飘过的薄雾不影响）
struct Patch {
    /// 这块地比蓝图贴着的那层高几层
    z: i32,
    g: [(f64, f64); N],
    v: [f32; N],
    pw: f32,
}

struct Key {
    cam: Camera,
    pyr: Pyramid,
    lv: Vec<Vec<Patch>>,
    /// 用到了哪几层
    zs: Vec<i32>,
    feat: Option<Frame>,
}

fn lay(l: usize, p: f64) -> f64 {
    // 原层坐标 -> 第 l 层坐标（像素中心对齐）
    let k = (1usize << l) as f64;
    (p + 0.5) / k - 0.5
}

impl Key {
    /// land 是地面的高低，和蓝图格子 -> 地面坐标的换法；没有就当一整片平地
    fn new(pyr: &Pyramid, cam: Camera, land: Option<(&Relief, &H3)>) -> Option<Key> {
        let (w, h) = (pyr.0[0].w as f64, pyr.0[0].h as f64);
        let inv = cam.h3(w, h).inv()?;
        let planes = land.map(|(r, f)| (r.planes(&cam, f, w, h), r.base));
        let mut lv = Vec::new();
        for (l, g) in pyr.0.iter().enumerate() {
            let k = (1usize << l) as f64;
            // 每个小方格里挑一块花纹最清楚的
            let cell = [36usize, 24, 14, 10][l];
            let mut out = Vec::new();
            let m = 4;
            let mut y0 = m;
            while y0 + cell + m <= g.h {
                let mut x0 = m;
                while x0 + cell + m <= g.w {
                    let mut best = (0.0f32, 0, 0);
                    let step = if l == 0 { 3 } else { 2 };
                    for y in (y0..y0 + cell).step_by(step) {
                        for x in (x0..x0 + cell).step_by(step) {
                            // 两个方向都有变化的角最有用，单方向的边也留着
                            let d = |a: usize, b: usize| g.d[a] - g.d[b];
                            let i = y * g.w + x;
                            let (mut xx, mut yy, mut xy) = (0.0f32, 0.0f32, 0.0f32);
                            for (dx, dy) in [(0isize, 0isize), (2, 0), (-2, 0), (0, 2), (0, -2)] {
                                let j = (i as isize + dx + dy * g.w as isize) as usize;
                                let (a, b) = (d(j + 1, j - 1), d(j + g.w, j - g.w));
                                xx += a * a;
                                yy += b * b;
                                xy += a * b;
                            }
                            let e = (xx + yy) * 0.5 - (((xx - yy) * 0.5).powi(2) + xy * xy).sqrt();
                            let s = e + 0.05 * (xx + yy);
                            if s > best.0 {
                                best = (s, x, y);
                            }
                        }
                    }
                    x0 += cell;
                    if best.0 < 1.5 {
                        continue;
                    }
                    let (bx, by) = (best.1 as f64, best.2 as f64);
                    let mut p = Patch { z: 0, g: [(0.0, 0.0); N], v: [0.0; N], pw: 0.0 };
                    let mut ok = true;
                    // 四个角都落在同一层的顶面上才用；跨着崖边、贴着崖壁的说不准多高
                    let mut up = None;
                    if let Some((pl, base)) = &planes {
                        let zs = [(-2.4, -2.4), (2.4, -2.4), (-2.4, 2.4), (2.4, 2.4)].map(|d| {
                            let t = pl.hit(((bx + d.0 + 0.5) * k - 0.5, (by + d.1 + 0.5) * k - 0.5))?;
                            (!t.side).then_some(t.level - base)
                        });
                        match zs[0].filter(|z| zs.iter().all(|o| *o == Some(*z))) {
                            Some(z) if z != 0 => (p.z, up) = (z, lift(&cam, z as f64).h3(w, h).inv()),
                            Some(_) => {}
                            None => continue,
                        }
                    }
                    let inv = up.as_ref().unwrap_or(&inv);
                    for i in 0..N {
                        let (u, v) = (bx + ((i % 4) as f64 - 1.5) * 1.6, by + ((i / 4) as f64 - 1.5) * 1.6);
                        let q = ((u + 0.5) * k - 0.5, (v + 0.5) * k - 0.5);
                        match g.bil(u, v) {
                            Some(c) if !is_hud(q.0, q.1, w, h) => {
                                p.v[i] = c;
                                p.g[i] = inv.at(q.0, q.1);
                            }
                            _ => {
                                ok = false;
                                break;
                            }
                        }
                    }
                    if !ok {
                        continue;
                    }
                    let a = p.v.iter().sum::<f32>() / N as f32;
                    p.v.iter_mut().for_each(|c| *c -= a);
                    p.pw = p.v.iter().map(|c| c * c).sum();
                    if p.pw > 4.0 {
                        out.push(p);
                    }
                }
                y0 += cell;
            }
            lv.push(out);
        }
        // 存档和眼前的地面对不上（多半还没摆准），退回当平地看
        if land.is_some() && lv.iter().map(Vec::len).sum::<usize>() < 80 {
            return Key::new(pyr, cam, None);
        }
        let mut zs: Vec<i32> = lv.iter().flatten().map(|p: &Patch| p.z).collect();
        zs.sort_unstable();
        zs.dedup();
        Some(Key { cam, pyr: pyr.clone(), lv, zs, feat: None })
    }
    fn feat(&mut self) -> &Frame {
        self.feat.get_or_insert_with(|| Frame::new(&self.pyr.0[0]))
    }
}

/// 对齐的可信程度
#[derive(Debug, Clone, Copy, Default)]
pub struct Fit {
    /// 对得上的小块占多少
    pub ok: f64,
    pub n: usize,
}

type Area = (f64, f64, f64, f64);

/// 蓝图范围内的地面最重要；别的高度的台阶、栅栏会往别处动
fn weight(a: &Area, g: (f64, f64)) -> f64 {
    let d = (a.0 - g.0).max(g.0 - a.2).max(a.1 - g.1).max(g.1 - a.3).max(0.0);
    if d <= 1.5 { 1.0 } else { (1.0 - (d - 1.5) / 8.0).max(0.12) }
}

/// 从 cam 出发，把 key 对到画面 p 上
fn align(key: &Key, p: &Pyramid, mut cam: Camera, area: &Area, from: usize) -> (Camera, Fit) {
    let (w, h) = (p.0[0].w as f64, p.0[0].h as f64);
    let mut fit = Fit::default();
    for l in (0..=from).rev() {
        let g = &p.0[l];
        let k = (1usize << l) as f64;
        // 以画面中心对着的格子为原点改写，参数之间少牵连
        let iters = if l == 0 { 5 } else { 8 };
        let mut lam = 1e-3;
        let mut last = f64::MAX;
        let mut prev = cam;
        for it in 0..=iters {
            let x = cam.arr();
            let unit = [0.004, 0.004, cam.dist * 0.004, 0.02, 0.02];
            // 每一层地面各有一套换算
            let all: Vec<(i32, H3, Vec<H3>)> = key
                .zs
                .iter()
                .map(|z| {
                    let up = |c: &Camera| if *z == 0 { c.h3(w, h) } else { lift(c, *z as f64).h3(w, h) };
                    let near = (0..5).map(|i| {
                        let mut y = x;
                        y[i] += unit[i];
                        up(&Camera::from_arr(&y))
                    });
                    (*z, up(&cam), near.collect())
                })
                .collect();
            let (mut ata, mut atb) = ([[0.0f64; 5]; 5], [0.0f64; 5]);
            let (mut cost, mut wsum, mut good, mut seen, mut n) = (0.0, 0.0, 0.0, 0.0, 0usize);
            'p: for q in &key.lv[l] {
                let fw = weight(area, q.g[5]);
                let Some((_, hm, hs)) = all.iter().find(|a| a.0 == q.z) else { continue };
                let mut v = [0.0f32; N];
                let mut j = [[0.0f32; 5]; N];
                for i in 0..N {
                    let c = q.g[i];
                    if hm.w(c.0, c.1) <= 0.05 {
                        continue 'p;
                    }
                    let s = hm.at(c.0, c.1);
                    if is_hud(s.0, s.1, w, h) {
                        continue 'p;
                    }
                    let (u, t) = (lay(l, s.0), lay(l, s.1));
                    let (Some(m), Some(a), Some(b), Some(d), Some(e)) = (g.bil(u, t), g.bil(u + 0.8, t), g.bil(u - 0.8, t), g.bil(u, t + 0.8), g.bil(u, t - 0.8)) else { continue 'p };
                    v[i] = m;
                    let (gx, gy) = ((a - b) / 1.6, (d - e) / 1.6);
                    for (z, o) in hs.iter().enumerate() {
                        let r = o.at(c.0, c.1);
                        j[i][z] = gx * ((r.0 - s.0) / k) as f32 + gy * ((r.1 - s.1) / k) as f32;
                    }
                }
                let a = v.iter().sum::<f32>() / N as f32;
                v.iter_mut().for_each(|c| *c -= a);
                let vv: f32 = v.iter().map(|c| c * c).sum();
                let vt: f32 = v.iter().zip(&q.v).map(|(a, b)| a * b).sum();
                let cc = vt / (vv * q.pw).sqrt().max(1e-3);
                seen += fw;
                n += 1;
                if cc > 0.75 {
                    good += fw;
                }
                // 对不上的（别的高度、鼠标、飘落的雪花、新铺的砖）不参与
                let loose = if it < 3 { -0.2 } else { 0.35 };
                if cc < loose {
                    cost += fw;
                    wsum += fw;
                    continue;
                }
                let gain = (vt / q.pw).clamp(0.4, 2.5);
                let rw = fw * ((cc as f64 - loose as f64) / (1.0 - loose as f64)).powi(2) / (q.pw as f64 + 24.0);
                cost += fw * (1.0 - cc as f64);
                wsum += fw;
                let mut mj = [0.0f32; 5];
                for r in &j {
                    for z in 0..5 {
                        mj[z] += r[z] / N as f32;
                    }
                }
                for i in 0..N {
                    let e = (gain * q.v[i] - v[i]) as f64;
                    let mut r = [0.0f64; 5];
                    for z in 0..5 {
                        r[z] = (j[i][z] - mj[z]) as f64;
                    }
                    for a in 0..5 {
                        atb[a] += rw * r[a] * e;
                        for b in 0..5 {
                            ata[a][b] += rw * r[a] * r[b];
                        }
                    }
                }
            }
            fit = Fit { ok: if seen > 0.0 { good / seen } else { 0.0 }, n };
            if n < 12 {
                break;
            }
            let c = cost / wsum.max(1e-9);
            if c > last + 1e-4 && it > 3 {
                // 越走越差，退回去
                cam = prev;
                break;
            }
            if it == iters {
                break;
            }
            last = c;
            prev = cam;
            for i in 0..5 {
                ata[i][i] = ata[i][i] * (1.0 + lam) + 1e-9;
            }
            let Some(d) = solve5(ata, atb) else { break };
            lam *= 0.5;
            let mut y = x;
            for i in 0..5 {
                y[i] += d[i].clamp(-60.0, 60.0) * unit[i];
            }
            y[0] = y[0].clamp(0.5, 1.5707);
            y[2] = y[2].clamp(6.0, 120.0);
            cam = Camera::from_arr(&y);
            // 走得很小就换下一层
            let far = d[0].abs().max(d[1].abs()).max(d[2].abs()).max(d[3].abs()).max(d[4].abs());
            if far < 0.02 {
                break;
            }
        }
    }
    (cam, fit)
}

/// 跟随器。坐标都在识别用的缩小画面里。
#[derive(Default)]
pub struct Follower {
    keys: Vec<Key>,
    cur: usize,
    cam: Option<Camera>,
    /// 每帧大约怎么动，用来猜下一帧
    vel: [f64; 5],
    /// 蓝图格子 -> 跟随用的地面坐标（挪动、旋转蓝图只改它；手动拖四角留下的小变形也记在这里）
    fix: Option<H3>,
    last: Option<Frame>,
    /// 最近凭方框量过的格点，用来把位置越修越准
    pub pins: Pins,
    /// 地面的高低（改地形时才有），有了它，满屏台阶也不会跟偏
    pub relief: Option<Relief>,
    pub lost_frames: u32,
    /// 镜头没动、画面却变了不少，连着多少帧了
    stale: u32,
    pub fit: Fit,
    size: (f64, f64),
}

impl Follower {
    pub fn active(&self) -> bool {
        self.cam.is_some()
    }
    pub fn clear(&mut self) {
        *self = Follower::default();
    }
    pub fn camera(&self) -> Option<Camera> {
        self.cam
    }
    /// 以当前画面和已对好的位置重新开始
    pub fn anchor(&mut self, g: &Gray, h: H3) -> bool {
        let relief = self.relief.take();
        self.clear();
        self.relief = relief;
        self.size = (g.w as f64, g.h as f64);
        let Some((mut cam, _)) = Camera::from_h3(&h, self.size.0, self.size.1) else { return false };
        // 整座岛那么大的蓝图，原点可能远在镜头背后，换成画面中间的格子当原点
        if cam.tx.abs().max(cam.ty.abs()) > 40.0 {
            (cam.tx, cam.ty) = (cam.tx.fract(), cam.ty.fract());
        }
        let Some(i) = cam.h3(self.size.0, self.size.1).inv() else { return false };
        let pyr = Pyramid::new(g);
        let fix = i.mul(&h);
        let Some(k) = Key::new(&pyr, cam, self.relief.as_ref().map(|r| (r, &fix))) else { return false };
        self.fix = Some(fix);
        self.keys.push(k);
        self.cam = Some(cam);
        true
    }
    pub fn pose(&self) -> Option<H3> {
        self.pose_of(&self.cam?)
    }
    /// 某个镜头位置下，蓝图格子 -> 画面
    pub fn pose_of(&self, c: &Camera) -> Option<H3> {
        Some(c.h3(self.size.0, self.size.1).mul(&self.fix?).normalized())
    }
    /// 蓝图在格子里挪动、旋转（c 右乘）
    pub fn shift(&mut self, c: &H3) {
        self.fix = self.fix.map(|f| f.mul(c).normalized());
        self.pins.shift(c);
    }
    /// 位置修正（m 右乘）。修得多就以当前画面重新记，镜头的角度才跟着对；修得少接着用记住的画面
    pub fn correct(&mut self, g: &Gray, m: &H3, much: bool) {
        let mut pins = std::mem::take(&mut self.pins);
        pins.fixed(m);
        self.fix = self.fix.map(|f| f.mul(m).normalized());
        if let Some(h) = self.pose().filter(|_| much) {
            self.anchor(g, h);
        }
        self.pins = pins;
    }
    fn area(&self, a: Area) -> Area {
        let Some(f) = self.fix else { return a };
        let q = [f.at(a.0, a.1), f.at(a.2, a.1), f.at(a.0, a.3), f.at(a.2, a.3)];
        let m = |v: fn(f64, f64) -> f64, k: fn(&(f64, f64)) -> f64| q.iter().map(k).reduce(v).unwrap_or(0.0);
        (m(f64::min, |p| p.0), m(f64::min, |p| p.1), m(f64::max, |p| p.0), m(f64::max, |p| p.1))
    }
    /// 记住的画面里，和 cam 看到的最像的一张，和差多远（0 一样，1 刚好不能用）；没有够像的就返回 None
    fn nearest(&self, cam: &Camera) -> Option<(usize, f64)> {
        let score = |k: &Key| {
            let z = (k.cam.dist / cam.dist).ln().abs() / 0.30;
            let t = (k.cam.tx - cam.tx).hypot(k.cam.ty - cam.ty) / (cam.dist * 0.30);
            let y = (k.cam.yaw - cam.yaw).sin().abs().max((1.0 - (k.cam.yaw - cam.yaw).cos()) * 2.0) / 0.45;
            let p = (k.cam.pitch - cam.pitch).abs() / 0.22;
            z.max(t).max(y).max(p)
        };
        let (i, s) = self.keys.iter().enumerate().map(|(i, k)| (i, score(k))).min_by(|a, b| a.1.total_cmp(&b.1))?;
        (s < 1.0).then_some((i, s))
    }

    /// 喂一帧。`area` 是蓝图占的格子范围。
    pub fn step(&mut self, g: &Gray, area: Area) -> (Follow, Option<H3>) {
        let Some(cam) = self.cam else { return (Follow::Lost, None) };
        let area = self.area(area);
        let p = Pyramid::new(g);
        let good = |f: &Fit| f.n >= 25 && f.ok >= 0.42;
        let mut res: Option<(Camera, Fit)> = None;
        if self.lost_frames == 0 {
            // 先按惯性猜，不行再从原地找
            let moving = self.vel.iter().zip([0.002, 0.002, 0.03, 0.03, 0.03]).any(|(v, t)| v.abs() > t);
            let mut guess = Vec::new();
            if moving {
                let mut y = cam.arr();
                y.iter_mut().zip(&self.vel).for_each(|(a, v)| *a += v);
                y[0] = y[0].clamp(0.5, 1.5707);
                y[2] = y[2].max(6.0);
                guess.push(Camera::from_arr(&y));
            }
            guess.push(cam);
            for c in guess {
                let r = align(&self.keys[self.cur], &p, c, &area, LEVELS - 1);
                if good(&r.1) && res.as_ref().map_or(true, |b| r.1.ok > b.1.ok) {
                    res = Some(r);
                }
                if res.as_ref().is_some_and(|r| r.1.ok > 0.6) {
                    break;
                }
            }
        }
        if res.is_none() {
            res = self.search(&p, &area).filter(|r| good(&r.1));
        }
        let Some((c, fit)) = res else {
            self.lost_frames += 1;
            self.vel = [0.0; 5];
            return (Follow::Lost, None);
        };
        let was_lost = self.lost_frames > 0;
        self.lost_frames = 0;
        self.fit = fit;
        let (a, b) = (cam.arr(), c.arr());
        for i in 0..5 {
            self.vel[i] = if was_lost { 0.0 } else { b[i] - a[i] };
        }
        self.cam = Some(c);
        // 换到更像的那张画面；都不像就记一张新的（只在证据足时记，免得记错）。
        // 树、房子多的地方，转一点角度就对不上一大半，要趁还对得准时早点记
        match self.nearest(&c) {
            Some((i, s)) if i != self.cur || s < 0.3 || fit.ok > 0.55 => self.cur = i,
            _ if fit.ok > 0.5 && fit.n >= 40 => {
                if let Some(k) = Key::new(&p, c, self.relief.as_ref().zip(self.fix.as_ref())) {
                    if self.keys.len() >= MAX_KEYS {
                        // 第一张是对齐时的，永远留着
                        self.keys.remove(1);
                    }
                    self.keys.push(k);
                    self.cur = self.keys.len() - 1;
                }
            }
            Some((i, _)) => self.cur = i,
            None => {}
        }
        let still = a.iter().zip(&b).zip([2e-4, 2e-4, 4e-3, 6e-3, 6e-3]).all(|((x, y), t)| (x - y).abs() < t);
        // 镜头停着，地上的砖越铺越多：趁还认得，把记住的画面换成现在的。不换的话铺到一半就全对不上了
        self.stale = if still && !was_lost && fit.ok > 0.5 && fit.ok < 0.8 && fit.n >= 40 { self.stale + 1 } else { 0 };
        if self.stale >= 5 {
            self.stale = 0;
            if let Some(k) = Key::new(&p, c, self.relief.as_ref().zip(self.fix.as_ref())) {
                self.keys[self.cur] = k;
            }
        }
        // 六格外大约挪了多少格
        self.pins.went((b[3] - a[3]).hypot(b[4] - a[4]) + 6.0 * ((b[0] - a[0]).abs() + (b[1] - a[1]).abs() + (b[2] / a[2]).ln().abs()));
        (if still && !was_lost { Follow::Still } else { Follow::Moved }, self.pose())
    }

    /// 对不上时的后备：拿特征点和记住的画面逐张比，再精细对齐
    fn search(&mut self, p: &Pyramid, area: &Area) -> Option<(Camera, Fit)> {
        let f = Frame::new(&p.0[0]);
        // 画面没变就不用再找一遍
        if self.lost_frames > 0 && self.last.as_ref().is_some_and(|l| moved(l, &f) < 0.004) && self.lost_frames % 12 != 0 {
            return None;
        }
        let (w, h) = self.size;
        let mut best: Option<(Camera, Fit, usize)> = None;
        let mut order: Vec<usize> = (0..self.keys.len()).collect();
        order.sort_by_key(|i| (*i != self.cur, *i));
        for i in order {
            let kc = self.keys[i].cam;
            let Some(inv) = kc.h3(w, h).inv() else { continue };
            let fo = Focus { inv, x0: area.0, y0: area.1, x1: area.2, y1: area.3 };
            let Some((m, n, r)) = match_frames(self.keys[i].feat(), &f, None, Some(&fo)) else { continue };
            if n < 14 || r < 0.15 {
                continue;
            }
            let Some((c, _)) = Camera::from_h3(&m.mul(&kc.h3(w, h)), w, h) else { continue };
            let (c, fit) = align(&self.keys[i], p, c, area, 2);
            if fit.n >= 25 && best.as_ref().map_or(true, |b| fit.ok > b.1.ok) {
                best = Some((c, fit, i));
            }
            if best.as_ref().is_some_and(|b| b.1.ok > 0.6) {
                break;
            }
        }
        self.last = Some(f);
        best.map(|(c, f, i)| {
            self.cur = i;
            (c, f)
        })
    }
}

/// 从截图到蓝图画上去总要几十毫秒，镜头在动时按当前速度往前推一点，蓝图才不拖后腿。
#[derive(Default)]
pub struct Glide(Vec<(f64, [f64; 5])>);

impl Glide {
    pub fn clear(&mut self) {
        self.0.clear();
    }
    /// 记下 t 秒时的镜头
    pub fn push(&mut self, t: f64, c: &Camera) {
        let x = c.arr();
        if self.0.last().is_some_and(|l| t - l.0 > 0.12 || t <= l.0 || (l.1[1] - x[1]).abs() > 0.5) {
            self.0.clear();
        }
        self.0.push((t, x));
        if self.0.len() > 3 {
            self.0.remove(0);
        }
    }
    /// 再过 lead 秒镜头大概在哪。没在动就原样返回，免得发抖
    pub fn ahead(&self, lead: f64) -> Option<Camera> {
        let (a, b) = (self.0.first()?, self.0.last()?);
        let dt = b.0 - a.0;
        let mut x = b.1;
        if self.0.len() < 2 || dt < 0.004 {
            return Some(Camera::from_arr(&x));
        }
        let v: Vec<f64> = (0..5).map(|i| (b.1[i] - a.1[i]) / dt).collect();
        // 每秒：0.4 度、0.3% 远近、0.15 格以下算没动
        if v[0].abs().max(v[1].abs()) > 0.007 || v[2].abs() > 0.003 * x[2] || v[3].hypot(v[4]) > 0.15 {
            for i in 0..5 {
                x[i] += v[i] * lead.clamp(0.0, 0.1) * 0.8;
            }
            x[0] = x[0].clamp(0.5, 1.5707);
            x[2] = x[2].max(6.0);
        }
        Some(Camera::from_arr(&x))
    }
}
