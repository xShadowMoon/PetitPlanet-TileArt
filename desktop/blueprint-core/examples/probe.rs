//! 开发用：对着实机截图试识别。cargo run --release --example probe -- <raw rgba> <宽> <高> <命令> ...
use blueprint_core::{geom::*, img::*, snap};
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (w, h): (usize, usize) = (a[2].parse().unwrap(), a[3].parse().unwrap());
    let rgba = std::fs::read(&a[1]).unwrap();
    let t = std::time::Instant::now();
    let (g, s) = Gray::from_rgba(&rgba, w, h, snap::WORK_H);
    let e = snap::Edges::new(&g);
    let f = (g.w as f64 * a.get(4).map_or(0.5, |v| v.parse().unwrap()), g.h as f64 * a.get(5).map_or(0.45, |v| v.parse().unwrap()));
    let (gw, gh) = (g.w as f64, g.h as f64);
    let foci: Vec<_> = std::iter::once(f).chain([(0.5, 0.45), (0.3, 0.4), (0.7, 0.4), (0.5, 0.62), (0.65, 0.6)].map(|p| (gw * p.0, gh * p.1))).collect();
    let r = snap::detect_any(&g, &e, &foci, None);
    if let Some(r) = r {
        let c = r.cam;
        println!("得分 {:.2} 俯角 {:.1} 转角 {:.1} 距离 {:.1} 用时 {:?}", r.score, c.pitch.to_degrees(), c.yaw.to_degrees(), c.dist, t.elapsed());
        let m = H3::scale(1.0 / s, 1.0 / s).mul(&c.h3(g.w as f64, g.h as f64));
        println!("H {:?}", m.0);
    } else { println!("没找到 {:?}", t.elapsed()); }
}
