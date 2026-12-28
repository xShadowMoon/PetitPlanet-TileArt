//! 对错检查：逐格看画面里铺的是什么砖，和蓝图比。
//!
//! - 先比整格的颜色分布（平均色 + 明暗/色彩层次）。
//! - 同一画面里同种砖长得几乎一样，所以让长得像的格子互相作证，再结合颜色判断是哪种砖。
//! - 拼花这类花纹跨好几格的砖，再看露出来的是不是花纹的那一块，见 `motif.rs`。
//! - 光线（白天/黄昏/夜晚/雪地反光）由画面自己反推，不需要手动吸色。
//! - 认不准就标「看不准」，不会硬说你铺错。

use crate::geom::{is_hud, H3};
use crate::motif::{self, dot, Dot, Hint, Look, Memo, Scene, Shot};
use crate::Blueprint;
use serde::{Deserialize, Serialize};

pub const EMPTY: u8 = 0;
pub const CORRECT: u8 = 1;
pub const WRONG: u8 = 2;
/// 被界面挡住或不在画面里
pub const HIDDEN: u8 = 3;
/// 看不准：颜色太像，或有东西挡着
pub const UNSURE: u8 = 4;

const NQ: usize = 8;

#[derive(Debug, Clone, Copy)]
pub struct Desc {
    pub(crate) m: [f32; 3],
    pub(crate) q: [[f32; NQ]; 3],
    /// 平均线性 RGB，用来反推光线
    lin: [f32; 3],
}

pub(crate) fn to_lin(v: u8) -> f32 {
    let c = v as f32 / 255.0;
    if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
}

/// px：线性 RGB
pub(crate) fn describe(px: &[[f32; 3]]) -> Desc {
    describe_dots(px.iter().map(|p| dot(*p)))
}

fn describe_dots(px: impl Iterator<Item = Dot>) -> Desc {
    let mut lab: [Vec<f32>; 3] = std::array::from_fn(|_| Vec::with_capacity(motif::S * motif::S));
    let mut lin = [0.0; 3];
    for p in px {
        for k in 0..3 {
            lab[k].push(p[k]);
            lin[k] += p[k + 3];
        }
    }
    let n = lab[0].len().max(1);
    let lin = lin.map(|v| v / n as f32);
    let mut d = Desc { m: [0.0; 3], q: [[0.0; NQ]; 3], lin };
    for k in 0..3 {
        let v = &mut lab[k];
        d.m[k] = v.iter().sum::<f32>() / n as f32;
        v.sort_by(|a, b| a.total_cmp(b));
        for i in 0..NQ {
            // 每段取平均，抗单点噪声
            let (a, b) = (i * n / NQ, ((i + 1) * n / NQ).max(i * n / NQ + 1).min(n));
            let s = &v[a.min(n - 1)..b];
            d.q[k][i] = s.iter().sum::<f32>() / s.len().max(1) as f32 - d.m[k];
        }
    }
    d
}

/// 两个样子差多少。权重由实机截图量出：同一种砖中位数约 4，不同砖 98% 在 6.7 以上。
pub fn dist(a: &Desc, b: &Desc) -> f32 {
    let d = [(a.m[0] - b.m[0]) * 0.5, a.m[1] - b.m[1], a.m[2] - b.m[2]];
    let base = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
    let s = |k: usize| (0..NQ).map(|i| (a.q[k][i] - b.q[k][i]).abs()).sum::<f32>() / NQ as f32;
    base + 0.6 * s(0) + 0.4 * (s(1) + s(2))
}

#[derive(Debug, Clone)]
struct Tex(Vec<[f32; 3]>);

impl Tex {
    fn lit(&self, g: [f32; 3]) -> Desc {
        let v: Vec<[f32; 3]> = self.0.iter().map(|p| [p[0] * g[0], p[1] * g[1], p[2] * g[2]]).collect();
        describe(&v)
    }
    fn mean(&self) -> [f32; 3] {
        let n = self.0.len() as f32;
        let mut m = [0.0; 3];
        for p in &self.0 {
            for k in 0..3 {
                m[k] += p[k] / n;
            }
        }
        m
    }
}

/// 图标颜色 -> 铺在地上的大致颜色（线性 RGB 的乘加关系，由实机截图拟合）
const ICON: [(f32, f32); 3] = [(0.957, 0.207), (1.055, 0.201), (1.314, 0.004)];
/// 同一时刻雪地的颜色，和上面、`real.rs` 是同一套光线
const SNOW: [f32; 3] = [0.815, 0.829, 0.647];

/// 草地，以及草地上自带的黄色叶片斑
const GRASS: [f32; 3] = [0.321, 0.477, 0.053];
const LEAF: [f32; 3] = [0.665, 0.528, 0.091];

/// 沙土、泥土、花草小径，和天然地面分不出来
const NATURAL: [&str; 4] = ["path-overgrown-dirt", "path-rustic-dirt", "path-tilled-soil", "path-flower-meadow"];

struct Ref {
    tex: Tex,
    /// 颜色估计有多大误差
    sigma: f32,
    /// 砖面上有没有花纹：一格里总看得到起伏
    figured: bool,
}

/// 贴图里的起伏够不够大
fn is_figured(px: &[u8]) -> bool {
    let n = ((px.len() / 3) as f64).sqrt() as usize;
    if n < 12 {
        return false;
    }
    let at = |i: usize| (i * (n - 4) / motif::S + 2).min(n - 1);
    let v = (0..motif::S * motif::S).map(|i| {
        let k = (at(i / motif::S) * n + at(i % motif::S)) * 3;
        dot([0, 1, 2].map(|c| to_lin(px[k + c]) * ICON[c].0 + ICON[c].1))
    });
    motif::rough(&Look { v: v.collect(), w: vec![1.0; motif::S * motif::S] }) > 3.0
}

fn ref_of(id: &str, px: &[u8], rgb: [u8; 3]) -> Ref {
    let figured = is_figured(px);
    if let Some(r) = crate::real::REAL.iter().find(|r| r.0 == id) {
        return Ref { tex: Tex(r.1.iter().map(|c| c.map(to_lin)).collect()), sigma: 5.0, figured };
    }
    if let Some(c) = motif::colors(id) {
        return Ref { tex: Tex(c), sigma: 7.0, figured: true };
    }
    let fix = |c: [u8; 3]| [0, 1, 2].map(|k| (to_lin(c[k]) * ICON[k].0 + ICON[k].1).max(0.004));
    let tex = if px.len() >= 48 { px.chunks_exact(3).map(|c| fix([c[0], c[1], c[2]])).collect() } else { vec![fix(rgb); 16] };
    Ref { tex: Tex(tex), sigma: 9.0, figured }
}

/// 记住的光线，以及在这种光线下空地和各种砖的样子
#[derive(Debug, Clone, Default)]
pub struct Light {
    pub gain: Option<[f32; 3]>,
    /// 已经认准的砖的实际颜色修正（相对预计颜色的倍数），跨光线通用
    learned: Vec<(String, [f32; 3])>,
    /// 每种砖的花纹从哪里排起
    woven: Vec<(String, Memo)>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VerifyResult {
    pub statuses: Vec<u8>,
    /// 铺错的格子实际像什么：砖序号；不在蓝图里的砖为 -2；没有则 -1
    pub detected: Vec<i32>,
    /// detected 为 -2 时的砖名
    pub other: Vec<Option<String>>,
    pub total: usize,
    pub correct: usize,
    pub wrong: usize,
    pub unsure: usize,
    /// 已经看清过光线、能给出判断
    pub ready: bool,
}

/// 一格的取样
struct Cell {
    /// 线性 RGB；没看到的点是 None
    px: Vec<Option<[f32; 3]>>,
    /// 目标砖；-1 是空地
    t: i32,
    at: usize,
    pos: (i64, i64),
}

pub(crate) const RGBA: [usize; 3] = [0, 1, 2];
pub(crate) const BGRA: [usize; 3] = [2, 1, 0];

/// 物品栏展开时，屏幕最底下是一条固定的深灰色
pub(crate) fn has_tray(px: &[u8], w: usize, h: usize, ch: [usize; 3]) -> bool {
    let (mut hit, mut n) = (0, 0);
    for y in [h * 970 / 1000, h * 978 / 1000] {
        for x in (w / 5..w * 4 / 5).step_by((w / 160).max(1)) {
            let k = (y * w + x) * 4;
            n += 1;
            hit += [59i32, 57, 54].iter().enumerate().all(|(c, v)| (px[k + ch[c]] as i32 - v).abs() < 14) as i32;
        }
    }
    hit * 10 > n * 7
}

/// 物品栏上方有一层向下渐深的阴影（实测到物品栏边只剩 58% 亮度），这里还原回去
fn unshade(v: f64) -> f32 {
    let t = ((v - 0.34) / 0.40).clamp(0.0, 1.05);
    (1.0 / (1.0 - 0.42 * t.powf(1.7))) as f32
}

/// 取一格里看得到的点。None 表示被界面挡住或出了画面。
#[allow(clippy::too_many_arguments)]
pub(crate) fn sample(px: &[u8], w: usize, h: usize, hm: &H3, cx: f64, cy: f64, shade: bool, ch: [usize; 3]) -> Option<Vec<[f32; 3]>> {
    Some(sample_all(px, w, h, hm, cx, cy, shade, ch)?.into_iter().flatten().collect())
}

/// 取一格里 10x10 个点，被界面挡住的点是 None
#[allow(clippy::too_many_arguments)]
fn sample_all(buf: &[u8], w: usize, h: usize, hm: &H3, cx: f64, cy: f64, shade: bool, ch: [usize; 3]) -> Option<Vec<Option<[f32; 3]>>> {
    let mut px = Vec::with_capacity(motif::S * motif::S);
    let mut miss = 0;
    for j in 0..motif::S {
        for i in 0..motif::S {
            let (u, v) = (cx + motif::spot(i), cy + motif::spot(j));
            if hm.w(u, v) <= 0.02 {
                return None;
            }
            let p = hm.at(u, v);
            if is_hud(p.0, p.1, w as f64, h as f64) {
                miss += 1;
                if miss > 12 {
                    return None;
                }
                px.push(None);
                continue;
            }
            let k = ((p.1 as usize).min(h - 1) * w + (p.0 as usize).min(w - 1)) * 4;
            let f = if shade { unshade(p.1 / h as f64) } else { 1.0 };
            px.push(Some(LIN.with(|t| [t[buf[k + ch[0]] as usize] * f, t[buf[k + ch[1]] as usize] * f, t[buf[k + ch[2]] as usize] * f])));
        }
    }
    Some(px)
}

thread_local! {
    static LIN: [f32; 256] = std::array::from_fn(|i| to_lin(i as u8));
}

pub struct Checker {
    ids: Vec<String>,
    pal: Vec<Ref>,
    /// 有实拍花纹的砖
    shots: Vec<Option<Shot>>,
    /// 蓝图没用到的砖：名字、样子、是不是和天然地面一个样
    extra: Vec<(String, Ref, bool)>,
    /// 各种空地：(线性颜色, 误差)
    grounds: Vec<([f32; 3], f32)>,
}

fn clamp_gain(g: [f32; 3]) -> Option<[f32; 3]> {
    let mx = g[0].max(g[1]).max(g[2]);
    let mn = g[0].min(g[1]).min(g[2]);
    (mn > 0.015 && mx < 2.2 && mx / mn < 9.0).then_some(g)
}

/// 这种光线合不合理：白天偏暖、夜晚偏蓝都正常，偏绿、偏紫就不正常
fn light_prior(g: [f32; 3]) -> f32 {
    let l = g.map(|v| v.max(1e-3).ln());
    let tint = l[1] - 0.5 * (l[0] + l[2]);
    let warm = l[0] - l[2];
    let bright = (l[0] + l[1] + l[2]) / 3.0;
    -(tint / 0.18).powi(2) - (warm / 0.9).powi(2) - (bright / 1.3).powi(2)
}

/// 平平的一片，又绿又黄：没有哪种路面是这样，只会是草地。草地深浅变化很大，光靠和参考色比会认不出
fn is_grass(d: &Desc, g: [f32; 3], e: f32) -> bool {
    let l = dot([0, 1, 2].map(|k| d.lin[k] / e / g[k]));
    let rough: f32 = d.q.iter().flatten().map(|v| v.abs()).sum::<f32>() / NQ as f32;
    l[1] < -15.0 && l[2] > 28.0 && rough < 9.0
}

const G: usize = 0;
/// 连最像的都差这么远：不是砖也不是地，多半有人物、家具挡着
const STRANGE: f32 = -5.5;

/// 看过一遍以后知道的事
#[derive(Default)]
struct Known {
    /// 空地的几种样子，第一种最常见
    bare: Vec<Desc>,
    /// 每种砖的花纹对每一格的说法
    hints: Vec<Option<Vec<Hint>>>,
    /// 每格里的起伏比一般空地大多少：越大越不像空地
    figure: Vec<f32>,
}

struct Pass {
    /// 每格最像的类别：0 空地，1.. 蓝图里的砖，再往后是别的砖
    best: Vec<usize>,
    margin_t: Vec<f32>,
    margin_g: Vec<f32>,
    /// 只看颜色有多像
    top: Vec<f32>,
    total: f32,
}

impl Checker {
    pub fn new(bp: &Blueprint) -> Self {
        let g = |c: [u8; 3]| c.map(to_lin);
        Checker {
            ids: bp.palette.iter().map(|p| p.id.clone()).collect(),
            pal: bp.palette.iter().map(|p| ref_of(&p.id, &p.px, p.rgb)).collect(),
            shots: bp.palette.iter().map(|p| Shot::of(&p.id)).collect(),
            extra: bp
                .others
                .iter()
                .filter(|o| !bp.palette.iter().any(|p| p.id == o.id))
                .map(|p| (p.name.clone(), ref_of(&p.id, &p.px, p.rgb), NATURAL.contains(&p.id.as_str())))
                .collect(),
            grounds: vec![(SNOW, 6.0), (GRASS, 9.0), (g([226, 207, 155]), 12.0), (g([157, 123, 82]), 12.0)],
        }
    }

    fn lit(&self, r: &Ref, g: [f32; 3], fix: [f32; 3], e: f32) -> Desc {
        let k = [0, 1, 2].map(|i| g[i] * fix[i] * e);
        r.tex.lit(k)
    }

    /// 空地可能是什么样子
    fn soil(&self, bare: &[Desc], g: [f32; 3], e: f32) -> Vec<(Desc, f32)> {
        let lit = |c: [f32; 3]| describe(&[[0, 1, 2].map(|k| c[k] * g[k] * e); 8]);
        let mut gr: Vec<(Desc, f32)> = self.grounds.iter().map(|(c, s)| (lit(*c), *s)).collect();
        // 画面里空地的实际样子和某种地面对得上时，就以实际样子为准，标准收紧
        if let Some(b) = bare.first() {
            if let Some((i, z)) = gr.iter().map(|r| dist(b, &r.0) / r.1).enumerate().min_by(|a, b| a.1.total_cmp(&b.1)) {
                if z < 1.5 {
                    // 其他种类的地面基本可以排除（误差放大到只作兜底）
                    gr = vec![(*b, 4.0), (gr[i].0, 4.5)];
                    if self.grounds[i].0 == GRASS {
                        gr.push((lit(LEAF), 7.0));
                    }
                    // 下雪、化雪时地面是半雪半草，花印也蒙着一层白
                    if self.grounds[i].0 == SNOW {
                        for t in [0.25, 0.5, 0.75] {
                            gr.push((lit([0, 1, 2].map(|k| SNOW[k] * (1.0 - t) + GRASS[k] * t)), 5.0));
                            gr.push((lit([0, 1, 2].map(|k| SNOW[k] * (1.0 - t) + LEAF[k] * t)), 5.0));
                        }
                    }
                }
            }
        }
        gr.extend(bare.iter().skip(1).map(|b| (*b, 4.5)));
        gr
    }

    /// 空地不止一种样子：半边雪半边草，一片晒着一片在影子里。
    /// 没有蓝图目标、或者散在好几种目标上，又和某种地面合得来的，才算空地
    fn bare_looks(&self, cells: &[Cell], desc: &[Desc], nb: &Neighbors, p: &Pass, g: [f32; 3], e: f32) -> Vec<Desc> {
        let mut out: Vec<Desc> = nb.bare.into_iter().collect();
        let mut soils = vec![];
        for (c, s) in &self.grounds {
            for d in [1.0f32, 0.7, 0.5, 0.35] {
                let d = motif::shade(d);
                soils.push((describe(&[[0, 1, 2].map(|k| c[k] * g[k] * e * d[k]); 8]), s.min(8.0)));
            }
        }
        // 看着像蓝图里的砖、长得像它的格子也多半该铺这种砖：是铺好的，不是空地
        let laid = |i: usize| (1..=self.pal.len()).contains(&p.best[i]) && nb.vote[i][p.best[i]] > 0.5;
        let mut pool: Vec<usize> = (0..cells.len())
            .filter(|i| (cells[*i].t < 0 || nb.mixed[*i] && nb.crowd[*i] > 2.0) && !laid(*i))
            .filter(|i| soils.iter().any(|(r, s)| dist(&desc[*i], r) < *s))
            .collect();
        pool = pool.iter().copied().step_by((pool.len() / 160).max(1)).collect();
        for _ in 0..4 {
            pool.retain(|i| out.iter().all(|b| dist(&desc[*i], b) > 4.0));
            let near = |a: usize| pool.iter().filter(|b| dist(&desc[a], &desc[**b]) < 5.0).count();
            match pool.iter().map(|a| (near(*a), *a)).max_by_key(|v| v.0) {
                Some((n, i)) if n >= 4 => out.push(desc[i]),
                _ => break,
            }
        }
        out
    }

    /// 给每一格投票。desc 已按 e 统一曝光。
    #[allow(clippy::too_many_arguments)]
    fn vote(&self, cells: &[Cell], desc: &[Desc], w: &Neighbors, known: &Known, g: [f32; 3], e: f32, light: &Light) -> Pass {
        let np = self.pal.len();
        let nl = 1 + np + self.extra.len();
        let mut refs: Vec<Vec<(Desc, f32)>> = Vec::with_capacity(nl);
        for (i, r) in self.pal.iter().enumerate() {
            let mut v = vec![(self.lit(r, g, [1.0; 3], e), r.sigma)];
            // 学到的实际颜色只会让它更好认，不会反过来把原来认得的变成不认得
            if let Some(l) = light.learned.iter().find(|l| l.0 == self.ids[i]) {
                v.push((self.lit(r, g, l.1, e), 4.5));
            }
            refs.push(v);
        }
        for (_, r, _) in &self.extra {
            refs.push(vec![(self.lit(r, g, [1.0; 3], e), r.sigma + 1.0)]);
        }
        let gr = self.soil(&known.bare, g, e);
        let col = |d: &Desc, r: &(Desc, f32)| {
            let z = dist(d, &r.0) / r.1;
            -0.5 * (z * z).min(70.0) - 0.5 * (r.1 / 5.0).ln()
        };
        let mut out = Pass { best: vec![], margin_t: vec![], margin_g: vec![], top: vec![], total: 0.0 };
        let mut sc = vec![0.0f32; nl];
        let mut weight = 0.0f32;
        let most = |d: &Desc, r: &[(Desc, f32)]| r.iter().map(|r| col(d, r)).fold(f32::MIN, f32::max);
        let mut votes = vec![-3.0f32; nl];
        for (i, c) in cells.iter().enumerate() {
            votes[..=np].copy_from_slice(&w.vote[i]);
            sc[G] = most(&desc[i], &gr).max(if is_grass(&desc[i], g, e) { -1.5 } else { f32::MIN });
            for l in 0..nl - 1 {
                sc[l + 1] = most(&desc[i], &refs[l]);
                if let Some(h) = known.hints.get(l).and_then(|h| h.as_ref()).map(|h| &h[i]) {
                    if h.yes() {
                        // 花纹对上了：影子里颜色变了也不怕，也不用管长得像谁
                        sc[l + 1] = sc[l + 1].max(h.tone - 0.3);
                        votes[l + 1] = votes[l + 1].max(-1.0);
                    } else if h.score < -2.0 {
                        votes[l + 1] = votes[l + 1].min(1.6);
                    }
                    sc[l + 1] += h.score;
                }
            }
            for (s, v) in sc.iter_mut().zip(&votes) {
                *s += v;
            }
            let (mut b, mut bs) = (0, f32::MIN);
            for (l, s) in sc.iter().enumerate() {
                if *s > bs {
                    bs = *s;
                    b = l;
                }
            }
            // 该铺带花纹的砖，还不知道花纹长什么样：起伏比别处的空地大得多，就更像铺了。
            // 只在「空着」和「铺对了」之间作证，不拿来说谁铺错了
            let mut lift = 0.0;
            if c.t >= 0 && !known.figure.is_empty() {
                let t = c.t as usize;
                let plain = self.shots[t].is_none() && known.hints.get(t).is_none_or(|h| h.is_none());
                if self.pal[t].figured && plain && sc[t + 1] >= sc[1..].iter().fold(f32::MIN, |a, b| a.max(*b)) {
                    lift = known.figure[i];
                    sc[t + 1] += lift;
                    if sc[t + 1] > sc[G] {
                        (b, bs) = (t + 1, sc[t + 1]);
                    } else {
                        lift = 0.0;
                    }
                }
            }
            let vote = votes[b];
            let own = if c.t >= 0 { sc[c.t as usize + 1] } else { sc[G] };
            out.best.push(b);
            out.top.push(bs - vote - lift);
            out.margin_t.push(bs - own);
            out.margin_g.push(bs - sc[G]);
            out.total += bs.max(-9.0) / (1.0 + w.crowd[i]);
            weight += 1.0 / (1.0 + w.crowd[i]);
        }
        out.total /= weight.max(1e-3);
        out
    }

    /// hm：格子坐标 -> 画面像素。只检查 [r0, r1) 行。
    #[allow(clippy::too_many_arguments)]
    pub fn check(&self, bp: &Blueprint, hm: &H3, rgba: &[u8], w: usize, h: usize, r0: usize, r1: usize, light: &mut Light, loose: f32) -> VerifyResult {
        let shade = has_tray(rgba, w, h, RGBA);
        self.pass(bp, hm, rgba, w, h, r0, r1, light, loose, shade, RGBA)
    }

    /// 直接吃 Windows 抓屏的 BGRA 缓冲，免去整帧拷贝换通道
    #[allow(clippy::too_many_arguments)]
    pub fn check_bgra(&self, bp: &Blueprint, hm: &H3, bgra: &[u8], w: usize, h: usize, r0: usize, r1: usize, light: &mut Light, loose: f32) -> VerifyResult {
        let shade = has_tray(bgra, w, h, BGRA);
        self.pass(bp, hm, bgra, w, h, r0, r1, light, loose, shade, BGRA)
    }

    #[allow(clippy::too_many_arguments)]
    fn pass(&self, bp: &Blueprint, hm: &H3, px: &[u8], w: usize, h: usize, r0: usize, r1: usize, light: &mut Light, loose: f32, shade: bool, ch: [usize; 3]) -> VerifyResult {
        let n = bp.w * bp.h;
        let mut res = VerifyResult {
            statuses: vec![HIDDEN; n],
            detected: vec![-1; n],
            other: vec![None; n],
            total: 0, correct: 0, wrong: 0, unsure: 0, ready: false,
        };
        let mut cells: Vec<Cell> = Vec::new();
        // 外面一圈多半是空地，拿来认识空地长什么样
        for y in r0 as i64 - 1..=r1.min(bp.h) as i64 {
            for x in -1..=bp.w as i64 {
                let inside = x >= 0 && y >= r0 as i64 && x < bp.w as i64 && y < r1.min(bp.h) as i64;
                if let Some(samples) = sample_all(px, w, h, hm, x as f64, y as f64, shade, ch) {
                    let at = if inside { y as usize * bp.w + x as usize } else { usize::MAX };
                    let t = if inside { bp.cells[at] } else { -1 };
                    cells.push(Cell { px: samples, t: if (t as usize) < self.pal.len() { t } else { -1 }, at, pos: (x, y) });
                }
            }
        }
        if !cells.iter().any(|c| c.t >= 0) {
            return res;
        }
        // 统一曝光：让画面里较亮的格子落在固定亮度，白天夜晚就能用同一把尺子
        let mut lum: Vec<f32> = cells.iter().flat_map(|c| c.px.iter().flatten().step_by(5)).map(|p| p[0] * 0.2126 + p[1] * 0.7152 + p[2] * 0.0722).collect();
        lum.sort_by(|a, b| a.total_cmp(b));
        let e = 0.72 / lum[lum.len() * 95 / 100].max(0.01);
        let looks: Vec<Look> = cells
            .iter()
            .map(|c| Look { v: c.px.iter().map(|p| p.map_or([0.0; 6], |p| dot(p.map(|v| v * e)))).collect(), w: c.px.iter().map(|p| p.is_some() as i32 as f32).collect() })
            .collect();
        let desc: Vec<Desc> = looks.iter().map(|l| describe_dots(l.v.iter().zip(&l.w).filter(|v| *v.1 > 0.0).map(|v| *v.0))).collect();
        let nb = Neighbors::new(&cells, &desc, self.pal.len());
        let mut known = Known { bare: nb.bare.into_iter().collect(), ..Default::default() };

        // 猜光线：每种假设都算一遍总分，取最说得通的
        let mut hyp: Vec<([f32; 3], f32)> = vec![([1.0; 3], 0.0)];
        if let Some(g) = light.gain {
            hyp.push((g, 0.25));
        }
        let look = nb.bare;
        for (c, _) in &self.grounds {
            if let Some(d) = look {
                hyp.push(([0, 1, 2].map(|k| d.lin[k] / e / c[k]), 0.0));
            }
        }
        for t in 0..self.pal.len() {
            if let Some(d) = nb.typical(&cells, &desc, t as i32) {
                let m = self.pal[t].tex.mean();
                hyp.push(([0, 1, 2].map(|k| d.lin[k] / e / m[k].max(0.004)), 0.0));
            }
        }
        let hyp: Vec<([f32; 3], f32)> = hyp.into_iter().filter_map(|(g, bonus)| Some((clamp_gain(g)?, bonus))).collect();
        let mut score = vec![0.0f32; hyp.len()];
        let part = hyp.len().div_ceil(threads()).max(1);
        std::thread::scope(|s| {
            for (hyp, score) in hyp.chunks(part).zip(score.chunks_mut(part)) {
                let (cells, desc, nb, known, light) = (&cells, &desc, &nb, &known, &*light);
                s.spawn(move || {
                    for ((g, bonus), v) in hyp.iter().zip(score) {
                        *v = self.vote(cells, desc, nb, known, *g, e, light).total + 0.25 * light_prior(*g) + bonus;
                    }
                });
            }
        });
        let Some(top) = (0..hyp.len()).max_by(|a, b| score[*a].total_cmp(&score[*b])) else { return res };
        let mut g = hyp[top].0;
        let mut p = self.vote(&cells, &desc, &nb, &known, g, e, light);
        for _ in 0..2 {
            // 用认得准的格子修正光线，每种砖一票
            let mut r: [Vec<f32>; 3] = Default::default();
            for l in 0..=self.pal.len() {
                let v: Vec<usize> = (0..cells.len()).filter(|i| p.best[*i] == l && cells[*i].t + 1 == l as i32).collect();
                if v.len() < 3 {
                    continue;
                }
                let m = if l == G {
                    let d = mean_lin(&v, &desc);
                    let Some(c) = self.grounds.iter().min_by(|a, b| {
                        let f = |c: &[f32; 3]| (0..3).map(|k| (d[k] / e / c[k] / g[k]).ln().powi(2)).sum::<f32>();
                        f(&a.0).total_cmp(&f(&b.0))
                    }) else { continue };
                    if c.1 > 8.0 {
                        continue;
                    }
                    c.0
                } else {
                    self.pal[l - 1].tex.mean()
                };
                let d = mean_lin(&v, &desc);
                for k in 0..3 {
                    r[k].push(d[k] / e / m[k].max(0.004));
                }
            }
            if r[0].is_empty() {
                break;
            }
            let m = [0, 1, 2].map(|k| {
                r[k].sort_by(|a, b| a.total_cmp(b));
                r[k][r[k].len() / 2]
            });
            let Some(m) = clamp_gain(m) else { break };
            g = [0, 1, 2].map(|k| (m[k] * g[k]).sqrt());
            p = self.vote(&cells, &desc, &nb, &known, g, e, light);
        }
        light.gain = Some(g);
        known.bare = self.bare_looks(&cells, &desc, &nb, &p, g, e);
        // 空地一般有多平。空地自己就坑坑洼洼（花丛、碎叶）时，这一条不作数
        let rough: Vec<f32> = looks.iter().map(motif::rough).collect();
        let mut flat: Vec<f32> = (0..cells.len()).filter(|i| !(1..=self.pal.len()).contains(&p.best[*i])).map(|i| rough[i]).collect();
        if flat.len() >= 8 {
            flat.sort_by(|a, b| a.total_cmp(b));
            let usual = flat[flat.len() / 2].max(1.0);
            let clean = flat.iter().filter(|r| **r < 2.5 * usual).count() as f32 / flat.len() as f32;
            known.figure = rough.iter().map(|r| (clean * 2.0 - 1.0).max(0.0) * (3.0 * (r / usual / 2.0).max(0.1).ln()).clamp(0.0, 2.5)).collect();
        }
        p = self.vote(&cells, &desc, &nb, &known, g, e, light);
        // 跨格的花纹：先看颜色认出来的，再按花纹重新认；第二遍时认准的格子更多，自己拼的花纹也更准
        for round in 0..2 {
            self.weave(&cells, &looks, &p, &mut known, g.map(|v| v * e), light, round == 0);
            if known.hints.iter().all(|h| h.is_none()) {
                break;
            }
            p = self.vote(&cells, &desc, &nb, &known, g, e, light);
            known.bare = self.bare_looks(&cells, &desc, &nb, &p, g, e);
            p = self.vote(&cells, &desc, &nb, &known, g, e, light);
        }
        // 认准的砖记下实际颜色，之后哪怕只剩一格也认得
        for t in (0..self.pal.len()).filter(|t| self.pal[*t].sigma > 5.0) {
            let v: Vec<usize> = (0..cells.len()).filter(|i| cells[*i].t == t as i32 && p.best[*i] == t + 1 && p.margin_g[*i] > 4.0).collect();
            if v.len() >= 5 {
                let (d, m) = (mean_lin(&v, &desc), self.pal[t].tex.mean());
                let f = [0, 1, 2].map(|k| (d[k] / e / g[k] / m[k].max(0.004)).clamp(0.4, 2.5));
                let id = &self.ids[t];
                match light.learned.iter_mut().find(|l| &l.0 == id) {
                    Some(l) => l.1 = [0, 1, 2].map(|k| l.1[k] * 0.8 + f[k] * 0.2),
                    None => light.learned.push((id.clone(), f)),
                }
            }
        }
        res.ready = true;
        for (i, c) in cells.iter().enumerate() {
            if c.at == usize::MAX || c.t < 0 {
                continue;
            }
            let stamped = bp.stamps.as_ref().is_some_and(|s| s.get(c.at).is_some_and(|v| v.is_some()));
            let b = p.best[i];
            res.statuses[c.at] = if b == c.t as usize + 1 && p.top[i] >= STRANGE {
                CORRECT
            } else if p.top[i] < STRANGE {
                UNSURE
            } else if b == G {
                if p.margin_t[i] > 0.8 { EMPTY } else { UNSURE }
            } else if stamped {
                // 印花盖住了砖面，样子对不上很正常，不敢说错
                UNSURE
            } else if p.margin_t[i] > 3.0 * loose && p.margin_g[i] > 2.0 * loose {
                if b <= self.pal.len() {
                    res.detected[c.at] = b as i32 - 1;
                } else if nb.crowd[i] > 1.2 && nb.mixed[i] || self.extra[b - 1 - self.pal.len()].2 {
                    // 同一种样子散落在好几种目标上、或者就像一片沙土草地：是地面自己的样子，不是谁铺错了
                    res.statuses[c.at] = EMPTY;
                    continue;
                } else if p.top[i] < -2.6 {
                    // 蓝图外的砖只有很像才敢点名
                    res.statuses[c.at] = UNSURE;
                    continue;
                } else {
                    res.detected[c.at] = -2;
                    res.other[c.at] = Some(self.extra[b - 1 - self.pal.len()].0.clone());
                }
                WRONG
            } else {
                UNSURE
            };
        }
        res
    }

    /// 每种砖的花纹对每一格怎么说。first：第一遍用实拍的花纹对位置，之后只重新拼那些自己学的
    #[allow(clippy::too_many_arguments)]
    fn weave(&self, cells: &[Cell], looks: &[Look], p: &Pass, known: &mut Known, gain: [f32; 3], light: &mut Light, first: bool) {
        let at: Vec<(f64, f64)> = cells.iter().map(|c| (c.pos.0 as f64, c.pos.1 as f64)).collect();
        let free: Vec<bool> = cells.iter().map(|c| c.t < 0).collect();
        let index: std::collections::HashMap<(i64, i64), usize> = cells.iter().enumerate().map(|(i, c)| (c.pos, i)).collect();
        known.hints.resize_with(self.pal.len(), || None);
        let jobs: Vec<(usize, Memo)> = (0..self.pal.len())
            .filter(|t| first || self.shots[*t].is_none() || known.hints[*t].is_none())
            .filter(|t| cells.iter().any(|c| c.t == *t as i32))
            .map(|t| (t, light.woven.iter().find(|w| w.0 == self.ids[t]).map_or(Memo::default(), |w| w.1)))
            .collect();
        let done: Vec<(usize, Memo, Option<Vec<Hint>>)> = std::thread::scope(|s| {
            let run: Vec<_> = jobs
                .into_iter()
                .map(|(t, mut memo)| {
                    let (at, free, index) = (&at, &free, &index);
                    s.spawn(move || {
                        let want: Vec<bool> = cells.iter().map(|c| c.t == t as i32).collect();
                        let laid: Vec<bool> = (0..cells.len()).map(|i| p.best[i] == t + 1 && p.margin_g[i] > 1.5 && p.top[i] > STRANGE).collect();
                        let there = |x: i64, y: i64| index.get(&(x, y)).is_some_and(|i| p.best[*i] == t + 1 || want[*i] && p.margin_t[*i] < 2.0);
                        let joined = cells.iter().map(|c| [(-1, 0), (1, 0), (0, -1), (0, 1)].map(|d| there(c.pos.0 + d.0, c.pos.1 + d.1))).collect();
                        let scene = Scene { id: &self.ids[t], looks, at, want, laid, free, joined, gain };
                        let shot = self.shots[t].as_ref().filter(|_| first).and_then(|s| motif::by_shot(s, &scene, &mut memo));
                        let hints = shot.or_else(|| motif::by_self(&scene, &mut memo));
                        (t, memo, hints)
                    })
                })
                .collect();
            run.into_iter().filter_map(|h| h.join().ok()).collect()
        });
        for (t, memo, hints) in done {
            known.hints[t] = hints;
            match light.woven.iter_mut().find(|w| w.0 == self.ids[t]) {
                Some(w) => w.1 = memo,
                None => light.woven.push((self.ids[t].clone(), memo)),
            }
        }
    }
}

/// 分几份同时算
fn threads() -> usize {
    std::thread::available_parallelism().map_or(2, |v| v.get()).clamp(1, 6)
}

fn mean_lin(v: &[usize], d: &[Desc]) -> [f32; 3] {
    let mut m = [0.0; 3];
    for i in v {
        for k in 0..3 {
            m[k] += d[*i].lin[k] / v.len() as f32;
        }
    }
    m
}

/// 「长得一样的格子互相作证」：每格收集和它长得像的其他格子，看它们在蓝图上该是什么。
struct Neighbors {
    vote: Vec<Vec<f32>>,
    bare: Option<Desc>,
    /// 有多少格和它长得像
    crowd: Vec<f32>,
    /// 长得像它的格子，在蓝图上是不是该铺好几种不同的砖
    mixed: Vec<bool>,
}

impl Neighbors {
    fn new(cells: &[Cell], desc: &[Desc], np: usize) -> Self {
        let n = cells.len();
        let mut cnt = vec![0.0f32; np + 1];
        for c in cells {
            cnt[(c.t + 1) as usize] += 1.0;
        }
        let prob: Vec<f32> = cnt.iter().map(|c| (c + 0.5) / (n as f32 + 1.0)).collect();
        let pool: Vec<usize> = (0..n).step_by((n / 700).max(1)).collect();
        let nt = threads();
        let mut vote = vec![(Vec::new(), 0.0f32, false); n];
        std::thread::scope(|s| {
            for (ci, chunk) in vote.chunks_mut(n.div_ceil(nt)).enumerate() {
                let (pool, prob) = (&pool, &prob);
                let base = ci * n.div_ceil(nt);
                s.spawn(move || {
                    for (o, v) in chunk.iter_mut().enumerate() {
                        let i = base + o;
                        let mut by = vec![0.0f32; np + 1];
                        let mut sum = 0.0;
                        for &j in pool {
                            if j != i {
                                let d = dist(&desc[i], &desc[j]) / 4.2;
                                if d < 1.5 {
                                    // 扣掉尾巴：几百格「有点像」加起来不能顶过几格「很像」
                                    let k = ((-d * d).exp() - 0.105) / 0.895;
                                    // 蓝图外面可能本来就铺着别的地板，说服力打折
                                    let k = if cells[j].at == usize::MAX { k * 0.35 } else { k };
                                    by[(cells[j].t + 1) as usize] += k;
                                    sum += k;
                                }
                            }
                        }
                        // 证据到 4 格左右就够了，再多也不加分：整片铺反时得让颜色说了算
                        let f = if sum > 4.0 { 4.0 / sum } else { 1.0 };
                        v.1 = sum;
                        v.2 = by[1..].iter().fold(0.0f32, |a, b| a.max(*b)) < 0.6 * sum;
                        v.0 = (0..=np)
                            .map(|l| {
                                if l == G {
                                    // 空地可以出现在任何格子上，出现在「本来就该空着」的格子上更说明问题
                                    return f * by[0] * (0.9 / prob[0].max(0.2)).ln().max(0.35) + 0.4;
                                }
                                let hit = by[l] * (0.85 / prob[l] + 0.15).ln();
                                let miss = (sum - by[l] - by[0]) * 0.15f32.ln() + by[0] * 0.1f32.ln();
                                f * (hit + miss) + if cells[i].t + 1 == l as i32 { 1.6 } else { 0.0 }
                            })
                            .collect();
                    }
                });
            }
        });
        let crowd = vote.iter().map(|v| v.1).collect();
        let mixed = vote.iter().map(|v| v.2).collect();
        let vote = vote.into_iter().map(|v| v.0).collect();
        let mut r = Neighbors { vote, bare: None, crowd, mixed };
        r.bare = r.typical(cells, desc, -1);
        r
    }
    /// 目标为 t 的格子里最常见的样子
    fn typical(&self, cells: &[Cell], desc: &[Desc], t: i32) -> Option<Desc> {
        let v: Vec<usize> = (0..cells.len()).filter(|i| cells[*i].t == t).collect();
        let v: Vec<usize> = v.iter().copied().step_by((v.len() / 40).max(1)).collect();
        v.iter()
            .map(|a| (v.iter().filter(|b| dist(&desc[*a], &desc[**b]) < 5.0).count(), *a))
            .max_by_key(|x| x.0)
            .map(|x| desc[x.1])
    }
}

/// 跨帧稳定：铺错要连续看到两次才报；挡住时保留之前的结论。
#[derive(Debug, Clone, Default)]
pub struct Memory {
    pub status: Vec<u8>,
    pub detected: Vec<i32>,
    pub other: Vec<Option<String>>,
    /// 手动标对（F6）锁定的格子：自动查对错不会再把它们改回铺错或问号
    pub locked: Vec<bool>,
    pend: Vec<(u8, u8)>,
}

impl Memory {
    pub fn reset(&mut self) {
        *self = Memory::default();
    }
    pub fn set_locked(&mut self, cells: &[(usize, bool)], bp: &Blueprint) {
        let n = bp.cells.len();
        if self.status.len() != n {
            self.status = vec![EMPTY; n];
            self.detected = vec![-1; n];
            self.other = vec![None; n];
        }
        if self.locked.len() != n {
            self.locked.resize(n, false);
        }
        if self.pend.len() != n {
            self.pend.resize(n, (EMPTY, 0));
        }
        for &(i, lock) in cells {
            if i >= n || bp.cells[i] < 0 {
                continue;
            }
            self.locked[i] = lock;
            if lock {
                self.status[i] = CORRECT;
                self.detected[i] = bp.cells[i];
                self.other[i] = None;
                self.pend[i] = (CORRECT, 0);
            } else {
                self.status[i] = EMPTY;
                self.detected[i] = -1;
                self.other[i] = None;
                self.pend[i] = (EMPTY, 0);
            }
        }
    }
    /// 之前确认铺对的格子，这次有多少变成「不对」。突然大面积变脸说明是位置偏了，不是砖变了。
    pub fn broken(&self, raw: &VerifyResult) -> bool {
        let (mut n, mut bad) = (0, 0);
        for (i, (a, b)) in self.status.iter().zip(&raw.statuses).enumerate() {
            if self.locked.get(i).copied().unwrap_or(false) {
                continue;
            }
            if *a == CORRECT && *b != HIDDEN {
                n += 1;
                bad += (*b != CORRECT) as usize;
            }
        }
        n >= 12 && bad * 2 > n
    }
    pub fn merge(&mut self, raw: &mut VerifyResult, bp: &Blueprint) {
        let n = raw.statuses.len();
        if self.status.len() != n {
            self.status = vec![EMPTY; n];
            self.detected = vec![-1; n];
            self.other = vec![None; n];
        }
        if self.locked.len() != n {
            self.locked.resize(n, false);
        }
        if self.pend.len() != n {
            self.pend = vec![(EMPTY, 0); n];
        }
        let (mut c, mut w, mut u, mut t) = (0, 0, 0, 0);
        for i in 0..n {
            if bp.cells[i] < 0 {
                raw.statuses[i] = EMPTY;
                self.status[i] = EMPTY;
                self.locked[i] = false;
                continue;
            }
            t += 1;
            if self.locked[i] {
                self.status[i] = CORRECT;
                self.detected[i] = bp.cells[i];
                self.other[i] = None;
                c += 1;
                continue;
            }
            let s = raw.statuses[i];
            if s != HIDDEN {
                if s == self.status[i] {
                    self.pend[i] = (s, 0);
                    self.detected[i] = raw.detected[i];
                    self.other[i] = raw.other[i].take();
                } else {
                    let p = &mut self.pend[i];
                    *p = if p.0 == s { (s, p.1 + 1) } else { (s, 1) };
                    // 「看不准」多半是手、人物、宠物路过，多等几次再改口
                    let need = match s {
                        CORRECT => 1,
                        UNSURE => 4,
                        _ => 2,
                    };
                    if p.1 >= need {
                        self.status[i] = s;
                        self.detected[i] = raw.detected[i];
                        self.other[i] = raw.other[i].take();
                    }
                }
            }
            match self.status[i] {
                CORRECT => c += 1,
                WRONG => w += 1,
                UNSURE => u += 1,
                _ => {}
            }
        }
        raw.statuses.clone_from(&self.status);
        raw.detected.clone_from(&self.detected);
        raw.other.clone_from(&self.other);
        raw.total = t;
        raw.correct = c;
        raw.wrong = w;
        raw.unsure = u;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn to_bgra(rgba: &[u8]) -> Vec<u8> {
        rgba.chunks_exact(4).flat_map(|p| [p[2], p[1], p[0], p[3]]).collect()
    }

    #[test]
    fn bgra_matches_rgba_for_tray_and_sampling() {
        let (w, h) = (320, 200);
        let mut rgba = vec![0u8; w * h * 4];
        for y in 0..h {
            for x in 0..w {
                let k = (y * w + x) * 4;
                let tray = y >= h * 96 / 100;
                rgba[k] = if tray { 59 } else { (x * 255 / w) as u8 };
                rgba[k + 1] = if tray { 57 } else { (y * 255 / h) as u8 };
                rgba[k + 2] = if tray { 54 } else { ((x + y) % 256) as u8 };
                rgba[k + 3] = 255;
            }
        }
        let bgra = to_bgra(&rgba);
        assert!(has_tray(&rgba, w, h, RGBA));
        assert!(has_tray(&bgra, w, h, BGRA));
        assert!(!has_tray(&rgba, w, h, BGRA) || has_tray(&rgba, w, h, RGBA));

        let hm = H3([20.0, 0.0, 60.0, 0.0, 20.0, 40.0, 0.0, 0.0, 1.0]);
        let a = sample(&rgba, w, h, &hm, 1.0, 1.0, true, RGBA).unwrap();
        let b = sample(&bgra, w, h, &hm, 1.0, 1.0, true, BGRA).unwrap();
        assert_eq!(a, b);
    }

    #[test]
    fn locked_cells_survive_merge_and_unlock() {
        let bp = Blueprint {
            v: 1,
            w: 2,
            h: 2,
            ground_rgb: [0, 0, 0],
            palette: vec![crate::PaletteItem { id: "a".into(), code: "A".into(), name: "A".into(), rgb: [10, 20, 30], kind: "road".into(), count: 3, px: vec![], tex: String::new() }],
            cells: vec![0, 0, 0, -1],
            stamps: None,
            others: vec![],
            terrain: None,
        };
        let mut mem = Memory::default();
        mem.set_locked(&[(0, true), (3, true)], &bp);
        assert_eq!(mem.status[0], CORRECT);
        assert!(mem.locked[0] && !mem.locked[3]);
        // 连续多次识别为铺错，锁定的格子仍保持已铺好
        for _ in 0..4 {
            let mut raw = VerifyResult { statuses: vec![WRONG, WRONG, CORRECT, EMPTY], detected: vec![-1, -1, 0, -1], other: vec![None; 4], total: 3, correct: 1, wrong: 2, unsure: 0, ready: true };
            mem.merge(&mut raw, &bp);
            assert_eq!(raw.statuses[0], CORRECT);
        }
        assert_eq!(mem.status[1], WRONG);
        mem.set_locked(&[(0, false)], &bp);
        assert!(!mem.locked[0] && mem.status[0] == EMPTY);
    }
}
