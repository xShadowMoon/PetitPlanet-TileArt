//! 雪地上看不见网格线时，靠鼠标那一格的绿框认格子。
use blueprint_core::geom::{Camera, FOCAL, H3};
use blueprint_core::img::Gray;
use blueprint_core::mark::{compare, lift, near, seek, Fits, Mark, Patch, Prior, INSET};
use blueprint_core::terrain::{moor, sight};
use blueprint_core::snap::{detect_any, detect_lines, from_marks, Edges, Snap, WORK_H};

const W: usize = 1280;
const H: usize = 720;
const GREEN: [f64; 3] = [112.0, 226.0, 118.0];
const RED: [f64; 3] = [235.0, 90.0, 80.0];

fn hash(x: i64, y: i64) -> f64 {
    let mut v = (x.wrapping_mul(374_761_393) ^ y.wrapping_mul(668_265_263)) as u64;
    v = (v ^ (v >> 13)).wrapping_mul(1_274_126_177);
    ((v ^ (v >> 16)) & 0xffff) as f64 / 65535.0
}
fn cloud(x: f64, y: f64) -> f64 {
    let (i, j) = (x.floor() as i64, y.floor() as i64);
    let s = |t: f64| t * t * (3.0 - 2.0 * t);
    let (u, v) = (s(x - x.floor()), s(y - y.floor()));
    let l = |a: f64, b: f64, t: f64| a + (b - a) * t;
    l(l(hash(i, j), hash(i + 1, j), u), l(hash(i, j + 1), hash(i + 1, j + 1), u), v)
}

/// 雪地上的一帧
#[derive(Clone, Copy)]
struct Shot {
    /// 方框和格线所在的那层地面
    cam: Camera,
    mouse: (f64, f64),
    /// 方框的颜色和有几格宽；None 就是没有方框
    mark: Option<([f64; 3], f64)>,
    /// 格线比雪亮几级
    line: f64,
}

/// 雪地：灰白一片，几级深浅的云影和噪点
fn draw(s: Shot) -> Vec<u8> {
    let inv = s.cam.h3(W as f64, H as f64).inv().unwrap();
    let m = inv.at(s.mouse.0, s.mouse.1);
    let n = s.mark.map_or(1.0, |k| k.1);
    let cell = (m.0.floor(), m.1.floor());
    let px = FOCAL * H as f64 / s.cam.dist;
    let mut out = vec![255u8; W * H * 4];
    for y in 0..H {
        for x in 0..W {
            let (u, v) = inv.at(x as f64, y as f64);
            let base = 226.0 + 14.0 * cloud(u / 3.0, v / 3.0) + 3.0 * cloud(u * 4.0, v * 4.0);
            let far = (u - cell.0 - 0.5).hypot(v - cell.1 - 0.5);
            let (dx, dy) = ((u - u.round()).abs() * px, (v - v.round()).abs() * px);
            let line = s.line * (1.2 - dx.min(dy)).clamp(0.0, 1.0) * (1.0 - (far - 1.5) / 3.2).clamp(0.0, 1.0);
            let mut c = [base - 6.0 + line, base + line, base + 6.0 + line];
            if let Some((rgb, _)) = s.mark {
                let (a, b) = ((u - cell.0) / n, (v - cell.1) / n);
                if a > 0.0 && a < 1.0 && b > 0.0 && b < 1.0 {
                    let q = |t: f64| (t - 0.5).abs() - 0.38 + INSET / n;
                    let d = q(a).max(0.0).hypot(q(b).max(0.0)) + q(a).max(q(b)).min(0.0) - 0.12;
                    let w = (1.6 - (d * px * n).abs()).clamp(0.0, 1.0) * 0.9;
                    let w = w + if d < 0.0 { 0.22 * (1.0 - w) } else { 0.0 };
                    for k in 0..3 {
                        c[k] += (rgb[k] - c[k]) * w;
                    }
                }
            }
            for k in 0..3 {
                out[(y * W + x) * 4 + k] = (c[k] + hash((x * 3 + k) as i64, y as i64) * 2.0).clamp(0.0, 255.0) as u8;
            }
        }
    }
    out
}

fn patch(px: &[u8], at: (f64, f64)) -> Patch {
    Patch::cut(px, W * 4, W, H, [0, 1, 2], 1.0, at).unwrap()
}
fn marks(px: &[u8], at: (f64, f64)) -> Vec<Mark> {
    seek(&patch(px, at), Prior::default())
}
fn snap(px: &[u8], at: (f64, f64)) -> Option<Snap> {
    let g = Gray::from_rgba(px, W, H, WORK_H).0;
    from_marks(&g, &Edges::new(&g), &marks(px, at), at)
}
/// 认出来的格子在 at 周围 r 格处差多少格
fn gap(s: &Camera, real: &Camera, at: (f64, f64), r: f64) -> f64 {
    let (a, b) = (real.h3(W as f64, H as f64), s.h3(W as f64, H as f64).inv().unwrap());
    let c = a.inv().unwrap().at(at.0, at.1);
    let c = (c.0.round(), c.1.round());
    [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (-1.0, 0.0), (0.0, -1.0)]
        .iter()
        .map(|d| {
            let p = a.at(c.0 + d.0 * r, c.1 + d.1 * r);
            let q = b.at(p.0, p.1);
            (q.0 - q.0.round()).hypot(q.1 - q.1.round())
        })
        .fold(0.0, f64::max)
}

fn views() -> Vec<(Camera, (f64, f64))> {
    [(88.0, 0.02, 31.0, (620.0, 300.0)), (55.0, 0.6, 24.0, (420.0, 360.0)), (40.0, -0.4, 33.0, (820.0, 330.0)), (62.0, 1.9, 20.0, (700.0, 420.0))]
        .iter()
        .map(|v: &(f64, f64, f64, (f64, f64))| (Camera { pitch: v.0.to_radians(), yaw: v.1, dist: v.2, tx: 3.37, ty: -5.21 }, v.3))
        .collect()
}

#[test]
fn box_is_enough_on_pure_snow() {
    for (cam, at) in views() {
        for rgb in [GREEN, RED] {
            let s = snap(&draw(Shot { cam, mouse: at, mark: Some((rgb, 1.0)), line: 0.0 }), at).expect("有方框却没认出来");
            assert!(gap(&s.cam, &cam, at, 1.0) < 0.02, "鼠标旁边差 {:.3} 格", gap(&s.cam, &cam, at, 1.0));
            assert!(gap(&s.cam, &cam, at, 4.0) < 0.12, "四格外差 {:.3} 格", gap(&s.cam, &cam, at, 4.0));
        }
    }
}

#[test]
fn faint_lines_beside_the_box_make_far_cells_right() {
    for (cam, at) in views() {
        let s = snap(&draw(Shot { cam, mouse: at, mark: Some((GREEN, 1.0)), line: 1.5 }), at).expect("没认出来");
        assert!(s.sure > 0.5, "旁边的线没用上：{:.2}", s.sure);
        assert!(gap(&s.cam, &cam, at, 6.0) < 0.05, "六格外差 {:.3} 格", gap(&s.cam, &cam, at, 6.0));
    }
}

#[test]
fn nothing_is_made_up_without_a_box() {
    let (cam, at) = views()[1];
    // 什么都没有；两格宽的大笔刷；都不能硬凑一个
    let px = draw(Shot { cam, mouse: at, mark: None, line: 0.0 });
    assert!(marks(&px, at).is_empty() && snap(&px, at).is_none());
    let g = Gray::from_rgba(&px, W, H, WORK_H).0;
    assert!(detect_any(&g, &Edges::new(&g), &[at, (640.0, 324.0), (384.0, 288.0)], None).is_none());
    let px = draw(Shot { cam, mouse: at, mark: Some((GREEN, 2.0)), line: 0.0 });
    assert!(!marks(&px, at).iter().any(|m| m.strong()), "两格宽的框被当成了一格");
}

#[test]
fn box_on_another_layer_is_told_apart() {
    for (cam, at) in views() {
        for up in [0, 1, -1] {
            let there = lift(&cam, up as f64);
            let px = draw(Shot { cam: there, mouse: at, mark: Some((GREEN, 1.0)), line: 0.0 });
            let m = marks(&px, at)[0];
            assert!(m.strong());
            let (w, h) = (W as f64, H as f64);
            let mid = m.cam.h3(w, h).at(0.5, 0.5);
            let f = compare(&m.cam, &cam, mid, w, h);
            match up {
                0 => {
                    assert!(matches!(f, Fits::Same(d) if d < 0.02), "{f:?}");
                    // 蓝图的俯角差两度，仍然是同一层
                    let tilt = Camera { pitch: cam.pitch - 0.035, ..cam };
                    assert!(matches!(compare(&m.cam, &tilt, mid, w, h), Fits::Same(_)));
                    let n = near(&patch(&px, at), &cam).expect("就在鼠标底下");
                    assert!(n.1.off(&cam, w, h) < 0.02);
                }
                _ => assert_eq!(f, Fits::Layer(up)),
            }
        }
    }
}

/// 改地形：蓝图贴在第 3 层，鼠标指着高高低低的地面，认得出是第几层、哪一格；换一层重新贴，蓝图还在原来的格子上
#[test]
fn reads_storeys_under_the_mouse() {
    let (w, h, base, off) = (W as f64, H as f64, 3, 0.5);
    let mut n = 0;
    for (pitch, yaw, dist) in [(55.0f64, 0.07, 27.7), (42.0, -0.5, 31.0), (66.0, 0.3, 24.0)] {
        // 地砖格子的真实位置；蓝图的地形格和它错开半格
        let cam = Camera { pitch: pitch.to_radians(), yaw, dist, tx: 83.37, ty: 71.79 };
        let real = cam.h3(w, h).mul(&H3::translate(-off, -off));
        // 跟镜头跟久了，蓝图偏了一点
        let hw = real.mul(&H3::translate(0.06, -0.05));
        for z in [-3, -1, 0, 1, 2, 4, 6] {
            let up = lift(&cam, z as f64);
            let at = (600.0, 330.0);
            let q = up.h3(w, h).inv().unwrap().at(at.0, at.1);
            let px = draw(Shot { cam: up, mouse: at, mark: Some((GREEN, 1.0)), line: 0.0 });
            // 存档说的层数差一两层（刚改过）也认得
            for want in [z, z - 1] {
                let s = sight(&patch(&px, at), &hw, off, base, want, false, w, h).unwrap_or_else(|| panic!("俯角 {pitch} 高 {z} 没认出来"));
                assert_eq!((s.level, s.cell, s.green), (base + z, (q.0.floor(), q.1.floor()), true), "俯角 {pitch} 高 {z}");
                n += 1;
            }
            // 只看到红框：不能放，底下可能不平
            let red = draw(Shot { cam: up, mouse: at, mark: Some((RED, 1.0)), line: 0.0 });
            assert!(sight(&patch(&red, at), &hw, off, base, z, false, w, h).is_none_or(|s| !s.green));
            // 在这层重新贴合：格子不变，知道换到了哪一层
            if up.dist < 18.5 {
                continue; // 镜头离得太近，从头找时不认这么大的框，拉远一点再贴
            }
            let m = seek(&patch(&px, at), Prior::default())[0];
            let (new, k) = moor(&m.cam, &hw, off, base, true, at, w, h);
            assert_eq!(k, Some(z), "俯角 {pitch} 高 {z}");
            let want = up.h3(w, h).mul(&H3::translate(-off, -off));
            let (a, b) = (new.inv().unwrap().at(at.0, at.1), want.inv().unwrap().at(at.0, at.1));
            assert!((a.0 - b.0).hypot(a.1 - b.1) < 0.05, "俯角 {pitch} 高 {z}：{a:?} {b:?}");
        }
    }
    println!("认了 {n} 次层数，全对");
}

/// 游戏画的格线：鼠标附近才有，越远越淡；整格线中间还有更淡的半格线
fn ruled(cam: Camera, at: (f64, f64)) -> Vec<u8> {
    let inv = cam.h3(W as f64, H as f64).inv().unwrap();
    let c = inv.at(at.0, at.1);
    let px = FOCAL * H as f64 / cam.dist;
    let mut out = vec![255u8; W * H * 4];
    for y in 0..H {
        for x in 0..W {
            let (u, v) = inv.at(x as f64, y as f64);
            let fade = (1.0 - ((u - c.0).hypot(v - c.1) - 2.5) / 3.0).clamp(0.0, 1.0);
            let line = |k: f64| {
                let d = |t: f64| (t * k - (t * k).round()).abs() / k * px;
                (1.3 - d(u).min(d(v))).clamp(0.0, 1.0)
            };
            let l = 14.0 * fade * line(1.0).max(0.35 * line(2.0));
            let base = 200.0 + 14.0 * cloud(u / 3.0, v / 3.0) + 3.0 * cloud(u * 4.0, v * 4.0);
            for k in 0..3 {
                out[(y * W + x) * 4 + k] = (base + [-40.0, 0.0, 30.0][k] + l + hash((x * 3 + k) as i64, y as i64) * 2.0).clamp(0.0, 255.0) as u8;
            }
        }
    }
    out
}

/// 地面挖低以后镜头离得更远（实测 36 以上）。不能把两格认成一格，拉近时也不能把半格认成一格
#[test]
fn far_and_near_grids_keep_their_size() {
    let at = (560.0, 320.0);
    let bad: Vec<String> = std::thread::scope(|sc| {
        let run: Vec<_> = [18.6, 20.5, 24.0, 30.0, 35.0, 36.4, 38.0, 40.5, 43.0]
            .into_iter()
            .map(|dist| {
                sc.spawn(move || {
                    let cam = Camera { pitch: 1.24, yaw: 0.03, dist, tx: 3.37, ty: -5.21 };
                    let g = Gray::from_rgba(&ruled(cam, at), W, H, WORK_H).0;
                    match detect_lines(&g, at, None) {
                        Some(s) if gap(&s.cam, &cam, at, 1.0) < 0.05 => None,
                        Some(s) => Some(format!("真实 {dist} 认成 {:.1}", s.cam.dist)),
                        None => Some(format!("真实 {dist} 没认出")),
                    }
                })
            })
            .collect();
        run.into_iter().filter_map(|h| h.join().unwrap()).collect()
    });
    assert!(bad.is_empty(), "{bad:?}");
    // 这么远也认得出方框
    for dist in [38.0, 41.0, 43.5] {
        let cam = Camera { pitch: 1.24, yaw: 0.03, dist, tx: 3.37, ty: -5.21 };
        let m = marks(&draw(Shot { cam, mouse: at, mark: Some((GREEN, 1.0)), line: 0.0 }), at);
        assert!(m.first().is_some_and(|m| m.strong() && (m.cam.dist / dist).ln().abs() < 0.03), "远近 {dist}：{:?}", m.first().map(|m| m.cam.dist));
    }
}
