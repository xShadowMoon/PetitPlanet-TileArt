//! 跨格的花纹。
//!
//! 拼花、碎石、红砖这类路面，花纹是连成一片铺过去的，2.43 格才重复一次：一格里往往只露出花的一个角，
//! 或者只有底色。拿「一朵花正好在格子中间」去比就会漏认。这里先弄清花纹是从哪里排起的，
//! 算出每一格该露出哪一块，再和画面比。
//!
//! - 有实拍的砖（`IDS`）直接用拍到的花纹对位置，铺下两三格就能认；
//! - 其他的砖从已经认准的格子里自己拼出花纹，越铺越准。

use crate::verify::to_lin;

/// 花纹多少格重复一次。四种砖、一百多张实拍画面量出来都在 2.41 到 2.44 之间
const PERIOD: f64 = 2.43;
/// 实拍花纹的大小：N * N 个颜色铺满一个周期
const N: usize = 32;
/// 每格取 S * S 个点
pub(crate) const S: usize = 10;
/// 找位置时先用 C * C 的粗点
const C: usize = S / 2;
type Small = [f32; C * C * 3];

/// 实拍的花纹，每种 N * N * 3 字节，顺序见 `IDS`，光线和 `real.rs` 同一套
static SHOTS: &[u8; IDS.len() * N * N * 3] = include_bytes!("motif.bin");
const IDS: [&str; 4] = ["path-diamond-mosaic-brick", "path-garden-stone", "path-wavy-terracotta", "path-floral-brick"];
/// 成片铺的时候，只有最外圈才有边框的路面
const RIMMED: [&str; 5] = ["path-floral-brick", "path-retro-block", "path-simple-flowerbed", "path-urban-asphalt", "path-wavy-terracotta"];
/// 从格子边上算起，边框占到多深（边框离格子边还有一点缝）
const RIM: f64 = 0.42;

/// 第 i 个取样点在格子里的位置
pub(crate) fn spot(i: usize) -> f64 {
    0.11 + 0.78 * (i as f64 + 0.5) / S as f64
}

/// 一个点：Lab 和线性颜色
pub(crate) type Dot = [f32; 6];

pub(crate) fn dot(c: [f32; 3]) -> Dot {
    let l = crate::img::lin_to_lab(c);
    [l[0], l[1], l[2], c[0], c[1], c[2]]
}

/// 一格看上去的样子。被界面挡住的点权重为 0
pub(crate) struct Look {
    pub v: Vec<Dot>,
    pub w: Vec<f32>,
}

/// 去掉整格的平均色和明暗倾斜（远近、影子），剩下的才是花纹
fn level(v: &mut [[f32; 3]], w: &[f32], n: usize) {
    let at = |i: usize| ((i % n) as f32 + 0.5 - n as f32 / 2.0, (i / n) as f32 + 0.5 - n as f32 / 2.0);
    let (mut a, mut b, mut c, mut d, mut e, mut f) = (1e-3f32, 0.0, 0.0, 1e-2f32, 0.0, 1e-2f32);
    for (i, w) in w.iter().enumerate() {
        let (x, y) = at(i);
        a += w;
        b += w * x;
        c += w * y;
        d += w * x * x;
        e += w * x * y;
        f += w * y * y;
    }
    // 三元一次方程组，直接解
    let (m0, m1, m2) = (d * f - e * e, c * e - b * f, b * e - c * d);
    let det = a * m0 + b * m1 + c * m2;
    let inv = [[m0, m1, m2], [m1, a * f - c * c, b * c - a * e], [m2, b * c - a * e, a * d - b * b]];
    for k in 0..3 {
        let mut t = [0.0f32; 3];
        for (i, w) in w.iter().enumerate() {
            let (x, y) = at(i);
            let s = w * v[i][k];
            t[0] += s;
            t[1] += s * x;
            t[2] += s * y;
        }
        let q = inv.map(|r| (r[0] * t[0] + r[1] * t[1] + r[2] * t[2]) / det);
        for (i, p) in v.iter_mut().enumerate() {
            let (x, y) = at(i);
            p[k] -= q[0] + q[1] * x + q[2] * y;
        }
    }
}

/// 去掉平均色和倾斜以后，格子里还剩多少起伏（Lab 单位）。空地多半在 2 以下，拼花、碎石都在 4 以上
pub(crate) fn rough(l: &Look) -> f32 {
    let mut v: Vec<[f32; 3]> = l.v.iter().map(|v| [v[0], v[1], v[2]]).collect();
    level(&mut v, &l.w, S);
    let n: f32 = l.w.iter().sum();
    (v.iter().zip(&l.w).map(|(v, w)| w * v.iter().map(|c| c * c).sum::<f32>()).sum::<f32>() / n.max(1.0)).sqrt()
}

/// 粗点：2 * 2 平均，去平均和倾斜，长度归一。看不全的格子不要
fn coarse(v: &[Dot], w: &[f32]) -> Option<Small> {
    if w.iter().any(|w| *w < 0.5) {
        return None;
    }
    let mut m = [[0.0f32; 3]; C * C];
    for (i, p) in v.iter().enumerate() {
        for k in 0..3 {
            m[i / S / 2 * C + i % S / 2][k] += p[k] / 4.0;
        }
    }
    level(&mut m, &[1.0; C * C], C);
    // 太平的格子（空地、水泥地）放大以后全是噪点，不放大
    let l = m.iter().flatten().map(|v| v * v).sum::<f32>().sqrt().max(1.2 * C as f32);
    Some(std::array::from_fn(|i| m[i / 3][i % 3] / l))
}

fn times(a: &Small, b: &Small) -> f32 {
    a.iter().zip(b).map(|(a, b)| a * b).sum()
}

/// 花纹对一格的说法
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Hint {
    /// 和该露出的那一块有多像。实拍里铺了的格子几乎都在 0.45 以上，空地 95% 在 0.25 以下
    pub like: f32,
    /// 花纹起伏够不够大、看到的够不够多。0 表示没法说
    pub sure: f32,
    /// 平均颜色合不合，影子里变暗变蓝也算合。0 最合，越负越不合
    pub tone: f32,
    /// 换成加减分
    pub score: f32,
    /// 看到了整格花纹的多少
    seen: f32,
}

impl Hint {
    /// mid：多像才算像；down：不像的时候最多扣多少
    fn judge(mut self, mid: f32, down: f32) -> Hint {
        // 只露出一小条（带边框的窄路、被界面挡住一半）时，不像也说明不了什么
        let down = down * ((self.seen - 0.4) / 0.5).clamp(0.0, 1.0);
        self.score = self.sure * (24.0 * (self.like - mid)).clamp(-down, 9.0);
        self
    }
    pub fn yes(&self) -> bool {
        self.like > 0.45 && self.sure > 0.5 && self.score > 0.0
    }
}

/// 影子里越暗越偏蓝：绿、蓝通道暗得少一些（六处实拍量出来的）
const SHADE: [f32; 3] = [1.0, 0.9, 0.65];

/// 暗到 d 倍的影子，三个通道各剩多少
pub(crate) fn shade(d: f32) -> [f32; 3] {
    SHADE.map(|k| d.powf(k))
}

/// 该有的样子和看到的样子比。ok：花纹的这个点有没有见过；inner：不算边框的点
fn compare(want: &[Dot], ok: &[f32], see: &Look, inner: &[f32]) -> Hint {
    let w: Vec<f32> = (0..S * S).map(|i| ok[i] * see.w[i] * inner[i]).collect();
    let n: f32 = w.iter().sum();
    if n < 14.0 || n < 0.55 * inner.iter().sum::<f32>() {
        return Hint::default();
    }
    let lab = |v: &[Dot]| {
        let mut q: Vec<[f32; 3]> = v.iter().map(|v| [v[0], v[1], v[2]]).collect();
        level(&mut q, &w, S);
        q
    };
    let (q, x) = (lab(want), lab(&see.v));
    let (mut qq, mut xx, mut qx) = (0.0f32, 0.0f32, 0.0f32);
    let (mut a, mut b) = ([0.0f32; 3], [0.0f32; 3]);
    for i in 0..S * S {
        for k in 0..3 {
            qq += w[i] * q[i][k] * q[i][k];
            xx += w[i] * x[i][k] * x[i][k];
            qx += w[i] * q[i][k] * x[i][k];
            a[k] += w[i] * want[i][k + 3];
            b[k] += w[i] * see.v[i][k + 3];
        }
    }
    let r: [f32; 3] = std::array::from_fn(|k| (b[k].max(1e-4) / a[k].max(1e-4)).ln());
    let s = (0..3).map(|k| r[k] * SHADE[k]).sum::<f32>() / SHADE.iter().map(|v| v * v).sum::<f32>();
    let off = (0..3).map(|k| (r[k] - s * SHADE[k]).powi(2)).sum::<f32>().sqrt() / 0.26;
    let dim = (-s - 1.1).max(0.0) / 0.2 + (s - 0.2).max(0.0) / 0.15;
    Hint {
        like: qx / (qq * xx).sqrt().max(1e-3),
        sure: (((qq / n).sqrt() - 0.9) / 1.1).clamp(0.0, 1.0) * (n / 40.0).sqrt().min(1.0),
        tone: -0.5 * (off * off + dim * dim),
        score: 0.0,
        seen: n / (S * S) as f32,
    }
}

/// 花纹在蓝图上怎么排：从哪一点排起，多少格重复一次，转了几个 90 度
#[derive(Debug, Clone, Copy)]
struct Seat {
    x: f64,
    y: f64,
    p: f64,
    turn: usize,
}

/// 铺满一个周期的花纹：k * k 个点
struct Tile {
    k: usize,
    v: Vec<Dot>,
    n: Vec<f32>,
}

/// 一格的取样点在一个方向上落在花纹的哪两个点之间、各占多少
fn axis(c: f64, from: f64, p: f64, k: usize) -> [(usize, usize, f32); S] {
    std::array::from_fn(|i| {
        let u = ((c + spot(i) - from) / p).rem_euclid(1.0) * k as f64 - 0.5;
        let i0 = if u < 0.0 { k - 1 } else { u as usize % k };
        (i0, (i0 + 1) % k, (u - u.floor()) as f32)
    })
}

impl Tile {
    fn spots(&self, seat: &Seat, c: (f64, f64)) -> [[(usize, f32); 4]; S * S] {
        let k = self.k;
        let (ax, ay) = (axis(c.0, seat.x, seat.p, k), axis(c.1, seat.y, seat.p, k));
        std::array::from_fn(|i| {
            let ((x0, x1, a), (y0, y1, b)) = (ax[i % S], ay[i / S]);
            [(y0 * k + x0, (1.0 - a) * (1.0 - b)), (y0 * k + x1, a * (1.0 - b)), (y1 * k + x0, (1.0 - a) * b), (y1 * k + x1, a * b)]
        })
    }
    /// 一格该露出的那一块，和每个点有没有见过
    fn patch(&self, seat: &Seat, c: (f64, f64)) -> (Vec<Dot>, Vec<f32>) {
        self.spots(seat, c)
            .iter()
            .map(|s| {
                let (mut v, mut n) = ([0.0f32; 6], 0.0f32);
                for (i, w) in s {
                    n += w * self.n[*i];
                    for k in 0..6 {
                        v[k] += w * self.v[*i][k];
                    }
                }
                let d = n.max(1e-3);
                (v.map(|c| c / d), (n > 0.35) as i32 as f32)
            })
            .unzip()
    }
    /// 把一格叠进来（times 为 -1 就是拿出去）。off：这一格自己的光线偏差
    fn put(&mut self, seat: &Seat, c: (f64, f64), l: &Look, inner: &[f32], off: &Dot, times: f32) {
        for (i, s) in self.spots(seat, c).iter().enumerate() {
            let w = l.w[i] * inner[i] * times;
            if w != 0.0 {
                for (j, a) in s {
                    self.n[*j] += a * w;
                    for k in 0..6 {
                        self.v[*j][k] += a * w * (l.v[i][k] - off[k]);
                    }
                }
            }
        }
    }
}

fn picture(at: usize) -> Vec<[f32; 3]> {
    SHOTS[at * N * N * 3..(at + 1) * N * N * 3].chunks_exact(3).map(|c| [to_lin(c[0]), to_lin(c[1]), to_lin(c[2])]).collect()
}

/// 实拍过的砖有代表性的一批颜色（线性）
pub(crate) fn colors(id: &str) -> Option<Vec<[f32; 3]>> {
    let p = picture(IDS.iter().position(|i| *i == id)?);
    Some((0..N * N / 4).map(|i| p[i / (N / 2) * 2 * N + i % (N / 2) * 2]).collect())
}

/// 一种实拍过的花纹
pub(crate) struct Shot {
    /// 四个朝向的花纹（线性颜色）
    tex: [Vec<[f32; 3]>; 4],
    /// 四个朝向、每个起点露出的那一块（粗点）
    bank: Vec<Small>,
}

impl Shot {
    pub fn of(id: &str) -> Option<Shot> {
        let at = IDS.iter().position(|i| *i == id)?;
        let base = picture(at);
        let spin = |t: &[[f32; 3]]| (0..N * N).map(|i| t[(i % N) * N + N - 1 - i / N]).collect::<Vec<_>>();
        let a = spin(&base);
        let b = spin(&a);
        let c = spin(&b);
        let tex = [base, a, b, c];
        let step = PERIOD / N as f64;
        let mut bank = Vec::with_capacity(4 * N * N);
        for (turn, t) in tex.iter().enumerate() {
            let tile = Self::tile(t, [1.0; 3]);
            for i in 0..N * N {
                let (v, w) = tile.patch(&Seat { x: 0.0, y: 0.0, p: PERIOD, turn }, ((i % N) as f64 * step, (i / N) as f64 * step));
                bank.push(coarse(&v, &w).unwrap_or([0.0; C * C * 3]));
            }
        }
        Some(Shot { tex, bank })
    }

    fn tile(t: &[[f32; 3]], g: [f32; 3]) -> Tile {
        Tile { k: N, v: t.iter().map(|c| dot([c[0] * g[0], c[1] * g[1], c[2] * g[2]])).collect(), n: vec![1.0; N * N] }
    }

    /// 按这个排法，格子 c 和 v 有多像（粗点，在相邻的起点之间插值）
    fn near(&self, t: &Seat, c: (f64, f64), v: &Small) -> f32 {
        let g = |c: f64, from: f64| {
            let u = ((c - from) / t.p).rem_euclid(1.0) * N as f64;
            (u as usize % N, (u as usize + 1) % N, u.fract() as f32)
        };
        let ((x0, x1, a), (y0, y1, b)) = (g(c.0, t.x), g(c.1, t.y));
        let at = |x: usize, y: usize| times(v, &self.bank[(t.turn * N + y) * N + x]);
        (at(x0, y0) * (1.0 - a) + at(x1, y0) * a) * (1.0 - b) + (at(x0, y1) * (1.0 - a) + at(x1, y1) * a) * b
    }

    /// 花纹从哪里排起：每个朝向、每个起点都试一遍，挑最多格子对得上的。
    /// 还返回它比第二名高多少倍：没铺这种砖的时候，370 次里没有一次能「两格以上很像、又比第二名高一半」
    fn find(&self, cells: &[Clue]) -> Option<(Seat, f32)> {
        let grid = |v: f64| (v / PERIOD * N as f64).round().rem_euclid(N as f64) as usize % N;
        let mut all = Vec::with_capacity(4 * N * N);
        for turn in 0..4 {
            let bank = &self.bank[turn * N * N..(turn + 1) * N * N];
            let mut sum = vec![0.0f32; N * N];
            for c in cells {
                let (cx, cy) = (grid(c.at.0), grid(c.at.1));
                for (i, b) in bank.iter().enumerate() {
                    let d = times(&c.v, b);
                    if d > 0.35 {
                        // 这一块在花纹里的位置减去格子的位置，就是整片花纹的偏移
                        sum[(i / N + N - cy) % N * N + (i % N + N - cx) % N] += (d - 0.35) * c.w;
                    }
                }
            }
            // 和相邻的起点合起来看，免得正好落在两档之间
            for i in 0..N * N {
                let (x, y) = (i % N, i / N);
                all.push(sum[i] + 0.5 * (sum[y * N + (x + 1) % N] + sum[y * N + (x + N - 1) % N] + sum[(y + 1) % N * N + x] + sum[(y + N - 1) % N * N + x]));
            }
        }
        let max = |all: &[f32]| (0..all.len()).max_by(|a, b| all[*a].total_cmp(&all[*b])).unwrap_or(0);
        let top = max(&all);
        let s = all[top];
        if s < 0.5 {
            return None;
        }
        let part = |o: usize, c: &Clue| &self.bank[o / (N * N) * N * N + (o / N % N + grid(c.at.1)) % N * N + (o % N + grid(c.at.0)) % N];
        let hit: Vec<&Clue> = cells.iter().filter(|c| times(&c.v, part(top, c)) > 0.35).collect();
        // 有没有别的排法差不多也说得通。菱形拼花转 90 度几乎一样，露出来的样子相同就不算别的
        for _ in 0..40 {
            let o = max(&all);
            let same = hit.iter().map(|c| times(part(o, c), part(top, c))).sum::<f32>() / hit.len().max(1) as f32;
            if same < 0.5 || all[o] <= 0.0 {
                let at = |i: usize| -((i % N) as f64) * PERIOD / N as f64;
                return Some((Seat { x: at(top), y: at(top / N), p: PERIOD, turn: top / (N * N) }, s / all[o].max(0.01)));
            }
            for (dx, dy) in (0..9).map(|i| (i % 3 + N - 1, i / 3 + N - 1)) {
                all[o / (N * N) * N * N + (o / N % N + dy) % N * N + (o % N + dx) % N] = 0.0;
            }
        }
        None
    }

    /// 在附近微调，让铺了的格子最对得上
    fn polish(&self, cells: &[Clue], mut t: Seat, steps: &[f64]) -> Seat {
        let sum = |t: &Seat| cells.iter().map(|c| (self.near(t, c.at, &c.v) - 0.3).max(0.0) * c.w).sum::<f32>();
        let mut b = sum(&t);
        for r in steps {
            for _ in 0..4 {
                let from = t;
                for (dx, dy, dp) in [(1.0, 0.0, 0.0), (-1.0, 0.0, 0.0), (0.0, 1.0, 0.0), (0.0, -1.0, 0.0), (0.0, 0.0, 0.1), (0.0, 0.0, -0.1)] {
                    let n = Seat { x: from.x + dx * r, y: from.y + dy * r, p: (from.p * (1.0 + dp * r)).clamp(PERIOD * 0.985, PERIOD * 1.015), turn: from.turn };
                    let v = sum(&n);
                    if v > b {
                        (b, t) = (v, n);
                    }
                }
                if (t.x, t.y, t.p) == (from.x, from.y, from.p) {
                    break;
                }
            }
        }
        t
    }
}

/// 拿来对位置的一格
struct Clue {
    at: (f64, f64),
    v: Small,
    /// 有没有花纹（空地、水泥地是平的）
    busy: bool,
    /// 看着像铺了的算 1，只是蓝图说该铺的算一半
    w: f32,
}

/// 一种砖记住的排法，换一帧画面还能接着用
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Memo {
    seat: Option<Seat>,
    /// 没找到位置时，画面没变化就歇几次再找（全找一遍要好几毫秒）；那时候有几格带花纹、几格看着铺了
    rest: usize,
    news: (usize, usize),
    /// 自己拼花纹时用的周期
    p: Option<f64>,
    /// 试别的周期试到第几个、那时候认准了几格
    step: usize,
    tried: usize,
}

/// 查一种砖时要用到的画面
pub(crate) struct Scene<'a> {
    pub id: &'a str,
    pub looks: &'a [Look],
    pub at: &'a [(f64, f64)],
    /// 蓝图上该铺它的
    pub want: Vec<bool>,
    /// 现在看着像已经铺了它的
    pub laid: Vec<bool>,
    /// 蓝图上该空着的（多半真的空着）
    pub free: &'a [bool],
    /// 左右上下挨着的是不是也铺了它
    pub joined: Vec<[bool; 4]>,
    pub gain: [f32; 3],
}

impl Scene<'_> {
    /// 哪些点算数：带边框的路面，露出边框的那几排不算
    fn inner(&self, i: usize) -> Vec<f32> {
        let rim = RIMMED.contains(&self.id);
        let j = self.joined[i];
        (0..S * S)
            .map(|i| {
                let (x, y) = (spot(i % S), spot(i / S));
                let edge = !j[0] && x < RIM || !j[1] && x > 1.0 - RIM || !j[2] && y < RIM || !j[3] && y > 1.0 - RIM;
                !(rim && edge) as i32 as f32
            })
            .collect()
    }
    fn read(&self, tile: &Tile, seat: &Seat, i: usize) -> Hint {
        let (v, ok) = tile.patch(seat, self.at[i]);
        compare(&v, &ok, &self.looks[i], &self.inner(i))
    }
}

/// 用实拍的花纹看每一格。None 表示还没弄清花纹从哪里排起
pub(crate) fn by_shot(shot: &Shot, s: &Scene, memo: &mut Memo) -> Option<Vec<Hint>> {
    let rim = RIMMED.contains(&s.id);
    let mut clues: Vec<Clue> = (0..s.looks.len())
        .filter(|i| (s.laid[*i] || s.want[*i]) && (!rim || s.joined[*i].iter().all(|j| *j)))
        .filter_map(|i| coarse(&s.looks[i].v, &s.looks[i].w).map(|v| Clue { at: s.at[i], v, busy: times(&v, &v) > 0.4, w: if s.laid[i] { 1.0 } else { 0.5 } }))
        .collect();
    clues.sort_by(|a, b| b.w.total_cmp(&a.w));
    clues.truncate(70);
    let mid = |f: fn(&Clue) -> f64| clues.iter().map(f).sum::<f64>() / clues.len().max(1) as f64;
    let mid = (mid(|c| c.at.0), mid(|c| c.at.1));
    // 起点挪到这片格子中间，微调周期时才不会甩得太远
    let center = |mut t: Seat| {
        t.x += ((mid.0 - t.x) / t.p).round() * t.p;
        t.y += ((mid.1 - t.y) / t.p).round() * t.p;
        t
    };
    // 很像的有几格；看着铺了的格子里，对得上的够不够多
    let strong = |t: &Seat| clues.iter().filter(|c| shot.near(t, c.at, &c.v) > 0.55).count();
    let agree = |t: &Seat| {
        let laid: Vec<bool> = clues.iter().filter(|c| c.w == 1.0).map(|c| shot.near(t, c.at, &c.v) > 0.45).collect();
        laid.iter().filter(|v| **v).count() * 5 >= laid.len() * 2
    };
    let mut seat = memo.seat.map(|t| shot.polish(&clues, center(t), &[0.04, 0.02, 0.01])).filter(|t| strong(t) >= 2 && agree(t));
    if seat.is_none() {
        let busy = clues.iter().filter(|c| c.busy).count();
        let news = (busy, clues.iter().filter(|c| c.w == 1.0).count());
        if busy < 2 || memo.rest > 0 && news == memo.news {
            memo.rest = memo.rest.saturating_sub(1);
        } else {
            seat = shot
                .find(&clues)
                .filter(|f| f.1 > 1.5)
                .map(|f| (shot.polish(&clues, center(f.0), &[0.05, 0.025, 0.012]), f.1))
                .filter(|(t, clear)| strong(t) >= if *clear > 1.8 { 2 } else { 3 })
                .map(|f| f.0);
            (memo.rest, memo.news) = (4, news);
        }
    }
    let sound = seat.is_some();
    // 这块地方暂时没有能作证的格子：上次的排法先留着，但只用来加分
    memo.seat = seat.or(memo.seat.filter(agree));
    let seat = memo.seat?;
    let tile = Shot::tile(&shot.tex[seat.turn], s.gain);
    Some((0..s.looks.len()).map(|i| s.read(&tile, &seat, i).judge(0.38, if sound { 5.0 } else { 0.0 })).collect())
}

/// 自己拼花纹至少要这么多格认准的
const FEW: usize = 5;
/// 叠得够齐才算有跨格的花纹
const NEAT: f32 = 0.35;

/// 从已经认准的格子里拼出花纹，再看每一格。拼不出（没有跨格的花纹，或者格子太少）返回 None
pub(crate) fn by_self(s: &Scene, memo: &mut Memo) -> Option<Vec<Hint>> {
    let mut known: Vec<usize> = (0..s.looks.len()).filter(|i| s.laid[*i]).collect();
    if known.len() < FEW {
        return None;
    }
    // 蓝图说该铺它的更可信
    known.sort_by_key(|i| !s.want[*i]);
    known.truncate(90);
    let inner: Vec<Vec<f32>> = known.iter().map(|i| s.inner(*i)).collect();
    let start = memo.p.unwrap_or(PERIOD);
    let mut best = weave(s, &known, &inner, start);
    // 镜头稍微没对准时，格子会显得大一点或小一点
    for d in [0.992, 1.008] {
        let t = weave(s, &known, &inner, start * d);
        if t.neat > best.neat + 0.01 {
            best = t;
        }
    }
    if best.neat < NEAT && known.len() >= 12 {
        // 不是 2.43 格一次：从 1.9 到 5 格挨个试，每次检查只试几个；试完一轮，等认准的格子多出一半再来
        const ALL: usize = 120;
        if memo.step >= ALL && known.len() * 2 > memo.tried * 3 || memo.step == 0 {
            (memo.step, memo.tried) = (0, known.len());
        }
        for _ in 0..10.min(ALL.saturating_sub(memo.step)) {
            let t = weave(s, &known, &inner, 1.9 * 1.008f64.powi(memo.step as i32));
            memo.step += 1;
            if t.neat > best.neat + 0.02 {
                best = t;
            }
        }
    }
    if best.neat < NEAT {
        return None;
    }
    let mut out: Vec<Hint> = (0..s.looks.len()).map(|i| s.read(&best.tile, &best.seat, i)).collect();
    // 该空着的地方也到处是这种花纹：拼出来的是地面，不是砖
    let free: Vec<&Hint> = out.iter().zip(s.free).filter(|(h, f)| **f && h.sure > 0.5).map(|v| v.0).collect();
    if free.len() >= 6 && free.iter().filter(|h| h.like > 0.45).count() * 3 > free.len() {
        return None;
    }
    memo.p = Some(best.seat.p);
    // 拼得越齐，说话越算数
    let down = 5.0 * ((best.neat - NEAT) / 0.2).clamp(0.2, 1.0);
    for (k, i) in known.iter().enumerate() {
        out[*i] = best.alone[k];
    }
    Some(out.into_iter().map(|h| h.judge(best.low.clamp(0.2, 0.38), down)).collect())
}

struct Weave {
    tile: Tile,
    seat: Seat,
    /// 认准的那些格子，各自只和别的格子拼出来的花纹比
    alone: Vec<Hint>,
    /// 叠得有多齐：拿掉自己以后还像不像，取中位；low 是最不像的那一成
    neat: f32,
    low: f32,
}

/// 按周期 p 把认准的格子叠到一起
fn weave(s: &Scene, known: &[usize], inner: &[Vec<f32>], p: f64) -> Weave {
    let seat = Seat { x: 0.0, y: 0.0, p, turn: 0 };
    let k = (p / 0.15).round() as usize;
    let empty = || Tile { k, v: vec![[0.0; 6]; k * k], n: vec![0.0; k * k] };
    let mut off = vec![[0.0f32; 6]; known.len()];
    let mut tile = empty();
    let lay = |t: &mut Tile, n: usize, off: &[Dot], times: f32| t.put(&seat, s.at[known[n]], &s.looks[known[n]], &inner[n], &off[n], times);
    // 每格的光线不太一样：先叠一遍，减掉各自的偏差再叠
    (0..known.len()).for_each(|n| lay(&mut tile, n, &off, 1.0));
    for n in 0..known.len() {
        let l = &s.looks[known[n]];
        let (v, ok) = tile.patch(&seat, s.at[known[n]]);
        let (mut m, mut t) = ([0.0f32; 6], 1e-3f32);
        for i in 0..S * S {
            let w = l.w[i] * ok[i] * inner[n][i];
            t += w;
            for k in 0..6 {
                m[k] += w * (l.v[i][k] - v[i][k]);
            }
        }
        off[n] = m.map(|v| v / t);
    }
    tile = empty();
    (0..known.len()).for_each(|n| lay(&mut tile, n, &off, 1.0));
    let alone: Vec<Hint> = (0..known.len())
        .map(|n| {
            lay(&mut tile, n, &off, -1.0);
            let (v, ok) = tile.patch(&seat, s.at[known[n]]);
            lay(&mut tile, n, &off, 1.0);
            compare(&v, &ok, &s.looks[known[n]], &inner[n])
        })
        .collect();
    let mut l: Vec<f32> = alone.iter().filter(|h| h.sure > 0.3).map(|h| h.like).collect();
    l.sort_by(|a, b| a.total_cmp(b));
    let enough = l.len() * 2 >= known.len() && l.len() + 1 >= FEW;
    Weave { tile, seat, neat: if enough { l[l.len() / 2] } else { 0.0 }, low: if enough { l[l.len() / 10] - 0.05 } else { 0.0 }, alone }
}
