//! 镜头跟随：拿当前画面和「记住的画面」比对特征点，算出镜头怎么动了。
//!
//! 始终和关键画面比，而不是和上一帧比，所以不会越跟越偏；转走再转回来也能凭关键画面找回位置。

use crate::geom::{is_hud, H3};
use crate::img::Gray;

const PATCH: i32 = 13;
const MAX_FEAT: usize = 900;
const MAX_KEYS: usize = 14;

#[derive(Clone)]
struct Feat {
    x: f32,
    y: f32,
    d: [u64; 4],
}

#[derive(Clone)]
pub struct Frame {
    feats: Vec<Feat>,
    /// 8x 缩略图，用来判断画面有没有动
    thumb: Vec<f32>,
}

fn pattern() -> [(i8, i8, i8, i8); 256] {
    // 固定种子的伪随机点对，集中在中心附近
    let mut s: u32 = 0x9E37_79B9;
    let mut r = || {
        let mut acc = 0i32;
        for _ in 0..3 {
            s ^= s << 13;
            s ^= s >> 17;
            s ^= s << 5;
            acc += (s % 17) as i32 - 8;
        }
        (acc / 2).clamp(-10, 10) as i8
    };
    let mut p = [(0, 0, 0, 0); 256];
    for q in p.iter_mut() {
        *q = (r(), r(), r(), r());
        if q.0 == q.2 && q.1 == q.3 {
            q.2 += 3;
        }
    }
    p
}

impl Frame {
    pub fn new(g: &Gray) -> Frame {
        let pat = pattern();
        let mut feats = Vec::new();
        let (w0, h0) = (g.w as f64, g.h as f64);
        let mut lv = g.blur5();
        let mut scale = 1.0f64;
        for (li, quota) in [(0, MAX_FEAT * 6 / 10), (1, MAX_FEAT * 4 / 10)] {
            if li > 0 {
                lv = lv.half();
                scale *= 2.0;
            }
            extract(&lv, scale, w0, h0, quota, &pat, &mut feats);
        }
        Frame { feats, thumb: thumb(g) }
    }
    pub fn len(&self) -> usize {
        self.feats.len()
    }
    pub fn is_empty(&self) -> bool {
        self.feats.is_empty()
    }
}

fn thumb(g: &Gray) -> Vec<f32> {
    let (tw, th) = (g.w / 8, g.h / 8);
    let mut t = Vec::with_capacity(tw * th);
    for y in 0..th {
        for x in 0..tw {
            if is_hud(x as f64 * 8.0 + 4.0, y as f64 * 8.0 + 4.0, g.w as f64, g.h as f64) {
                continue;
            }
            let mut s = 0.0;
            for k in 0..4 {
                s += g.at(x * 8 + 1 + k * 2, y * 8 + 1 + k * 2) + g.at(x * 8 + 7 - k * 2, y * 8 + 1 + k * 2);
            }
            t.push(s / 8.0);
        }
    }
    t
}

/// 两帧之间有多少比例的小块明显变了
pub fn moved(a: &Frame, b: &Frame) -> f32 {
    changed(&a.thumb, &b.thumb)
}

fn changed(a: &[f32], b: &[f32]) -> f32 {
    if a.len() != b.len() || a.is_empty() {
        return 1.0;
    }
    a.iter().zip(b).filter(|(x, y)| (*x - *y).abs() > 3.0).count() as f32 / a.len() as f32
}

const RING: [(i32, i32); 16] = [
    (0, -3), (1, -3), (2, -2), (3, -1), (3, 0), (3, 1), (2, 2), (1, 3),
    (0, 3), (-1, 3), (-2, 2), (-3, 1), (-3, 0), (-3, -1), (-2, -2), (-1, -3),
];

fn extract(g: &Gray, sc: f64, w0: f64, h0: f64, quota: usize, pat: &[(i8, i8, i8, i8); 256], out: &mut Vec<Feat>) {
    let (w, h) = (g.w as i32, g.h as i32);
    let m = PATCH + 3;
    if w < 3 * m || h < 3 * m {
        return;
    }
    // 雪地、夜晚反差很低，阈值放低，再靠分格限量保证分布均匀
    const T: f32 = 3.5;
    const CELL: i32 = 32;
    let (gw, gh) = (w / CELL + 1, h / CELL + 1);
    let mut cells: Vec<Vec<(f32, i32, i32)>> = vec![Vec::new(); (gw * gh) as usize];
    let ringo: Vec<isize> = RING.iter().map(|(x, y)| (y * w + x) as isize).collect();
    let mut score = vec![0.0f32; (w * h) as usize];
    let fast_row = |y: i32, out: &mut [f32]| {
        if y < m || y >= h - m {
            return;
        }
        for x in m..w - m {
            let i = (y * w + x) as usize;
            let c = g.d[i];
            let p = |k: usize| g.d[(i as isize + ringo[k]) as usize];
            // 连续 9 点必然盖住相邻的两个正方向，先用四个点快速排除
            let q = [p(0) - c, p(4) - c, p(8) - c, p(12) - c];
            if !(0..4).any(|k| (q[k] > T && q[(k + 1) & 3] > T) || (q[k] < -T && q[(k + 1) & 3] < -T)) {
                continue;
            }
            let (mut hi, mut lo) = (0u32, 0u32);
            let mut s = 0.0;
            for k in 0..16 {
                let d = p(k) - c;
                hi |= ((d > T) as u32) << k;
                lo |= ((d < -T) as u32) << k;
                s += (d.abs() - T).max(0.0);
            }
            let run9 = |v: u32| {
                let mut v = v | (v << 16);
                v &= v >> 1;
                v &= v >> 2;
                v &= v >> 4;
                v & (v >> 1) != 0
            };
            if run9(hi) || run9(lo) {
                out[x as usize] = s;
            }
        }
    };
    const ROWS: usize = 24;
    let next = std::sync::Mutex::new(score.chunks_mut(w as usize * ROWS).enumerate());
    std::thread::scope(|sc| {
        for _ in 0..4 {
            sc.spawn(|| loop {
                let Some((bi, band)) = next.lock().unwrap().next() else { break };
                for (k, row) in band.chunks_mut(w as usize).enumerate() {
                    fast_row((bi * ROWS + k) as i32, row);
                }
            });
        }
    });
    for y in m..h - m {
        for x in m..w - m {
            let i = (y * w + x) as usize;
            let s = score[i];
            if s <= 0.0 || is_hud(x as f64 * sc, y as f64 * sc, w0, h0) {
                continue;
            }
            let mut mx = true;
            'o: for dy in -2..=2 {
                for dx in -2..=2 {
                    let t = score[((y + dy) * w + x + dx) as usize];
                    if t > s || (t == s && (dy, dx) < (0, 0)) {
                        mx = false;
                        break 'o;
                    }
                }
            }
            if mx {
                cells[((y / CELL) * gw + x / CELL) as usize].push((s, x, y));
            }
        }
    }
    for c in cells.iter_mut() {
        c.sort_by(|a, b| b.0.total_cmp(&a.0));
    }
    let mut picked = Vec::new();
    let mut depth = 0;
    while picked.len() < quota && depth < 12 {
        let before = picked.len();
        for c in &cells {
            if let Some(v) = c.get(depth) {
                picked.push(*v);
            }
        }
        if picked.len() == before {
            break;
        }
        depth += 1;
    }
    picked.truncate(quota);
    for (_, x, y) in picked {
        // 主方向：灰度质心
        let (mut mx, mut my) = (0.0f32, 0.0f32);
        for dy in -9i32..=9 {
            for dx in -9i32..=9 {
                if dx * dx + dy * dy <= 81 {
                    let v = g.d[((y + dy) * w + x + dx) as usize];
                    mx += dx as f32 * v;
                    my += dy as f32 * v;
                }
            }
        }
        let a = my.atan2(mx);
        let (s, c) = a.sin_cos();
        let rd = |px: i8, py: i8| {
            let (fx, fy) = (px as f32, py as f32);
            let qx = ((c * fx - s * fy).round() as i32).clamp(-PATCH, PATCH);
            let qy = ((s * fx + c * fy).round() as i32).clamp(-PATCH, PATCH);
            g.d[((y + qy) * w + x + qx) as usize]
        };
        let mut d = [0u64; 4];
        for (k, p) in pat.iter().enumerate() {
            if rd(p.0, p.1) < rd(p.2, p.3) {
                d[k >> 6] |= 1 << (k & 63);
            }
        }
        // 亚像素
        let q = |dx: i32, dy: i32| score[((y + dy) * w + x + dx) as usize];
        let sub = |a: f32, b: f32, c: f32| {
            let k = a - 2.0 * b + c;
            if k < -1e-3 { ((a - c) / (2.0 * k)).clamp(-0.5, 0.5) } else { 0.0 }
        };
        let fx = x as f32 + sub(q(-1, 0), q(0, 0), q(1, 0));
        let fy = y as f32 + sub(q(0, -1), q(0, 0), q(0, 1));
        // 缩小层的像素中心换回原层
        let o = (sc as f32 - 1.0) * 0.5;
        out.push(Feat { x: fx * sc as f32 + o, y: fy * sc as f32 + o, d });
    }
}

#[inline]
fn ham(a: &[u64; 4], b: &[u64; 4]) -> u32 {
    (a[0] ^ b[0]).count_ones() + (a[1] ^ b[1]).count_ones() + (a[2] ^ b[2]).count_ones() + (a[3] ^ b[3]).count_ones()
}

/// 蓝图所在的屏幕范围：这里面的点更重要（别的高度的地面会往别处动）
#[derive(Clone, Copy)]
pub struct Focus {
    /// 关键画面里：屏幕像素 -> 格子
    pub inv: H3,
    pub x0: f64,
    pub y0: f64,
    pub x1: f64,
    pub y1: f64,
}

impl Focus {
    fn weight(&self, x: f64, y: f64) -> f64 {
        let p = self.inv.at(x, y);
        let dx = (self.x0 - p.0).max(p.0 - self.x1).max(0.0);
        let dy = (self.y0 - p.1).max(p.1 - self.y1).max(0.0);
        let d = dx.max(dy);
        if d <= 1.5 { 1.0 } else { (1.0 - (d - 1.5) / 10.0).max(0.15) }
    }
}

/// a 画面 -> b 画面 的地面单应矩阵。guess 是预计的运动。返回 (矩阵, 吻合点数, 吻合比例)
pub fn match_frames(a: &Frame, b: &Frame, guess: Option<&H3>, focus: Option<&Focus>) -> Option<(H3, usize, f64)> {
    let mut best_b: Vec<(u32, usize)> = vec![(999, 0); b.feats.len()];
    let mut m: Vec<(usize, usize, u32)> = Vec::new();
    for (i, f) in a.feats.iter().enumerate() {
        let pred = guess.map(|g| g.at(f.x as f64, f.y as f64));
        let (mut d1, mut d2, mut j1) = (999u32, 999u32, 0usize);
        for (j, q) in b.feats.iter().enumerate() {
            if let Some(p) = pred {
                // 单次大跳不超过画面的一部分
                if (q.x as f64 - p.0).abs() > 330.0 || (q.y as f64 - p.1).abs() > 260.0 {
                    continue;
                }
            }
            let d = ham(&f.d, &q.d);
            if d < d1 {
                // 同一个角点在两层里都会出现，挨得很近的不算「第二像」
                if j1 < b.feats.len() && ((b.feats[j1].x - q.x).abs() > 4.0 || (b.feats[j1].y - q.y).abs() > 4.0) {
                    d2 = d1;
                }
                d1 = d;
                j1 = j;
            } else if d < d2 && ((b.feats[j1].x - q.x).abs() > 4.0 || (b.feats[j1].y - q.y).abs() > 4.0) {
                d2 = d;
            }
        }
        if d1 <= 62 && (d1 as f32) < 0.86 * d2 as f32 {
            if d1 < best_b[j1].0 {
                best_b[j1] = (d1, i);
            }
            m.push((i, j1, d1));
        }
    }
    m.retain(|(i, j, d)| best_b[*j] == (*d, *i));
    if m.len() < 10 {
        return None;
    }
    let pts: Vec<((f64, f64), (f64, f64), f64)> = m
        .iter()
        .map(|(i, j, _)| {
            let (f, q) = (&a.feats[*i], &b.feats[*j]);
            let p = (f.x as f64, f.y as f64);
            (p, (q.x as f64, q.y as f64), focus.map_or(1.0, |z| z.weight(p.0, p.1)))
        })
        .collect();
    let n = pts.len();
    let mut s: u64 = 0x1234_5678_9ABC_DEF1;
    let mut rnd = || {
        s ^= s << 13;
        s ^= s >> 7;
        s ^= s << 17;
        (s >> 11) as usize
    };
    const TH: f64 = 2.6;
    let eval = |h: &H3, th: f64| -> (f64, usize) {
        let (mut sc, mut k) = (0.0, 0);
        for (p, q, w) in &pts {
            if h.w(p.0, p.1) <= 0.05 {
                continue;
            }
            let r = h.at(p.0, p.1);
            let e2 = ((r.0 - q.0).powi(2) + (r.1 - q.1).powi(2)) / (th * th);
            if e2 < 1.0 {
                sc += w * (1.0 - e2);
                k += 1;
            }
        }
        (sc, k)
    };
    let mut best: Option<(f64, H3)> = None;
    let mut iters = 500;
    let mut it = 0;
    while it < iters {
        it += 1;
        let mut ix = [0usize; 4];
        for k in 0..4 {
            ix[k] = rnd() % n;
        }
        if (0..4).any(|i| (0..i).any(|j| ix[i] == ix[j])) {
            continue;
        }
        let a4: Vec<_> = ix.iter().map(|i| pts[*i].0).collect();
        let b4: Vec<_> = ix.iter().map(|i| pts[*i].1).collect();
        let Some(h) = H3::fit(&a4, &b4) else { continue };
        if !sane(&h) {
            continue;
        }
        let (sc, k) = eval(&h, TH);
        if best.as_ref().map_or(true, |b| sc > b.0) {
            best = Some((sc, h));
            let r = (k as f64 / n as f64).max(0.05);
            let need = (0.005f64.ln() / (1.0 - r.powi(4)).max(1e-9).ln()).ceil() as usize;
            iters = need.clamp(60, 900).max(it);
        }
    }
    let (_, mut h) = best?;
    for th in [3.0, 2.2, 1.8, 1.6] {
        let (mut p, mut q) = (Vec::new(), Vec::new());
        for (a, b, w) in &pts {
            let r = h.at(a.0, a.1);
            if (r.0 - b.0).hypot(r.1 - b.1) < th {
                // 蓝图附近的点重复计入，相当于加权
                for _ in 0..if *w > 0.9 { 3 } else { 1 } {
                    p.push(*a);
                    q.push(*b);
                }
            }
        }
        match H3::fit(&p, &q) {
            Some(x) if sane(&x) => h = x,
            _ => break,
        }
    }
    let (_, k) = eval(&h, 2.2);
    (k >= 10).then_some((h, k, k as f64 / n as f64))
}

/// 镜头不可能一下把画面翻面或缩放好几倍
fn sane(h: &H3) -> bool {
    let c = [(400.0, 200.0), (900.0, 200.0), (900.0, 500.0), (400.0, 500.0)];
    if c.iter().any(|p| h.w(p.0, p.1) <= 0.2) {
        return false;
    }
    let q: Vec<_> = c.iter().map(|p| h.at(p.0, p.1)).collect();
    let mut area = 0.0;
    for i in 0..4 {
        let (a, b, d) = (q[i], q[(i + 1) % 4], q[(i + 2) % 4]);
        if (b.0 - a.0) * (d.1 - b.1) - (b.1 - a.1) * (d.0 - b.0) <= 0.0 {
            return false;
        }
        area += a.0 * b.1 - b.0 * a.1;
    }
    let r = area * 0.5 / 150_000.0;
    (0.12..8.0).contains(&r)
}

struct Key {
    f: Frame,
    /// 格子 -> 该画面像素
    h: H3,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Follow {
    /// 画面没动
    Still,
    Moved,
    Lost,
}

/// 记住若干关键画面的跟随器。所有坐标都在识别用的缩小画面里。
#[derive(Default)]
pub struct Tracker {
    keys: Vec<Key>,
    cur: usize,
    last: Option<(Frame, H3)>,
    pub lost_frames: u32,
}

impl Tracker {
    /// 以当前画面和已对好的位置重新开始
    pub fn anchor(&mut self, f: Frame, h: H3) {
        self.keys.clear();
        self.cur = 0;
        self.lost_frames = 0;
        self.keys.push(Key { f: f.clone(), h });
        self.last = Some((f, h));
    }
    pub fn clear(&mut self) {
        *self = Tracker::default();
    }
    pub fn active(&self) -> bool {
        !self.keys.is_empty()
    }
    pub fn pose(&self) -> Option<H3> {
        self.last.as_ref().map(|l| l.1).or_else(|| self.keys.get(self.cur).map(|k| k.h))
    }
    /// 蓝图在格子里挪动、旋转或微调：所有记住的画面一起改（c 右乘）
    pub fn shift(&mut self, c: &H3) {
        for k in self.keys.iter_mut() {
            k.h = k.h.mul(c);
        }
        if let Some(l) = self.last.as_mut() {
            l.1 = l.1.mul(c);
        }
    }
    /// 不提取特征点，先快速看画面动没动；没动就省下大部分计算
    pub fn still(&self, g: &Gray) -> bool {
        self.lost_frames == 0 && self.last.as_ref().is_some_and(|l| changed(&l.0.thumb, &thumb(g)) < 0.004)
    }

    /// 喂一帧，返回格子 -> 画面的新位置。`area` 是蓝图占的格子范围 (x0,y0,x1,y1)。
    pub fn step(&mut self, f: Frame, area: (f64, f64, f64, f64)) -> (Follow, Option<H3>) {
        if self.keys.is_empty() {
            return (Follow::Lost, None);
        }
        if self.lost_frames == 0 {
            if let Some((lf, h)) = &self.last {
                if moved(lf, &f) < 0.004 {
                    return (Follow::Still, Some(*h));
                }
            }
        }
        let prev = self.pose();
        let nk = self.keys.len();
        // 先比当前关键画面，再比上一帧，最后把记住的都翻一遍
        let mut res: Option<(H3, usize, f64, bool)> = None;
        let try_key = |k: &Key, guess: bool| -> Option<(H3, usize, f64)> {
            let g = if guess { prev.and_then(|p| k.h.inv().map(|i| p.mul(&i))) } else { None };
            let fo = Focus { inv: k.h.inv()?, x0: area.0, y0: area.1, x1: area.2, y1: area.3 };
            let (m, n, r) = match_frames(&k.f, &f, g.as_ref(), Some(&fo))?;
            Some((m.mul(&k.h), n, r))
        };
        let good = |n: usize, r: f64| n >= 22 && r >= 0.22;
        if let Some((h, n, r)) = try_key(&self.keys[self.cur], self.lost_frames == 0) {
            if good(n, r) {
                res = Some((h, n, r, false));
            }
        }
        if res.is_none() && self.lost_frames == 0 {
            if let Some((lf, lh)) = &self.last {
                if let Some(li) = lh.inv() {
                    let fo = Focus { inv: li, x0: area.0, y0: area.1, x1: area.2, y1: area.3 };
                    if let Some((m, n, r)) = match_frames(lf, &f, Some(&H3::IDENTITY), Some(&fo)) {
                        if good(n, r) {
                            res = Some((m.mul(lh), n, r, true));
                        }
                    }
                }
            }
        }
        if res.is_none() {
            let mut best: Option<(H3, usize, f64, usize)> = None;
            for i in (0..nk).filter(|i| *i != self.cur || self.lost_frames == 0) {
                if let Some((h, n, r)) = try_key(&self.keys[i], false) {
                    if good(n, r) && best.as_ref().map_or(true, |b| n > b.1) {
                        best = Some((h, n, r, i));
                    }
                }
            }
            if let Some((h, n, r, i)) = best {
                self.cur = i;
                res = Some((h, n, r, false));
            }
        }
        let Some((h, n, r, via_last)) = res else {
            self.lost_frames += 1;
            return (Follow::Lost, None);
        };
        self.lost_frames = 0;
        // 和关键画面重合变少时，记一张新的（只在证据足时记，免得记错）
        if via_last || n < 90 {
            if n >= 45 && r >= 0.4 {
                if self.keys.len() >= MAX_KEYS {
                    // 第一张是对齐时的，永远留着
                    self.keys.remove(1);
                }
                self.keys.push(Key { f: Frame { feats: f.feats.clone(), thumb: Vec::new() }, h });
                self.cur = self.keys.len() - 1;
            }
        }
        self.last = Some((f, h));
        (Follow::Moved, Some(h))
    }
}
