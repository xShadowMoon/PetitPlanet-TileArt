//! 找回位置：重新打开、或镜头转丢以后，凭「哪些格子已经铺好」在画面里找到蓝图该放哪。
//!
//! 只看「同种砖是不是长得一样、不同砖是不是不一样」，不看绝对颜色，所以白天铺的晚上也能认回来。

use crate::geom::H3;
use crate::verify::{describe, has_tray, sample, BGRA, CORRECT, EMPTY, RGBA};
use crate::Blueprint;

/// 每转 90° 的格子变换（以蓝图左上角为轴）
pub fn turn(k: usize) -> H3 {
    match k % 4 {
        0 => H3::IDENTITY,
        1 => H3([0.0, -1.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0]),
        2 => H3([-1.0, 0.0, 0.0, 0.0, -1.0, 0.0, 0.0, 0.0, 1.0]),
        _ => H3([0.0, 1.0, 0.0, -1.0, 0.0, 0.0, 0.0, 0.0, 1.0]),
    }
}

/// grid：画面里认出来的格子 -> 像素（原点随意）。返回 蓝图格子 -> grid 格子 的变换和把握程度。
pub fn locate(bp: &Blueprint, status: &[u8], grid: &H3, rgba: &[u8], w: usize, h: usize) -> Option<(H3, f64)> {
    locate_near(bp, status, grid, None, rgba, w, h)
}

/// now：蓝图现在的位置。要把蓝图转个 90° 才对得上的，得有更足的证据，免得一贴合蓝图就横过来
pub fn locate_near(bp: &Blueprint, status: &[u8], grid: &H3, now: Option<&H3>, rgba: &[u8], w: usize, h: usize) -> Option<(H3, f64)> {
    locate_near_ch(bp, status, grid, now, rgba, w, h, RGBA)
}

/// 直接吃 Windows 抓屏的 BGRA 缓冲，免去整帧拷贝换通道
pub fn locate_near_bgra(bp: &Blueprint, status: &[u8], grid: &H3, now: Option<&H3>, bgra: &[u8], w: usize, h: usize) -> Option<(H3, f64)> {
    locate_near_ch(bp, status, grid, now, bgra, w, h, BGRA)
}

#[allow(clippy::too_many_arguments)]
fn locate_near_ch(bp: &Blueprint, status: &[u8], grid: &H3, now: Option<&H3>, px: &[u8], w: usize, h: usize, ch: [usize; 3]) -> Option<(H3, f64)> {
    let mut pts: Vec<(f64, f64, usize)> = Vec::new();
    for (i, s) in status.iter().enumerate().take(bp.cells.len()) {
        let t = bp.cells[i];
        if t >= 0 && (*s == CORRECT || *s == EMPTY) {
            let c = if *s == CORRECT { t as usize + 1 } else { 0 };
            pts.push(((i % bp.w) as f64 + 0.5, (i / bp.w) as f64 + 0.5, c));
        }
    }
    let done = pts.iter().filter(|p| p.2 > 0).count();
    if done < 8 {
        return None;
    }
    // 空地只留够对照用的数量，优先保留已铺的
    let keep = |v: Vec<(f64, f64, usize)>, n: usize| {
        let st = v.len().div_ceil(n).max(1);
        v.into_iter().step_by(st).collect::<Vec<_>>()
    };
    let (a, b): (Vec<_>, Vec<_>) = pts.into_iter().partition(|p| p.2 > 0);
    let mut pts = keep(a, 320);
    pts.extend(keep(b, 160));
    let nc = bp.palette.len() + 1;

    // 画面里能看到的格子
    let inv = grid.inv()?;
    let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    for (u, v) in [(0.02, 0.05), (0.98, 0.05), (0.02, 0.74), (0.98, 0.74), (0.5, 0.05), (0.5, 0.74)] {
        let p = (u * w as f64, v * h as f64);
        if inv.w(p.0, p.1) <= 0.0 {
            continue;
        }
        let q = inv.at(p.0, p.1);
        x0 = x0.min(q.0);
        y0 = y0.min(q.1);
        x1 = x1.max(q.0);
        y1 = y1.max(q.1);
    }
    if x0 > x1 {
        return None;
    }
    let (x0, y0) = (x0.floor().max(-90.0) as i64, y0.floor().max(-90.0) as i64);
    let (gw, gh) = ((x1.ceil().min(90.0) as i64 - x0).max(1), (y1.ceil().min(90.0) as i64 - y0).max(1));
    let shade = has_tray(px, w, h, ch);
    let mut feat: Vec<Option<[f32; 4]>> = vec![None; (gw * gh) as usize];
    let nt = std::thread::available_parallelism().map_or(2, |v| v.get()).clamp(1, 8);
    let chunk = feat.len().div_ceil(nt);
    std::thread::scope(|s| {
        for (ci, part) in feat.chunks_mut(chunk).enumerate() {
            s.spawn(move || {
                for (o, f) in part.iter_mut().enumerate() {
                    let i = (ci * chunk + o) as i64;
                    let c = ((x0 + i % gw) as f64, (y0 + i / gw) as f64);
                    // 太小、太远的格子看不清
                    let (a, b) = (grid.at(c.0, c.1), grid.at(c.0 + 1.0, c.1));
                    if (a.0 - b.0).hypot(a.1 - b.1) < 9.0 {
                        continue;
                    }
                    if let Some(samples) = sample(px, w, h, grid, c.0, c.1, shade, ch) {
                        let d = describe(&samples);
                        *f = Some([d.m[0] * 0.5, d.m[1], d.m[2], (d.q[0][7] - d.q[0][0]) * 0.35]);
                    }
                }
            });
        }
    });

    let mut all: Vec<(f64, H3)> = Vec::new();
    for k in 0..4 {
        let r = turn(k);
        let less = now.map_or(0.0, |n| if turned(&grid.mul(&r), n, (bp.w as f64 * 0.5, bp.h as f64 * 0.5)) { 0.12 } else { 0.0 });
        let cells: Vec<(i64, i64, usize)> = pts
            .iter()
            .map(|p| {
                let q = r.at(p.0, p.1);
                (q.0.floor() as i64, q.1.floor() as i64, p.2)
            })
            .collect();
        let (mx0, mx1) = (cells.iter().map(|c| c.0).min()?, cells.iter().map(|c| c.0).max()?);
        let (my0, my1) = (cells.iter().map(|c| c.1).min()?, cells.iter().map(|c| c.1).max()?);
        for dy in (y0 - my1)..=(y0 + gh - my0) {
            for dx in (x0 - mx1)..=(x0 + gw - mx0) {
                if let Some(s) = fit_score(&cells, dx - x0, dy - y0, gw, gh, &feat, nc, pts.len().min(done)) {
                    all.push((s - less, H3::translate(dx as f64, dy as f64).mul(&r)));
                }
            }
        }
    }
    all.sort_by(|a, b| b.0.total_cmp(&a.0));
    let (s, m) = *all.first()?;
    let second = all.get(1).map_or(0.0, |x| x.0);
    (s > 0.62 && s - second > 0.05).then_some((m, s))
}

/// 1 - 组内差异 / 总差异
#[allow(clippy::too_many_arguments)]
fn fit_score(cells: &[(i64, i64, usize)], dx: i64, dy: i64, gw: i64, gh: i64, feat: &[Option<[f32; 4]>], nc: usize, done: usize) -> Option<f64> {
    let mut n = vec![0.0f64; nc];
    let mut s = vec![[0.0f64; 4]; nc];
    let mut sq = 0.0f64;
    let mut hit = 0usize;
    for (x, y, c) in cells {
        let (gx, gy) = (x + dx, y + dy);
        if gx < 0 || gy < 0 || gx >= gw || gy >= gh {
            continue;
        }
        if let Some(f) = feat[(gy * gw + gx) as usize] {
            n[*c] += 1.0;
            for k in 0..4 {
                s[*c][k] += f[k] as f64;
                sq += (f[k] * f[k]) as f64;
            }
            hit += (*c > 0) as usize;
        }
    }
    let nn: f64 = n.iter().sum();
    let need = (done as f64 * 0.35).clamp(8.0, 60.0);
    if (hit as f64) < need || n.iter().filter(|v| **v >= 2.0).count() < 2 {
        return None;
    }
    let mut tot = [0.0f64; 4];
    let mut between = 0.0;
    for c in 0..nc {
        if n[c] > 0.0 {
            for k in 0..4 {
                tot[k] += s[c][k];
                between += s[c][k] * s[c][k] / n[c];
            }
        }
    }
    let mean2: f64 = tot.iter().map(|t| t * t / nn).sum();
    let total = sq - mean2;
    let within = sq - between;
    if total < nn * 6.0 {
        return None; // 到处一个样，没法认
    }
    // 种类多、格子少时组内差异天然偏小，做自由度修正
    let k = n.iter().filter(|v| **v > 0.0).count() as f64;
    let adj = 1.0 - (within / (nn - k).max(1.0)) / (total / (nn - 1.0));
    Some(adj * (0.8 + 0.2 * (hit as f64 / done as f64).min(1.0)))
}

/// 两个位置的方向是不是差了 45° 以上
fn turned(a: &H3, b: &H3, mid: (f64, f64)) -> bool {
    let arm = |m: &H3, c: (f64, f64)| {
        let (p, q) = (m.at(c.0 - 0.5, c.1), m.at(c.0 + 0.5, c.1));
        (q.0 - p.0, q.1 - p.1)
    };
    // a 的原点随意，拿画面上同一点来比
    let p = b.at(mid.0, mid.1);
    let Some(c) = a.inv().map(|i| i.at(p.0, p.1)) else { return false };
    let (u, v) = (arm(a, c), arm(b, mid));
    (u.0 * v.1 - u.1 * v.0).atan2(u.0 * v.0 + u.1 * v.1).abs() > std::f64::consts::FRAC_PI_4
}

/// 在认出来的格子上，选离蓝图当前位置最近的整格（方向也取最接近的）
pub fn nearest(grid: &H3, h: &H3, mid: (f64, f64)) -> H3 {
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
