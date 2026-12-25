//! 越铺越准：鼠标每停到一格，游戏画的方框就正好说明那一格在哪。
//!
//! 一开始只凭一个方框、几格淡线贴上去，远处会差一点；跟镜头跟久了，也会慢慢积下一点偏差。
//! 把最近量过的格点都记下来，镜头的 5 个量一起修准，铺几格就好了。

use crate::geom::{solve5, Camera, FOCAL, H3};

type P2 = (f64, f64);

/// 方框的四个角量得有多准（格）
const CORNER: f64 = 0.014;
/// 镜头每走 1 格，以前量的格点就多这么多不确定（方差，格²）
const DRIFT: f64 = 9e-5;
/// 最多记住几处
const KEEP: usize = 20;

/// 一个格点：真正是哪个格点、落在现在这张蓝图的哪里（都用蓝图的格子坐标），量得有多准（格）
#[derive(Debug, Clone, Copy)]
pub struct Pin {
    to: P2,
    at: P2,
    sd: f64,
}

/// 在哪量的。同一处再量，就换掉旧的
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Spot {
    /// 刚贴上时的底子
    Base,
    /// 看整个画面
    Wide,
    /// 鼠标停在这一格
    Cell(i64, i64),
}

struct Look {
    spot: Spot,
    way: f64,
    pins: Vec<Pin>,
}

/// 凭什么量的，决定信它几分：看清的地方差多少格，每远一格再加多少
#[derive(Debug, Clone, Copy)]
pub struct Trust(pub f64, pub f64);

impl Trust {
    /// 方框旁边的线都对上了
    pub const LINES: Trust = Trust(0.025, 0.006);
    /// 整个画面的砖缝
    pub const WIDE: Trust = Trust(0.05, 0.01);
    /// 只有一个方框
    pub const MARK: Trust = Trust(0.05, 0.022);
}

#[derive(Default)]
pub struct Pins {
    list: Vec<Look>,
    /// 镜头一共走了多远（格）
    way: f64,
}

fn ring(c: P2, r: f64) -> impl Iterator<Item = P2> {
    let c = (c.0.round(), c.1.round());
    [(1.0, 0.0), (1.0, 1.0), (0.0, 1.0), (-1.0, 1.0), (-1.0, 0.0), (-1.0, -1.0), (0.0, -1.0), (1.0, -1.0)].into_iter().map(move |d| (c.0 + d.0 * r, c.1 + d.1 * r))
}

/// 量出来的镜头 cam（用蓝图的格子坐标），在 c 周围各取一圈格点。h 是蓝图现在的位置（蓝图格子 -> 画面）
pub fn around(h: &H3, cam: &Camera, c: P2, radii: &[f64], t: Trust, w: f64, hh: f64) -> Vec<Pin> {
    let (Some(i), m) = (h.inv(), cam.h3(w, hh)) else { return Vec::new() };
    let put = |r: f64| {
        ring(c, r).filter(move |q| m.w(q.0, q.1) > 0.05).map(move |q| {
            let p = m.at(q.0, q.1);
            Pin { to: q, at: i.at(p.0, p.1), sd: t.0 + t.1 * r }
        })
    };
    radii.iter().flat_map(|r| put(*r)).collect()
}

/// 鼠标那一格的方框：四个角。cam 以这一格的左上角为原点
pub fn corners(h: &H3, cam: &Camera, cell: P2, w: f64, hh: f64) -> Vec<Pin> {
    let Some(i) = h.inv() else { return Vec::new() };
    let m = cam.h3(w, hh);
    [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)]
        .map(|q| {
            let p = m.at(q.0, q.1);
            Pin { to: (cell.0 + q.0, cell.1 + q.1), at: i.at(p.0, p.1), sd: CORNER }
        })
        .to_vec()
}

impl Pins {
    pub fn clear(&mut self) {
        *self = Pins::default();
    }
    /// 这一格最近量过没有（镜头走远了就不算）
    pub fn has(&self, cell: (i64, i64)) -> bool {
        self.list.iter().any(|l| l.spot == Spot::Cell(cell.0, cell.1) && self.way - l.way < 1.0)
    }
    /// 刚贴上格子：c 是看得最清楚的那个地方（格）
    pub fn start(&mut self, c: P2, t: Trust) {
        self.list.clear();
        let pins = [4.0, 10.0].into_iter().flat_map(|r| ring(c, r).map(move |p| Pin { to: p, at: p, sd: t.0 + t.1 * r })).collect();
        self.list.push(Look { spot: Spot::Base, way: self.way, pins });
    }
    pub fn add(&mut self, spot: Spot, pins: Vec<Pin>) {
        self.list.retain(|l| l.spot != spot);
        if self.list.len() >= KEEP {
            // 最早量的先丢，底子留着
            let k = self.list.iter().position(|l| l.spot != Spot::Base).unwrap_or(0);
            self.list.remove(k);
        }
        self.list.push(Look { spot, way: self.way, pins });
    }
    /// 镜头又走了多远（格）
    pub fn went(&mut self, d: f64) {
        self.way += d;
    }
    /// 蓝图自己挪了、转了（位置右乘 m）：格点换成新的格子坐标
    pub fn shift(&mut self, m: &H3) {
        let Some(i) = m.inv() else { return self.clear() };
        for l in &mut self.list {
            if let Spot::Cell(x, y) = l.spot {
                let q = i.at(x as f64 + 0.5, y as f64 + 0.5);
                l.spot = Spot::Cell(q.0.floor() as i64, q.1.floor() as i64);
            }
            for p in &mut l.pins {
                p.to = i.at(p.to.0, p.to.1);
                p.at = i.at(p.at.0, p.at.1);
            }
        }
    }
    /// 蓝图的位置修正了（位置右乘 m）：真正的格点不变，落在蓝图上的地方变了
    pub fn fixed(&mut self, m: &H3) {
        let Some(i) = m.inv() else { return self.clear() };
        for p in self.list.iter_mut().flat_map(|l| &mut l.pins) {
            p.at = i.at(p.at.0, p.at.1);
        }
    }
    /// 按记住的格点把蓝图的位置修准。返回 (位置要右乘的修正, eye 周围 6 格内最多挪多少格)
    pub fn solve(&self, h: &H3, eye: P2, w: f64, hh: f64) -> Option<(H3, f64)> {
        let (cam, rms) = Camera::from_h3(h, w, hh)?;
        if rms > 1.0 || self.list.iter().all(|l| l.spot == Spot::Base) {
            return None;
        }
        let px = FOCAL * hh / cam.dist;
        let pts: Vec<(P2, P2, f64)> = self
            .list
            .iter()
            .flat_map(|l| {
                let more = DRIFT * (self.way - l.way);
                l.pins.iter().map(move |p| (p.to, h.at(p.at.0, p.at.1), (p.sd * p.sd + more).sqrt() * px))
            })
            .collect();
        let mut x = cam.arr();
        // 一开始都听；对得差不多了，差得离谱的（量错了、量过以后跟偏了）就少听
        for soft in [30.0f64, 12.0, 6.0, 4.0, 3.0, 3.0, 3.0, 3.0] {
            let now = Camera::from_arr(&x).h3(w, hh);
            let unit = [0.01, 0.01, 0.1, 0.05, 0.05];
            let step: Vec<H3> = (0..5)
                .map(|i| {
                    let mut y = x;
                    y[i] += unit[i];
                    Camera::from_arr(&y).h3(w, hh)
                })
                .collect();
            let (mut at, mut bt) = ([[0.0; 5]; 5], [0.0; 5]);
            for (to, s, sd) in &pts {
                let p = now.at(to.0, to.1);
                let r = (s.0 - p.0, s.1 - p.1);
                let wt = 1.0 / (sd * sd) / (1.0 + (r.0 * r.0 + r.1 * r.1) / (soft * sd).powi(2));
                let j: Vec<P2> = step
                    .iter()
                    .map(|k| {
                        let q = k.at(to.0, to.1);
                        (q.0 - p.0, q.1 - p.1)
                    })
                    .collect();
                for u in 0..5 {
                    bt[u] += wt * (j[u].0 * r.0 + j[u].1 * r.1);
                    for v in 0..5 {
                        at[u][v] += wt * (j[u].0 * j[v].0 + j[u].1 * j[v].1);
                    }
                }
            }
            for (u, row) in at.iter_mut().enumerate() {
                row[u] += 1e-9 + row[u] * 1e-9;
            }
            let d = solve5(at, bt)?;
            let k = (20.0 / d.iter().fold(0.0f64, |m, v| m.max(v.abs()))).min(1.0);
            for i in 0..5 {
                x[i] += d[i] * k * unit[i];
            }
            x[0] = x[0].clamp(0.5, 1.5707);
        }
        let m = h.inv()?.mul(&Camera::from_arr(&x).h3(w, hh)).normalized();
        let far = [0.0, 3.0, 6.0].into_iter().flat_map(|r| ring(eye, r)).map(|p| {
            let q = m.at(p.0, p.1);
            (q.0 - p.0).hypot(q.1 - p.1)
        });
        let d = far.fold(0.0, f64::max);
        d.is_finite().then_some((m, d))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const W: f64 = 1280.0;
    const H: f64 = 720.0;

    fn real() -> Camera {
        Camera { pitch: 0.98, yaw: 0.21, dist: 29.0, tx: 3.3, ty: -1.7 }
    }
    /// 看真镜头里的某一格，带一点量的误差
    fn see(cell: (i64, i64), n: f64) -> Camera {
        let c = real();
        Camera { tx: c.tx - cell.0 as f64 + 0.006 * n, ty: c.ty - cell.1 as f64 - 0.005 * n, ..c }
    }
    fn gap(h: &H3, p: P2) -> f64 {
        let s = real().h3(W, H).at(p.0, p.1);
        let q = h.inv().unwrap().at(s.0, s.1);
        (q.0 - p.0).hypot(q.1 - p.1)
    }
    fn look(p: &mut Pins, h: &H3, c: (i64, i64), cam: &Camera) {
        p.add(Spot::Cell(c.0, c.1), corners(h, cam, (c.0 as f64, c.1 as f64), W, H));
    }

    #[test]
    fn a_few_cells_make_the_far_side_right() {
        // 只凭一个方框贴上：近处准，远处差得多
        let mut h = Camera { pitch: 0.94, yaw: 0.225, dist: 29.2, tx: 3.28, ty: -1.71 }.h3(W, H);
        assert!(gap(&h, (-7.0, 5.0)) > 0.15);
        let mut p = Pins::default();
        p.start((3.0, -2.0), Trust::MARK);
        for (k, c) in [(3, -2), (0, 0), (-4, 2), (6, 1), (1, 5), (-6, -3)].into_iter().enumerate() {
            look(&mut p, &h, c, &see(c, if k % 2 == 0 { 1.0 } else { -1.0 }));
            let (m, _) = p.solve(&h, (c.0 as f64, c.1 as f64), W, H).unwrap();
            h = h.mul(&m);
            p.fixed(&m);
        }
        for q in [(-7.0, 5.0), (8.0, -4.0), (0.0, 0.0), (5.0, 6.0)] {
            assert!(gap(&h, q) < 0.04, "{q:?} 差 {:.3}", gap(&h, q));
        }
    }

    #[test]
    fn follows_the_blueprint_when_it_is_moved() {
        let mut h = Camera { yaw: 0.23, ..real() }.h3(W, H);
        let mut p = Pins::default();
        p.start((3.0, -2.0), Trust::MARK);
        for c in [(3, -2), (-4, 2), (6, 1)] {
            look(&mut p, &h, c, &see(c, 0.0));
        }
        // 蓝图挪 5 格、转 90°，量过的格点跟着换坐标
        let t = H3::translate(5.0, -2.0).mul(&crate::locate::turn(1));
        h = h.mul(&t);
        p.shift(&t);
        let q = t.inv().unwrap().at(6.5, 1.5);
        assert!(p.has((q.0.floor() as i64, q.1.floor() as i64)));
        let (m, _) = p.solve(&h, (0.0, 0.0), W, H).unwrap();
        let (good, new) = (real().h3(W, H).mul(&t), h.mul(&m));
        for q in [(0.0, 0.0), (6.0, 3.0), (-3.0, 7.0)] {
            let (a, b) = (good.at(q.0, q.1), new.at(q.0, q.1));
            assert!((a.0 - b.0).hypot(a.1 - b.1) < 1.5, "{a:?} {b:?}");
        }
    }

    #[test]
    fn one_wrong_look_does_not_pull_it_away() {
        let h = real().h3(W, H);
        let mut p = Pins::default();
        p.start((3.0, -2.0), Trust::LINES);
        for c in [(3, -2), (0, 0), (-4, 2)] {
            look(&mut p, &h, c, &see(c, 0.0));
        }
        let mut bad = see((2, 2), 0.0);
        bad.tx += 0.28;
        look(&mut p, &h, (2, 2), &bad);
        let (m, _) = p.solve(&h, (0.0, 0.0), W, H).unwrap();
        assert!(gap(&h.mul(&m), (0.0, 0.0)) < 0.04, "{}", gap(&h.mul(&m), (0.0, 0.0)));
    }

    #[test]
    fn old_looks_count_less_after_the_camera_travels() {
        // 量过一格以后镜头走了很远、跟偏了 0.2 格：新量的说了算
        let h = Camera { tx: real().tx + 0.2, ..real() }.h3(W, H);
        let mut p = Pins::default();
        p.start((3.0, -2.0), Trust::LINES);
        p.went(60.0);
        for c in [(3, -2), (0, 0)] {
            look(&mut p, &h, c, &see(c, 0.0));
        }
        let (m, d) = p.solve(&h, (0.0, 0.0), W, H).unwrap();
        assert!(d > 0.15 && gap(&h.mul(&m), (0.0, 0.0)) < 0.03, "{d} {}", gap(&h.mul(&m), (0.0, 0.0)));
    }
}
