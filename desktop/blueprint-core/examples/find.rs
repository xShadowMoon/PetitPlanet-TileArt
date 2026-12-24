//! 开发用：给定画面、蓝图和已铺状态，看能不能认回位置
use blueprint_core::{geom::*, img::*, locate::*, *};
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (w, h): (usize, usize) = (a[2].parse().unwrap(), a[3].parse().unwrap());
    let rgba = std::fs::read(&a[1]).unwrap();
    let j: serde_json::Value = serde_json::from_slice(&std::fs::read(&a[4]).unwrap()).unwrap();
    let bp: Blueprint = serde_json::from_value(j["bp"].clone()).unwrap();
    let st: Vec<u8> = serde_json::from_value(j["status"].clone()).unwrap();
    let truth = H3(serde_json::from_value(j["h"].clone()).unwrap());
    let (g, s) = Gray::from_rgba(&rgba, w, h, snap::WORK_H);
    let e = snap::Edges::new(&g);
    let t = std::time::Instant::now();
    let r = snap::detect_any(&g, &e, &[(g.w as f64 * 0.48, g.h as f64 * 0.45)], None).unwrap();
    let grid = H3::scale(1.0 / s, 1.0 / s).mul(&r.cam.h3(g.w as f64, g.h as f64));
    let t1 = t.elapsed();
    match locate(&bp, &st, &grid, &rgba, w, h) {
        None => println!("没认出 {t1:?} {:?}", t.elapsed()),
        Some((m, s)) => {
            let hm = grid.mul(&m);
            let c = (bp.w as f64 / 2.0, bp.h as f64 / 2.0);
            let (p, q) = (hm.at(c.0, c.1), truth.at(c.0, c.1));
            println!("把握 {s:.2} 中心偏差 {:.1}px 用时 {t1:?} {:?}", (p.0 - q.0).hypot(p.1 - q.1), t.elapsed());
        }
    }
}
