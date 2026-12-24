//! 用合成画面把整条流程走一遍：认格子 → 判对错 → 找回上次位置 → 跟镜头。
use blueprint_core::geom::{Camera, H3};
use blueprint_core::img::Gray;
use blueprint_core::locate::{locate, turn};
use blueprint_core::snap::{detect_any, Edges, WORK_H};
use blueprint_core::track::{Follow, Frame, Tracker};
use blueprint_core::verify::{Checker, Light, Memory, CORRECT, EMPTY, WRONG};
use blueprint_core::{Blueprint, PaletteItem};

const W: usize = 1280;
const H: usize = 720;

fn noise(x: i64, y: i64) -> f64 {
    let mut v = (x.wrapping_mul(374_761_393) ^ y.wrapping_mul(668_265_263)) as u64;
    v = (v ^ (v >> 13)).wrapping_mul(1_274_126_177);
    ((v ^ (v >> 16)) & 255) as f64 / 255.0
}

/// 每种砖一个底色加不同花纹
fn tile(k: usize, u: f64, v: f64) -> [f64; 3] {
    let base: [f64; 3] = [[205.0, 150.0, 70.0], [70.0, 110.0, 175.0], [120.0, 118.0, 122.0], [185.0, 80.0, 70.0]][k];
    let edge = u.min(v).min(1.0 - u).min(1.0 - v);
    let f = match k {
        0 | 1 if (u - 0.5).hypot(v - 0.5) < 0.28 => return [222.0, 220.0, 212.0],
        2 if (0.12..0.18).contains(&edge) => 1.5,
        3 if ((u * 4.0) as i32 + (v * 4.0) as i32) % 2 == 0 => 1.22,
        _ => 1.0,
    };
    let f = if edge < 0.05 { f * 0.72 } else { f };
    base.map(|c| (c * f).min(255.0))
}

fn item(k: usize) -> PaletteItem {
    let mut px = Vec::new();
    for y in 0..16 {
        for x in 0..16 {
            px.extend(tile(k, (x as f64 + 0.5) / 16.0, (y as f64 + 0.5) / 16.0).map(|v| v as u8));
        }
    }
    let m = |c: usize| (px.iter().skip(c).step_by(3).map(|v| *v as u32).sum::<u32>() / 256) as u8;
    PaletteItem { id: format!("t{k}"), code: format!("{k}"), name: format!("砖{k}"), rgb: [m(0), m(1), m(2)], kind: "road".into(), count: 0, px, tex: String::new() }
}

fn blueprint() -> Blueprint {
    let (w, h) = (14, 9);
    let cells = (0..w * h)
        .map(|i| {
            let (x, y) = (i % w, i / w);
            if (x * 7 + y * 5) % 11 == 0 { -1 } else { ((x / 2 * 3 + y * y + x * y / 3) % 4) as i32 }
        })
        .collect();
    Blueprint { v: 1, w, h, ground_rgb: [120, 170, 80], palette: (0..4).map(item).collect(), cells, stamps: None, others: vec![] }
}

/// 游戏里铺在地上的颜色和图标不一样，按实机量出的关系换算
fn in_game(c: [f64; 3]) -> [f64; 3] {
    let k = [(0.957, 0.207), (1.055, 0.201), (1.314, 0.004)];
    [0, 1, 2].map(|i| 255.0 * (((c[i] / 255.0).powf(2.2) * k[i].0 + k[i].1) * 0.7).min(1.0).powf(1.0 / 2.2))
}

/// 画一帧：草地带细碎斑点和白色网格线，laid 决定每格实际铺了什么
fn render(cam: &H3, laid: &dyn Fn(i64, i64) -> i32) -> Vec<u8> {
    let inv = cam.inv().unwrap();
    let mut out = vec![255u8; W * H * 4];
    for y in 0..H {
        for x in 0..W {
            let mut c = [0.0; 3];
            for (dx, dy) in [(0.25, 0.25), (0.75, 0.75)] {
                let (gx, gy) = inv.at(x as f64 + dx, y as f64 + dy);
                let (cx, cy) = (gx.floor(), gy.floor());
                let (u, v) = (gx - cx, gy - cy);
                let k = laid(cx as i64, cy as i64);
                let s = if k >= 0 {
                    in_game(tile(k as usize, u, v))
                } else {
                    let n = 0.86 + 0.28 * noise((gx * 9.0).floor() as i64, (gy * 9.0).floor() as i64);
                    let line = if u.min(v).min(1.0 - u).min(1.0 - v) < 0.025 { 45.0 } else { 0.0 };
                    [130.0 * n + line, 156.0 * n + line, 57.0 * n + line]
                };
                for i in 0..3 {
                    c[i] += s[i] * 0.5;
                }
            }
            for i in 0..3 {
                out[(y * W + x) * 4 + i] = c[i].clamp(0.0, 255.0) as u8;
            }
        }
    }
    out
}

fn cam() -> Camera {
    Camera { pitch: 62f64.to_radians(), yaw: 0.05, dist: 24.0, tx: 7.0, ty: 4.6 }
}

#[test]
fn finds_errors_and_only_errors() {
    let bp = blueprint();
    let h = cam().h3(W as f64, H as f64);
    let at = |x: i64, y: i64| if x >= 0 && y >= 0 && x < bp.w as i64 && y < bp.h as i64 { bp.cells[y as usize * bp.w + x as usize] } else { -1 };
    // 前 6 排铺了，其中三格铺错，后面还没铺
    let bad = [(3i64, 2i64), (8, 3), (10, 4)];
    let laid = |x: i64, y: i64| {
        let t = at(x, y);
        if y >= 6 || t < 0 { -1 } else if bad.contains(&(x, y)) { (t + 1) % 4 } else { t }
    };
    let img = render(&h, &laid);
    let ck = Checker::new(&bp);
    let (mut light, mut mem) = (Light::default(), Memory::default());
    for _ in 0..5 {
        let mut r = ck.check(&bp, &h, &img, W, H, 0, bp.h, &mut light, 1.0);
        mem.merge(&mut r, &bp);
    }
    for y in 0..bp.h {
        for x in 0..bp.w {
            let (t, s) = (at(x as i64, y as i64), mem.status[y * bp.w + x]);
            let q = h.at(x as f64 + 0.5, y as f64 + 0.5);
            if t < 0 || blueprint_core::geom::is_hud(q.0, q.1, W as f64, H as f64) {
                continue;
            }
            let want = if y >= 6 { EMPTY } else if bad.contains(&(x as i64, y as i64)) { WRONG } else { CORRECT };
            assert_eq!(s, want, "第 {} 排第 {} 格", y + 1, x + 1);
        }
    }
}

#[test]
fn grid_and_old_position_are_found_again() {
    let bp = blueprint();
    let h = cam().h3(W as f64, H as f64);
    let laid = |x: i64, y: i64| if x >= 0 && y >= 0 && x < bp.w as i64 && y < bp.h as i64 { bp.cells[y as usize * bp.w + x as usize] } else { -1 };
    let img = render(&h, &laid);
    let (g, s) = Gray::from_rgba(&img, W, H, WORK_H);
    assert_eq!(s, 1.0);
    let snap = detect_any(&g, &Edges::new(&g), &[(640.0, 330.0), (400.0, 300.0)], None).expect("应能认出格子");
    let grid = snap.cam.h3(W as f64, H as f64);
    // 认出来的格子线要压在真的格子线上
    for (x, y) in [(3.0, 2.0), (7.0, 4.0), (11.0, 6.0)] {
        let p = h.at(x, y);
        let c = grid.inv().unwrap().at(p.0, p.1);
        assert!((c.0 - c.0.round()).abs() < 0.06 && (c.1 - c.1.round()).abs() < 0.06, "格子偏了 {c:?}");
    }
    let status: Vec<u8> = bp.cells.iter().map(|c| if *c >= 0 { CORRECT } else { EMPTY }).collect();
    let (m, _) = locate(&bp, &status, &grid, &img, W, H).expect("应能认出上次铺的位置");
    let back = grid.mul(&m);
    for (x, y) in [(0.0, 0.0), (14.0, 0.0), (7.0, 9.0)] {
        let (a, b) = (h.at(x, y), back.at(x, y));
        assert!((a.0 - b.0).hypot(a.1 - b.1) < 4.0, "位置没找对 {a:?} {b:?}");
    }
}

#[test]
fn follows_camera_and_reports_lost() {
    let bp = blueprint();
    let laid = |x: i64, y: i64| if x >= 0 && y >= 0 && x < bp.w as i64 && y < 5 { bp.cells[y as usize * bp.w + x as usize] } else { -1 };
    let frame = |c: &Camera| Frame::new(&Gray::from_rgba(&render(&c.h3(W as f64, H as f64), &laid), W, H, WORK_H).0);
    let mut t = Tracker::default();
    let mut c = cam();
    t.anchor(frame(&c), c.h3(W as f64, H as f64));
    for _ in 0..8 {
        c.tx += 0.35;
        c.ty += 0.12;
        c.yaw += 0.012;
        let (f, h) = t.step(frame(&c), (0.0, 0.0, bp.w as f64, bp.h as f64));
        assert_eq!(f, Follow::Moved);
        let (a, b) = (h.unwrap().at(7.0, 4.0), c.h3(W as f64, H as f64).at(7.0, 4.0));
        assert!((a.0 - b.0).hypot(a.1 - b.1) < 2.5, "跟偏了 {a:?} {b:?}");
    }
    let blank = Frame::new(&Gray::from_rgba(&vec![90u8; W * H * 4], W, H, WORK_H).0);
    assert_eq!(t.step(blank, (0.0, 0.0, 14.0, 9.0)).0, Follow::Lost);
    assert_eq!(t.step(frame(&c), (0.0, 0.0, 14.0, 9.0)).0, Follow::Moved, "画面恢复后应能接着跟");
}

#[test]
fn quarter_turns_cycle() {
    let p = turn(1).mul(&turn(1)).mul(&turn(2)).at(3.0, 5.0);
    assert!((p.0 - 3.0).abs() < 1e-9 && (p.1 - 5.0).abs() < 1e-9);
}

/// 下雪：地面半雪半草、带花印，网格线只比地面亮一点点，而且只画在光标附近
fn snowy(h: &H3, cursor: Option<(f64, f64)>, laid: &dyn Fn(i64, i64) -> i32) -> Vec<u8> {
    let inv = h.inv().unwrap();
    let mut out = vec![255u8; W * H * 4];
    let soft = |x: f64, y: f64| {
        let (i, j) = (x.floor(), y.floor());
        let (u, v) = (x - i, y - j);
        let n = |a: f64, b: f64| noise(a as i64, b as i64);
        let (u, v) = (u * u * (3.0 - 2.0 * u), v * v * (3.0 - 2.0 * v));
        (n(i, j) * (1.0 - u) + n(i + 1.0, j) * u) * (1.0 - v) + (n(i, j + 1.0) * (1.0 - u) + n(i + 1.0, j + 1.0) * u) * v
    };
    for y in 0..H {
        for x in 0..W {
            let (gx, gy) = inv.at(x as f64 + 0.5, y as f64 + 0.5);
            let (cx, cy) = (gx.floor(), gy.floor());
            let k = laid(cx as i64, cy as i64);
            let (u, v) = (gx - cx, gy - cy);
            let c = if k >= 0 {
                in_game(tile(k as usize, u, v))
            } else {
                let t = ((soft(gx * 0.35, gy * 0.35) - 0.35) * 1.6).clamp(0.0, 0.9);
                let mut c = [0, 1, 2].map(|i| [222.0, 234.0, 240.0][i] * (1.0 - t) + [150.0, 184.0, 172.0][i] * t);
                // 五瓣花印：边缘很硬，比网格线显眼得多
                let (px, py) = (gx.rem_euclid(6.0) - 3.0, gy.rem_euclid(6.0) - 3.4);
                let r = px.hypot(py);
                if r > 0.25 && r < 1.2 && ((py.atan2(px) * 2.5).cos().abs() > 0.45) {
                    c = [206.0, 198.0, 190.0];
                }
                if let Some(q) = cursor {
                    let near = (1.0 - (gx - q.0).hypot(gy - q.1) / 3.4).max(0.0).sqrt();
                    if u.min(v).min(1.0 - u).min(1.0 - v) < 0.022 {
                        c = c.map(|a| a + 9.0 * near);
                    }
                }
                c
            };
            for i in 0..3 {
                let n = (noise(x as i64 * 3 + i as i64, y as i64) - 0.5) * 2.0;
                out[(y * W + x) * 4 + i] = (c[i] + n).clamp(0.0, 255.0) as u8;
            }
        }
    }
    out
}

#[test]
fn faint_grid_on_snow_is_found_and_never_made_up() {
    for (pitch, yaw, dist) in [(82.0f64, 0.026, 33.0), (62.0, -0.1, 28.0), (50.0, 0.3, 30.0)] {
        let h = Camera { pitch: pitch.to_radians(), yaw, dist, tx: 7.0, ty: 4.6 }.h3(W as f64, H as f64);
        let mouse = (690.0, 366.0);
        let q = h.inv().unwrap().at(mouse.0, mouse.1);
        let find = |cur: Option<(f64, f64)>| {
            let (g, _) = Gray::from_rgba(&snowy(&h, cur, &|_, _| -1), W, H, WORK_H);
            detect_any(&g, &Edges::new(&g), &[(640.0, 330.0), mouse, (400.0, 300.0)], None)
        };
        let grid = find(Some(q)).expect("雪地上应能认出格子").cam.h3(W as f64, H as f64);
        // 网格只露出几格，隔着五六格的地方也要对得上
        for d in [(0.0, 0.0), (5.0, 0.0), (-5.0, 2.0), (0.0, 3.0), (3.0, -4.0)] {
            let p = h.at(q.0.round() + d.0, q.1.round() + d.1);
            let c = grid.inv().unwrap().at(p.0, p.1);
            assert!((c.0 - c.0.round()).abs() < 0.15 && (c.1 - c.1.round()).abs() < 0.15, "俯角 {pitch} 偏了 {c:?}");
        }
        assert!(find(None).is_none(), "没有网格时不能硬贴，俯角 {pitch}");
    }
}

#[test]
fn half_melted_snow_is_not_mistaken_for_tiles() {
    let bp = blueprint();
    let h = cam().h3(W as f64, H as f64);
    let at = |x: i64, y: i64| if x >= 0 && y >= 0 && x < bp.w as i64 && y < bp.h as i64 { bp.cells[y as usize * bp.w + x as usize] } else { -1 };
    for rows in [0i64, 4] {
        let img = snowy(&h, None, &|x, y| if y < rows { at(x, y) } else { -1 });
        let ck = Checker::new(&bp);
        let (mut light, mut mem) = (Light::default(), Memory::default());
        for _ in 0..5 {
            let mut r = ck.check(&bp, &h, &img, W, H, 0, bp.h, &mut light, 1.0);
            mem.merge(&mut r, &bp);
        }
        let (mut ok, mut n) = (0, 0);
        for i in 0..bp.w * bp.h {
            let (x, y) = ((i % bp.w) as i64, (i / bp.w) as i64);
            let q = h.at(x as f64 + 0.5, y as f64 + 0.5);
            if bp.cells[i] < 0 || blueprint_core::geom::is_hud(q.0, q.1, W as f64, H as f64) {
                continue;
            }
            assert_ne!(mem.status[i], WRONG, "第 {} 排第 {} 格不该报错", y + 1, x + 1);
            n += 1;
            ok += (mem.status[i] == if y < rows { CORRECT } else { EMPTY }) as i32;
        }
        assert!(ok * 100 >= n * 96, "铺了 {rows} 排时只认对 {ok}/{n}");
    }
}
