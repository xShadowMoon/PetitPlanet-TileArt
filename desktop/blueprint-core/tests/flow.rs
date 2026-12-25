//! 用合成画面把整条流程走一遍：认格子 → 判对错 → 找回上次位置 → 跟镜头。
use blueprint_core::follow::{Follower, Glide};
use blueprint_core::geom::{Camera, H3};
use blueprint_core::img::Gray;
use blueprint_core::locate::{locate, locate_near, turn};
use blueprint_core::snap::{detect_any, Edges, WORK_H};
use blueprint_core::track::Follow;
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
    Blueprint { v: 1, w, h, ground_rgb: [120, 170, 80], palette: (0..4).map(item).collect(), cells, stamps: None, others: vec![], terrain: None }
}

/// 游戏里铺在地上的颜色和图标不一样，按实机量出的关系换算
fn in_game(c: [f64; 3]) -> [f64; 3] {
    let k = [(0.957, 0.207), (1.055, 0.201), (1.314, 0.004)];
    [0, 1, 2].map(|i| 255.0 * (((c[i] / 255.0).powf(2.2) * k[i].0 + k[i].1) * 0.7).min(1.0).powf(1.0 / 2.2))
}

/// 画一帧，laid 决定每格实际铺了什么
fn render(cam: &H3, laid: &dyn Fn(i64, i64) -> i32) -> Vec<u8> {
    render_road(cam, &|gx, gy| {
        let k = laid(gx.floor() as i64, gy.floor() as i64);
        (k >= 0).then(|| in_game(tile(k as usize, gx - gx.floor(), gy - gy.floor())))
    })
}

/// 画一帧：草地带细碎斑点和白色网格线，road 决定每一点露出什么砖面
fn render_road(cam: &H3, road: &dyn Fn(f64, f64) -> Option<[f64; 3]>) -> Vec<u8> {
    let inv = cam.inv().unwrap();
    let mut out = vec![255u8; W * H * 4];
    for y in 0..H {
        for x in 0..W {
            let mut c = [0.0; 3];
            for (dx, dy) in [(0.25, 0.25), (0.75, 0.75)] {
                let (gx, gy) = inv.at(x as f64 + dx, y as f64 + dy);
                let (u, v) = (gx - gx.floor(), gy - gy.floor());
                let s = if let Some(c) = road(gx, gy) {
                    c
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

/// 花纹 2.43 格才重复一次：一格里只露出一个角，也要认得出铺了没有、铺没铺错
fn check_wide_pattern(road: PaletteItem, face: &dyn Fn(f64, f64) -> [f64; 3], laid: &dyn Fn(i64, i64) -> bool, bad: (i64, i64)) {
    let (w, h) = (13usize, 8usize);
    let bp = Blueprint { v: 1, w, h, ground_rgb: [120, 170, 80], palette: vec![road, item(3)], cells: (0..w * h).map(|i| (i % w > 9) as i32).collect(), stamps: None, others: vec![], terrain: None };
    let cam = cam().h3(W as f64, H as f64);
    let img = render_road(&cam, &|gx, gy| {
        let (x, y) = (gx.floor() as i64, gy.floor() as i64);
        if (x, y) == bad {
            Some(in_game(tile(3, gx - gx.floor(), gy - gy.floor())))
        } else {
            laid(x, y).then(|| face(gx, gy))
        }
    });
    let ck = Checker::new(&bp);
    let (mut light, mut mem) = (Light::default(), Memory::default());
    for _ in 0..5 {
        let mut r = ck.check(&bp, &cam, &img, W, H, 0, bp.h, &mut light, 1.0);
        mem.merge(&mut r, &bp);
    }
    for y in 0..h as i64 {
        for x in 0..w as i64 {
            let q = cam.at(x as f64 + 0.5, y as f64 + 0.5);
            if blueprint_core::geom::is_hud(q.0, q.1, W as f64, H as f64) {
                continue;
            }
            let want = if (x, y) == bad { WRONG } else if laid(x, y) { CORRECT } else { EMPTY };
            assert_eq!(mem.status[y as usize * w + x as usize], want, "第 {} 排第 {} 格", y + 1, x + 1);
        }
    }
}

/// 有实拍花纹的砖：刚铺下 4 格就要认得
#[test]
fn corner_of_a_known_pattern_is_enough() {
    let photo = include_bytes!("../src/motif.bin");
    let road = PaletteItem { id: "path-diamond-mosaic-brick".into(), ..item(0) };
    let face = |gx: f64, gy: f64| {
        let at = |v: f64| ((v / 2.43).rem_euclid(1.0) * 32.0) as usize % 32;
        let k = (at(gy + 0.9) * 32 + at(gx + 0.4)) * 3;
        [0, 1, 2].map(|c| 255.0 * ((photo[k + c] as f64 / 255.0).powf(2.2) * 0.7).powf(1.0 / 2.2))
    };
    check_wide_pattern(road, &face, &|x, y| y == 4 && (3..7).contains(&x), (5, 2));
}

/// 没有实拍花纹的砖：铺了一片以后自己拼出花纹
#[test]
fn unknown_pattern_is_learned_from_laid_cells() {
    // 菱形框里一朵花。图标上整朵花都在一格里，铺在地上要两格多才看得全
    let flower = |u: f64, v: f64| {
        let (r, d) = ((u - 0.5).hypot(v - 0.5), (u - 0.5).abs() + (v - 0.5).abs());
        if r < 0.2 { [235.0, 228.0, 205.0] } else if (d - 0.5).abs() < 0.07 { [104.0, 92.0, 74.0] } else if d > 0.8 { [196.0, 150.0, 96.0] } else { [150.0, 160.0, 92.0] }
    };
    let px: Vec<u8> = (0..256).flat_map(|i| flower((i % 16) as f64 / 15.0, (i / 16) as f64 / 15.0).map(|v| v as u8)).collect();
    let road = PaletteItem { id: "t9".into(), px, rgb: [176, 182, 126], ..item(0) };
    let face = |gx: f64, gy: f64| in_game(flower((gx / 2.43 + 0.3).rem_euclid(1.0), (gy / 2.43 + 0.1).rem_euclid(1.0)));
    check_wide_pattern(road, &face, &|x, y| (0..5).contains(&y) && (0..9).contains(&x), (4, 2));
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
    // 上次以后镜头真的转过 90°：蓝图跟着转过去，证据足就认
    for k in 0..4 {
        let now = h.mul(&H3::translate(7.0, 4.0)).mul(&turn(k)).mul(&H3::translate(-7.0, -4.0));
        let (m, _) = locate_near(&bp, &status, &grid, Some(&now), &img, W, H).expect("应能认出来");
        let (a, b) = (h.at(3.0, 2.0), grid.mul(&m).at(3.0, 2.0));
        assert!((a.0 - b.0).hypot(a.1 - b.1) < 4.0, "转了 {k} 次就找错了");
    }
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

/// 画面上看得见的地面，两个位置最多差几格
fn cells_off(a: &H3, b: &H3) -> f64 {
    let (i, j) = (a.inv().unwrap(), b.inv().unwrap());
    let mut m: f64 = 0.0;
    for x in 1..10 {
        for y in 1..7 {
            let (p, q) = (i.at(x as f64 * 128.0, y as f64 * 90.0), j.at(x as f64 * 128.0, y as f64 * 90.0));
            m = m.max((p.0 - q.0).hypot(p.1 - q.1));
        }
    }
    m
}

#[test]
fn fast_follow_stays_on_the_grid() {
    let bp = blueprint();
    let laid = |x: i64, y: i64| if (0..14).contains(&x) && (0..5).contains(&y) { bp.cells[y as usize * bp.w + x as usize] } else { -1 };
    let area = (0.0, 0.0, bp.w as f64, bp.h as f64);
    let see = |c: &Camera| Gray::from_rgba(&render(&c.h3(W as f64, H as f64), &laid), W, H, WORK_H).0;
    let c0 = cam();
    let mut f = Follower::default();
    assert!(f.anchor(&see(&c0), c0.h3(W as f64, H as f64)));
    // 蓝图往右挪两格、往下一格：跟随时一起带着
    let slide = H3::translate(2.0, 1.0);
    f.shift(&slide);
    // 边转、边推拉、边平移，视角始终是歪的
    let at = |k: f64| Camera { pitch: c0.pitch + 0.012 * k, yaw: c0.yaw + 0.03 * k, dist: c0.dist * (1.0 - 0.02 * k), tx: c0.tx + 0.35 * k, ty: c0.ty - 0.15 * k };
    for k in 1..=9 {
        let c = at(k as f64);
        let (st, p) = f.step(&see(&c), area);
        assert!(st != Follow::Lost, "第 {k} 帧跟丢");
        let d = cells_off(&p.unwrap(), &c.h3(W as f64, H as f64).mul(&slide));
        assert!(d < 0.08, "第 {k} 帧偏了 {d:.3} 格");
    }
    // 甩到完全没见过的地方：老实说跟丢，不乱贴
    let away = Camera { tx: c0.tx + 90.0, ty: c0.ty + 70.0, ..c0 };
    assert!(f.step(&see(&away), area).1.is_none());
    // 切场景黑一下也一样
    let blank = Gray::from_rgba(&vec![90u8; W * H * 4], W, H, WORK_H).0;
    assert!(f.step(&blank, area).1.is_none());
    // 转回来，自己接上
    let (_, p) = f.step(&see(&c0), area);
    let d = cells_off(&p.expect("转回来没找到"), &c0.h3(W as f64, H as f64).mul(&slide));
    assert!(d < 0.08, "找回来偏了 {d:.3} 格");
}

#[test]
fn glide_leads_while_moving_and_rests_when_still() {
    let c = cam();
    let mut g = Glide::default();
    let at = |t: f64| Camera { tx: c.tx + 6.0 * t, ..c };
    for i in 0..4 {
        g.push(i as f64 / 60.0, &at(i as f64 / 60.0));
    }
    let (now, want) = (at(3.0 / 60.0).tx, at(3.0 / 60.0 + 0.04).tx);
    let got = g.ahead(0.04).unwrap().tx;
    assert!(got > now + 0.15 && got < want + 1e-6, "{now} {got} {want}");
    for i in 4..8 {
        g.push(i as f64 / 60.0, &at(3.0 / 60.0));
    }
    assert_eq!(g.ahead(0.04).unwrap().tx, now);
}

/// 每块砖上的斜纹拼起来是一片大菱形，比砖缝还显眼，不能把它当成格子
#[test]
fn diamond_pattern_is_not_taken_for_the_grid() {
    for (yaw, pitch) in [(0.04, 86f64), (-0.03, 72.0)] {
        let c = Camera { pitch: pitch.to_radians(), yaw, dist: 30.0, tx: 7.2, ty: 4.4 };
        let inv = c.h3(W as f64, H as f64).inv().unwrap();
        let mut img = vec![255u8; W * H * 4];
        for y in 0..H {
            for x in 0..W {
                let mut v = 0.0;
                for (dx, dy) in [(0.25, 0.25), (0.75, 0.25), (0.25, 0.75), (0.75, 0.75)] {
                    let (gx, gy) = inv.at(x as f64 + dx, y as f64 + dy);
                    let (a, b) = (gx - gx.floor(), gy - gy.floor());
                    let edge = a.min(b).min(1.0 - a).min(1.0 - b);
                    let slant = ((a - 0.5).abs() + (b - 0.5).abs() - 0.5).abs();
                    let dot = (a - 0.5).hypot(b - 0.5) < 0.16;
                    v += 0.25 * if slant < 0.06 { 205.0 } else if dot { 190.0 } else if edge < 0.045 { 96.0 } else { 135.0 };
                }
                let v = v + 8.0 * noise(x as i64, y as i64);
                let i = (y * W + x) * 4;
                img[i..i + 3].copy_from_slice(&[v as u8, (v * 0.95) as u8, (v * 0.8) as u8]);
            }
        }
        let g = Gray::from_rgba(&img, W, H, WORK_H).0;
        let s = detect_any(&g, &Edges::new(&g), &[(640.0, 324.0), (384.0, 288.0), (896.0, 288.0)], None).expect("没认出来");
        let q = std::f64::consts::FRAC_PI_2;
        let d = (s.cam.yaw - yaw).rem_euclid(q);
        assert!(d.min(q - d) < 0.02, "转角认成了 {:.1} 度", s.cam.yaw.to_degrees());
        assert!((s.cam.dist / c.dist - 1.0).abs() < 0.03, "大小认错：{:.1}", s.cam.dist);
    }
}

/// 镜头一直不动，把看得到的地面从空地铺到铺满：画面几乎全变了，也不能当成跟丢；铺满后再动镜头照样跟得上
#[test]
fn laying_everything_is_not_taken_for_losing_the_camera() {
    let mut c = cam();
    let area = (-20.0, -14.0, 34.0, 24.0);
    let at = |n: i64| {
        move |x: i64, y: i64| {
            // 按排铺，一排铺完再下一排
            let k = (y + 14) * 54 + x + 20;
            if (0..n).contains(&k) { ((x / 2 * 3 + y * y).rem_euclid(4)) as i32 } else { -1 }
        }
    };
    let shot = |c: &Camera, n: i64| Gray::from_rgba(&render(&c.h3(W as f64, H as f64), &at(n)), W, H, WORK_H).0;
    let all = 54 * 38;
    let frames: Vec<Gray> = std::thread::scope(|s| (0..=24).map(|i| s.spawn(move || shot(&cam(), all * i / 24))).collect::<Vec<_>>().into_iter().map(|h| h.join().unwrap()).collect());
    let mut f = Follower::default();
    f.anchor(&frames[0], c.h3(W as f64, H as f64));
    for (i, g) in frames.iter().enumerate() {
        for _ in 0..12 {
            let (st, h) = f.step(g, area);
            assert!(st != Follow::Lost, "铺了 {}% 就当成跟丢了", i * 100 / 24);
            assert!(cells_off(&h.unwrap(), &c.h3(W as f64, H as f64)) < 0.05, "铺了 {}% 时位置偏了", i * 100 / 24);
        }
    }
    for _ in 0..12 {
        c.tx += 0.12;
        c.yaw += 0.004;
        let (st, h) = f.step(&shot(&c, all), area);
        assert!(st != Follow::Lost && cells_off(&h.unwrap(), &c.h3(W as f64, H as f64)) < 0.08, "铺满后动镜头没跟上");
    }
}
