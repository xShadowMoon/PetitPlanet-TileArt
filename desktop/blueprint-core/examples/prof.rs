use blueprint_core::{img::*, track::*};
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let d = std::fs::read(&a[1]).unwrap();
    let g = |i: usize| Gray { w: 1280, h: 720, d: d[i * 921600..(i + 1) * 921600].iter().map(|v| *v as f32).collect() };
    let (x, y) = (g(20), g(24));
    for _ in 0..3 {
        let t = std::time::Instant::now(); let b = x.blur5(); let t1 = t.elapsed(); std::hint::black_box(&b);
        let t = std::time::Instant::now(); let f = Frame::new(&x); let t2 = t.elapsed();
        let q = Frame::new(&y);
        let t = std::time::Instant::now(); let m = match_frames(&f, &q, None, None); let t3 = t.elapsed();
        println!("模糊 {t1:?} 提取(含模糊) {t2:?} 匹配 {t3:?} {:?}", m.map(|m| (m.1, m.2)));
    }
}
