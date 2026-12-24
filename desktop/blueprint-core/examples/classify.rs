//! 开发用：把画面里每一格认成某种路面，打印成字符图
use blueprint_core::{geom::*, verify::*, *};
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (w, h): (usize, usize) = (a[2].parse().unwrap(), a[3].parse().unwrap());
    let rgba = std::fs::read(&a[1]).unwrap();
    let j: serde_json::Value = serde_json::from_slice(&std::fs::read(&a[4]).unwrap()).unwrap();
    let bp: Blueprint = serde_json::from_value(j["bp"].clone()).unwrap();
    let hm = H3(serde_json::from_value(j["h"].clone()).unwrap());
    let c = Checker::new(&bp);
    let mut l = Light::default();
    let t = std::time::Instant::now();
    let mut r = c.check(&bp, &hm, &rgba, w, h, 0, bp.h, &mut l, 1.0);
    let dt = t.elapsed();
    let mut m = Memory::default();
    for _ in 0..5 { r = c.check(&bp, &hm, &rgba, w, h, 0, bp.h, &mut l, 1.0); m.merge(&mut r, &bp); }
    eprintln!("用时 {dt:?} 光线 {:?} 对 {} 错 {} 看不准 {} 共 {}", l.gain, r.correct, r.wrong, r.unsure, r.total);
    println!("{}", serde_json::to_string(&r).unwrap());
}
