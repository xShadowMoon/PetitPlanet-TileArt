//! 平面透视与游戏镜头模型。
//!
//! 《星布谷地》建造模式的镜头视野是固定的（由多张不同角度的实机截图反推，焦距约为画面高度的 2 倍），
//! 会变的只有俯角、转角、远近和位置。对齐与跟随都落在这个模型上，比自由拖四个角稳得多。

use serde::{Deserialize, Serialize};

/// 焦距 / 画面高度
pub const FOCAL: f64 = 1.98;

/// 3x3 单应矩阵（行优先）。约定：格子坐标 (列, 行) -> 画面像素。
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct H3(pub [f64; 9]);

impl H3 {
    pub const IDENTITY: H3 = H3([1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0]);

    pub fn translate(x: f64, y: f64) -> Self {
        H3([1.0, 0.0, x, 0.0, 1.0, y, 0.0, 0.0, 1.0])
    }
    pub fn scale(sx: f64, sy: f64) -> Self {
        H3([sx, 0.0, 0.0, 0.0, sy, 0.0, 0.0, 0.0, 1.0])
    }
    pub fn rotate(rad: f64) -> Self {
        let (s, c) = rad.sin_cos();
        H3([c, -s, 0.0, s, c, 0.0, 0.0, 0.0, 1.0])
    }
    pub fn around(cx: f64, cy: f64, m: &H3) -> Self {
        H3::translate(cx, cy).mul(m).mul(&H3::translate(-cx, -cy))
    }
    /// self * o（先做 o 再做 self）
    pub fn mul(&self, o: &H3) -> H3 {
        let (a, b) = (&self.0, &o.0);
        let mut r = [0.0; 9];
        for i in 0..3 {
            for j in 0..3 {
                r[i * 3 + j] = (0..3).map(|k| a[i * 3 + k] * b[k * 3 + j]).sum();
            }
        }
        H3(r).normalized()
    }
    pub fn normalized(&self) -> H3 {
        let n = self.0[8];
        if n.abs() < 1e-12 {
            return *self;
        }
        H3(self.0.map(|v| v / n))
    }
    pub fn inv(&self) -> Option<H3> {
        let m = &self.0;
        let c = [
            m[4] * m[8] - m[5] * m[7],
            m[2] * m[7] - m[1] * m[8],
            m[1] * m[5] - m[2] * m[4],
            m[5] * m[6] - m[3] * m[8],
            m[0] * m[8] - m[2] * m[6],
            m[2] * m[3] - m[0] * m[5],
            m[3] * m[7] - m[4] * m[6],
            m[1] * m[6] - m[0] * m[7],
            m[0] * m[4] - m[1] * m[3],
        ];
        let det = m[0] * c[0] + m[1] * c[3] + m[2] * c[6];
        if !det.is_finite() || det.abs() < 1e-12 {
            return None;
        }
        Some(H3(c.map(|v| v / det)))
    }
    #[inline]
    pub fn w(&self, x: f64, y: f64) -> f64 {
        self.0[6] * x + self.0[7] * y + self.0[8]
    }
    #[inline]
    pub fn at(&self, x: f64, y: f64) -> (f64, f64) {
        let m = &self.0;
        let w = self.w(x, y);
        let w = if w.abs() < 1e-9 { 1e-9 } else { w };
        ((m[0] * x + m[1] * y + m[2]) / w, (m[3] * x + m[4] * y + m[5]) / w)
    }
    /// 最小二乘拟合（≥4 对点），内部做坐标归一化
    pub fn fit(src: &[(f64, f64)], dst: &[(f64, f64)]) -> Option<H3> {
        let n = src.len();
        if n < 4 || dst.len() != n {
            return None;
        }
        let norm = |p: &[(f64, f64)]| {
            let k = p.len() as f64;
            let cx = p.iter().map(|a| a.0).sum::<f64>() / k;
            let cy = p.iter().map(|a| a.1).sum::<f64>() / k;
            let d = p.iter().map(|a| (a.0 - cx).hypot(a.1 - cy)).sum::<f64>() / k;
            let s = if d > 1e-9 { 1.414 / d } else { 1.0 };
            H3([s, 0.0, -s * cx, 0.0, s, -s * cy, 0.0, 0.0, 1.0])
        };
        let (ts, td) = (norm(src), norm(dst));
        let mut a = [[0.0f64; 9]; 8];
        for i in 0..n {
            let (x, y) = ts.at(src[i].0, src[i].1);
            let (u, v) = td.at(dst[i].0, dst[i].1);
            for (row, t) in [
                ([x, y, 1.0, 0.0, 0.0, 0.0, -u * x, -u * y], u),
                ([0.0, 0.0, 0.0, x, y, 1.0, -v * x, -v * y], v),
            ] {
                for r in 0..8 {
                    for c in 0..8 {
                        a[r][c] += row[r] * row[c];
                    }
                    a[r][8] += row[r] * t;
                }
            }
        }
        let s = solve8(&mut a)?;
        let h = H3([s[0], s[1], s[2], s[3], s[4], s[5], s[6], s[7], 1.0]);
        let r = td.inv()?.mul(&h).mul(&ts);
        r.0.iter().all(|v| v.is_finite()).then_some(r)
    }
}

fn solve8(a: &mut [[f64; 9]; 8]) -> Option<[f64; 8]> {
    for c in 0..8 {
        let p = (c..8).max_by(|&i, &j| a[i][c].abs().total_cmp(&a[j][c].abs()))?;
        if a[p][c].abs() < 1e-11 {
            return None;
        }
        a.swap(c, p);
        for r in 0..8 {
            if r != c {
                let f = a[r][c] / a[c][c];
                for k in c..9 {
                    a[r][k] -= f * a[c][k];
                }
            }
        }
    }
    let mut o = [0.0; 8];
    for i in 0..8 {
        o[i] = a[i][8] / a[i][i];
    }
    Some(o)
}

/// 游戏镜头：俯角 pitch（90°=正上方）、转角 yaw、距离 dist（单位：格）、画面中心对着的格子坐标。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Camera {
    pub pitch: f64,
    pub yaw: f64,
    pub dist: f64,
    pub tx: f64,
    pub ty: f64,
}

/// 屏幕比 16:9 窄（16:10 的笔记本）时，不知道游戏是上下多露一点还是左右少露一点。
/// 上下多露的话，一格占画面高度的比例小一些，算出来的镜头就更远：最远能到多少要跟着放宽这么多倍
pub fn slack(w: f64, h: f64) -> f64 {
    (16.0 / 9.0 * h / w).clamp(1.0, 1.4)
}

impl Camera {
    pub fn h3(&self, w: f64, h: f64) -> H3 {
        let f = FOCAL * h;
        let (cx, cy) = (w * 0.5, h * 0.5);
        let (s, c) = self.yaw.sin_cos();
        let (sp, cp) = self.pitch.sin_cos();
        // xr = c*X - s*Y + ex ; yr = s*X + c*Y + ey ; z = dist - yr*cp
        let ex = -c * self.tx + s * self.ty;
        let ey = -s * self.tx - c * self.ty;
        let z = [-s * cp, -c * cp, self.dist - ey * cp];
        let xr = [c, -s, ex];
        let yr = [s, c, ey];
        let mut m = [0.0; 9];
        for i in 0..3 {
            m[i] = cx * z[i] + f * xr[i];
            m[3 + i] = cy * z[i] + f * sp * yr[i];
            m[6 + i] = z[i];
        }
        H3(m).normalized()
    }

    /// 由任意单应矩阵找最接近的真实镜头，返回 (镜头, 均方根误差像素)
    pub fn from_h3(hm: &H3, w: f64, h: f64) -> Option<(Camera, f64)> {
        let inv = hm.inv()?;
        // 画面中部的一圈点作为拟合目标
        let mut g = Vec::new();
        let mut q = Vec::new();
        for iy in 0..5 {
            for ix in 0..5 {
                let p = (w * (0.2 + 0.15 * ix as f64), h * (0.2 + 0.125 * iy as f64));
                g.push(inv.at(p.0, p.1));
                q.push(p);
            }
        }
        let c = inv.at(w * 0.5, h * 0.5);
        let a = hm.at(c.0 + 0.5, c.1);
        let b = hm.at(c.0 - 0.5, c.1);
        let cell = (a.0 - b.0).hypot(a.1 - b.1).max(1e-3);
        let yaw0 = (a.1 - b.1).atan2(a.0 - b.0);
        let mut best: Option<(Camera, f64)> = None;
        for p0 in [50.0f64, 75.0] {
            let mut x = [p0.to_radians(), yaw0, FOCAL * h / cell, c.0, c.1];
            let res = |x: &[f64; 5]| -> f64 {
                let m = Camera::from_arr(x).h3(w, h);
                g.iter()
                    .zip(&q)
                    .map(|(a, b)| {
                        let p = m.at(a.0, a.1);
                        (p.0 - b.0).powi(2) + (p.1 - b.1).powi(2)
                    })
                    .sum::<f64>()
            };
            let mut e = res(&x);
            let mut lam = 1e-2;
            for _ in 0..60 {
                let m0 = Camera::from_arr(&x).h3(w, h);
                let mut ata = [[0.0f64; 5]; 5];
                let mut atb = [0.0f64; 5];
                let step = [1e-5, 1e-5, 1e-4, 1e-4, 1e-4];
                let ms: Vec<H3> = (0..5)
                    .map(|i| {
                        let mut y = x;
                        y[i] += step[i];
                        Camera::from_arr(&y).h3(w, h)
                    })
                    .collect();
                for (a, b) in g.iter().zip(&q) {
                    let p = m0.at(a.0, a.1);
                    let r = [p.0 - b.0, p.1 - b.1];
                    let mut j = [[0.0; 5]; 2];
                    for i in 0..5 {
                        let k = ms[i].at(a.0, a.1);
                        j[0][i] = (k.0 - p.0) / step[i];
                        j[1][i] = (k.1 - p.1) / step[i];
                    }
                    for d in 0..2 {
                        for i in 0..5 {
                            for l in 0..5 {
                                ata[i][l] += j[d][i] * j[d][l];
                            }
                            atb[i] -= j[d][i] * r[d];
                        }
                    }
                }
                for i in 0..5 {
                    ata[i][i] *= 1.0 + lam;
                    ata[i][i] += 1e-12;
                }
                let Some(s) = solve5(ata, atb) else { break };
                let mut y = x;
                for i in 0..5 {
                    y[i] += s[i];
                }
                y[0] = y[0].clamp(0.45, 1.5707);
                y[2] = y[2].max(1.0);
                let e2 = res(&y);
                if e2 < e {
                    let done = e - e2 < 1e-9 * e.max(1e-9);
                    x = y;
                    e = e2;
                    lam *= 0.4;
                    if done {
                        break;
                    }
                } else {
                    lam *= 4.0;
                    if lam > 1e8 {
                        break;
                    }
                }
            }
            let rms = (e / g.len() as f64).sqrt();
            if best.map_or(true, |b| rms < b.1) {
                best = Some((Camera::from_arr(&x), rms));
            }
        }
        best
    }

    pub fn from_arr(x: &[f64; 5]) -> Camera {
        Camera { pitch: x[0], yaw: x[1], dist: x[2], tx: x[3], ty: x[4] }
    }
    pub fn arr(&self) -> [f64; 5] {
        [self.pitch, self.yaw, self.dist, self.tx, self.ty]
    }
    /// 在当前画面中心保持不动的前提下，微调 3D 俯角（度），解决近处对齐、远处越偏越多的问题
    pub fn tilt(hm: &H3, w: f64, h: f64, d_pitch_deg: f64) -> Option<H3> {
        let (mut cam, _) = Camera::from_h3(hm, w, h)?;
        cam.pitch = (cam.pitch + d_pitch_deg.to_radians()).clamp(0.45, 1.5707);
        Some(cam.h3(w, h))
    }
}

pub(crate) fn solve5(mut a: [[f64; 5]; 5], mut b: [f64; 5]) -> Option<[f64; 5]> {
    for c in 0..5 {
        let p = (c..5).max_by(|&i, &j| a[i][c].abs().total_cmp(&a[j][c].abs()))?;
        if a[p][c].abs() < 1e-14 {
            return None;
        }
        a.swap(c, p);
        b.swap(c, p);
        for r in 0..5 {
            if r != c {
                let f = a[r][c] / a[c][c];
                for k in c..5 {
                    a[r][k] -= f * a[c][k];
                }
                b[r] -= f * b[c];
            }
        }
    }
    let mut o = [0.0; 5];
    for i in 0..5 {
        o[i] = b[i] / a[i][i];
    }
    Some(o)
}

/// 屏幕上不属于地面的区域：游戏按钮、家具栏等（按实机界面比例）
pub fn is_hud(x: f64, y: f64, w: f64, h: f64) -> bool {
    let (u, v) = (x / w, y / h);
    // 图标大小随高度变化，用离左右边的距离 / 高度来判断
    let left = x / h;
    let right = (w - x) / h;
    if !(0.0..1.0).contains(&u) || !(0.0..1.0).contains(&v) {
        return true;
    }
    v > 0.745
        || (v < 0.145 && left < 0.54)
        || (v < 0.10 && right < 0.52)
        || (v < 0.22 && right < 0.19)
        || (right < 0.13 && v > 0.32 && v < 0.60)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fit_and_inverse_roundtrip() {
        let h = Camera { pitch: 1.0, yaw: 0.2, dist: 31.0, tx: 4.0, ty: 7.0 }.h3(2560.0, 1440.0);
        let g: Vec<_> = (0..12).map(|i| ((i % 4) as f64 * 3.0, (i / 4) as f64 * 4.0)).collect();
        let q: Vec<_> = g.iter().map(|p| h.at(p.0, p.1)).collect();
        let f = H3::fit(&g, &q).unwrap();
        let i = f.inv().unwrap();
        for p in &g {
            let s = f.at(p.0, p.1);
            let t = h.at(p.0, p.1);
            assert!((s.0 - t.0).abs() < 1e-6 && (s.1 - t.1).abs() < 1e-6);
            let b = i.at(s.0, s.1);
            assert!((b.0 - p.0).abs() < 1e-6 && (b.1 - p.1).abs() < 1e-6);
        }
    }

    #[test]
    fn camera_recovers_from_matrix() {
        for (p, y, d) in [(0.75, 0.3, 28.0), (1.37, 0.0, 33.0), (0.95, -0.6, 45.0)] {
            let c = Camera { pitch: p, yaw: y, dist: d, tx: 11.0, ty: 14.0 };
            let (r, e) = Camera::from_h3(&c.h3(2048.0, 1152.0), 2048.0, 1152.0).unwrap();
            assert!(e < 0.05, "rms {e}");
            assert!((r.pitch - p).abs() < 1e-3 && (r.yaw - y).abs() < 1e-3 && (r.dist - d).abs() < 0.05);
        }
    }

    #[test]
    fn rotate_around_and_tilt_work() {
        let m = H3::around(5.0, 5.0, &H3::rotate(45.0f64.to_radians()));
        let (cx, cy) = m.at(5.0, 5.0);
        assert!((cx - 5.0).abs() < 1e-9 && (cy - 5.0).abs() < 1e-9);
        let (px, py) = m.at(6.0, 5.0);
        assert!((px - (5.0 + std::f64::consts::FRAC_1_SQRT_2)).abs() < 1e-9);
        assert!((py - (5.0 + std::f64::consts::FRAC_1_SQRT_2)).abs() < 1e-9);

        let cam = Camera { pitch: 55.0f64.to_radians(), yaw: 0.2, dist: 34.0, tx: 10.0, ty: 10.0 };
        let h = cam.h3(1920.0, 1080.0);
        let tilted = Camera::tilt(&h, 1920.0, 1080.0, -5.0).unwrap();
        let (got, _) = Camera::from_h3(&tilted, 1920.0, 1080.0).unwrap();
        assert!((got.pitch.to_degrees() - 50.0).abs() < 0.2, "pitch={}", got.pitch.to_degrees());
    }
}
