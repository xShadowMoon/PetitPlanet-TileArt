//! 高低不平的地面：合成一片台地，镜头又移又转又推拉，看蓝图还贴不贴得住。
use blueprint_core::follow::Follower;
use blueprint_core::geom::{Camera, H3};
use blueprint_core::img::Gray;
use blueprint_core::mark::{lift, storey};
use blueprint_core::terrain::Relief;
use std::sync::Arc;

const W: usize = 1280;
const H: usize = 720;
const N: (usize, usize) = (90, 80);

fn noise(x: f64, y: f64) -> f64 {
    let at = |x: i64, y: i64| {
        let mut v = (x.wrapping_mul(374_761_393) ^ y.wrapping_mul(668_265_263)) as u64;
        v = (v ^ (v >> 13)).wrapping_mul(1_274_126_177);
        ((v ^ (v >> 16)) & 255) as f64 / 255.0
    };
    let (i, j) = (x.floor() as i64, y.floor() as i64);
    let (u, v) = (x - x.floor(), y - y.floor());
    let l = |a: f64, b: f64, t: f64| a + (b - a) * t * t * (3.0 - 2.0 * t);
    l(l(at(i, j), at(i + 1, j), u), l(at(i, j + 1), at(i + 1, j + 1), u), v)
}

/// 一级一级的台地，3~8 格一阶
fn land() -> Vec<u8> {
    (0..N.0 * N.1)
        .map(|i| {
            let (x, y) = ((i % N.0) as f64, (i / N.0) as f64);
            b'0' + (noise(x / 9.0, y / 7.0) * 6.9) as u8
        })
        .collect()
}

fn shoot(r: &Relief, cam: &Camera) -> Gray {
    let p = r.planes(cam, &H3::IDENTITY, W as f64, H as f64);
    let mut g = Gray::new(W, H);
    for y in 0..H {
        for x in 0..W {
            g.d[y * W + x] = p.hit((x as f64, y as f64)).map_or(40.0, |t| {
                let (u, v) = (t.at.0 + t.level as f64 * 13.7, t.at.1 + t.level as f64 * 5.3);
                let k = 0.6 * noise(u * 3.1, v * 3.1) + 0.4 * noise(u * 9.0 + 50.0, v * 9.0);
                (if t.side { 60.0 + 30.0 * k } else { 90.0 + 110.0 * k }) as f32
            });
        }
    }
    g
}

fn walk(flat: bool) -> f64 {
    let base = 2;
    let r = Relief::new(N.0, N.1, Arc::new(land()), base);
    let at = |t: f64| Camera { pitch: 0.95 + 0.12 * (t * 2.0).sin(), yaw: 0.25 * (t * 1.3).sin(), dist: 27.0 + 4.0 * (t * 1.7).sin(), tx: 45.5 + 9.0 * t, ty: 50.2 - 6.0 * t };
    let mut f = Follower::default();
    f.relief = (!flat).then(|| r.clone());
    assert!(f.anchor(&shoot(&r, &at(0.0)), at(0.0).h3(W as f64, H as f64)));
    let mut worst: f64 = 0.0;
    for i in 1..=60 {
        let c = at(i as f64 / 30.0);
        let (_, h) = f.step(&shoot(&r, &c), (0.0, 0.0, N.0 as f64, N.1 as f64));
        let Some(h) = h else { return 99.0 };
        let (h, t) = (h.inv().unwrap(), c.h3(W as f64, H as f64).inv().unwrap());
        for p in [(320.0, 260.0), (960.0, 260.0), (640.0, 480.0)] {
            let (a, b) = (h.at(p.0, p.1), t.at(p.0, p.1));
            worst = worst.max((a.0 - b.0).hypot(a.1 - b.1));
        }
    }
    worst
}

#[test]
fn follows_over_steps() {
    let (rough, good) = (walk(true), walk(false));
    println!("满屏台阶，走了 18 格：当平地跟最多偏 {rough:.3} 格，按高低跟最多偏 {good:.3} 格");
    assert!(good < 0.12, "{good}");
}

#[test]
fn tells_storeys_apart() {
    let (w, h) = (W as f64, H as f64);
    for pitch in [0.75, 0.95, 1.2, 1.45] {
        for dist in [20.0, 27.0, 33.0] {
            let cam = Camera { pitch, yaw: 0.3, dist, tx: 40.3, ty: 30.6 };
            for z in -6..=6 {
                let u = lift(&cam, z as f64);
                let at = u.h3(w, h).at(41.5, 30.5);
                // 量出来的有点误差，而且只知道是整格，不知道是哪一格
                let m = Camera { tx: u.tx - 41.0 + 0.02, ty: u.ty - 30.0 - 0.02, dist: u.dist * 1.003, ..u };
                let got = storey(&m, &cam, at, -9..=9, w, h);
                assert!(got == Some(z) || got.is_none(), "俯角 {pitch} 距离 {dist} 高 {z} 认成 {got:?}");
                if pitch < 1.3 { assert_eq!(got, Some(z), "俯角 {pitch} 距离 {dist}"); }
            }
        }
    }
}
