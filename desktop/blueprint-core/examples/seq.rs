//! 开发用：把一串连续画面喂给跟随器。每帧是 1280x720 灰度字节；gt 是每帧的真值矩阵(9 个 f64)
use blueprint_core::{geom::*, img::*, track::*};
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let d = std::fs::read(&a[1]).unwrap();
    let gt: Vec<f64> = std::fs::read(&a[2]).unwrap().chunks(8).map(|c| f64::from_le_bytes(c.try_into().unwrap())).collect();
    let (w, h) = (1280, 720);
    let mut t = Tracker::default();
    let (mut es, mut lost, mut ms) = (vec![], vec![], vec![]);
    let area = (0.0, 0.0, 14.0, 9.0);
    for (i, f) in d.chunks(w * h).enumerate() {
        let g = Gray { w, h, d: f.iter().map(|v| *v as f32).collect() };
        let truth = H3(gt[i * 9..i * 9 + 9].try_into().unwrap());
        let t0 = std::time::Instant::now();
        let fr = Frame::new(&g);
        if i == 0 { println!("特征点 {}", fr.len()); t.anchor(fr, truth); continue; }
        let (_s, p) = t.step(fr, area);
        ms.push(t0.elapsed().as_secs_f64() * 1e3);
        match p {
            None => lost.push(i),
            Some(p) => {
                let mut m: f64 = 0.0;
                for (x, y) in [(0.0, 0.0), (14.0, 0.0), (14.0, 9.0), (0.0, 9.0), (7.0, 4.0)] {
                    let (a, b) = (p.at(x, y), truth.at(x, y));
                    if b.0 > 0.0 && b.0 < 1280.0 && b.1 > 0.0 && b.1 < 540.0 { m = m.max((a.0 - b.0).hypot(a.1 - b.1)); }
                }
                es.push((m, i));
            }
        }
    }
    es.sort_by(|a, b| a.0.total_cmp(&b.0));
    ms.sort_by(|a, b| a.total_cmp(b));
    println!("帧 {} 误差px 中位 {:.2} 95% {:.2} 最差 {:.2}(第{}帧) 偏超8px {} 跟丢 {:?} 用时 中位{:.0}ms 最慢{:.0}ms", ms.len(), es[es.len()/2].0, es[es.len()*95/100].0, es.last().unwrap().0, es.last().unwrap().1, es.iter().filter(|e| e.0 > 8.0).count(), lost, ms[ms.len()/2], ms.last().unwrap());
}
