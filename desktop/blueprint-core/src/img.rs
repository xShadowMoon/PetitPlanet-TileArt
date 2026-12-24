//! 截屏像素的最小处理：灰度、缩小、模糊、双线性取样。

#[derive(Clone)]
pub struct Gray {
    pub w: usize,
    pub h: usize,
    pub d: Vec<f32>,
}

impl Gray {
    pub fn new(w: usize, h: usize) -> Self {
        Gray { w, h, d: vec![0.0; w * h] }
    }

    /// RGBA 整幅画面缩到指定高度的灰度图（区域平均）。返回灰度图与 缩小后/原图 的比例。
    pub fn from_rgba(rgba: &[u8], w: usize, h: usize, target_h: usize) -> (Gray, f64) {
        Self::from_pixels(rgba, w * 4, w, h, target_h, [77, 150, 29])
    }

    /// 同上，每行 stride 字节、每个像素 4 字节，wt 是前三个通道的权重（合计 256）
    pub fn from_pixels(px: &[u8], stride: usize, w: usize, h: usize, target_h: usize, wt: [u32; 3]) -> (Gray, f64) {
        let th = target_h.min(h).max(1);
        let s = th as f64 / h as f64;
        let tw = ((w as f64) * s).round().max(1.0) as usize;
        let mut g = Gray::new(tw, th);
        let xs: Vec<usize> = (0..=tw).map(|x| (x * w / tw).min(w)).collect();
        let row = |y: usize, out: &mut [f32]| {
            let (y0, y1) = (y * h / th, ((y + 1) * h / th).max(y * h / th + 1));
            for x in 0..tw {
                let (x0, x1) = (xs[x], xs[x + 1].max(xs[x] + 1));
                let mut sum = 0u32;
                for yy in y0..y1 {
                    let p = yy * stride + x0 * 4;
                    for q in px[p..p + (x1 - x0) * 4].chunks_exact(4) {
                        sum += wt[0] * q[0] as u32 + wt[1] * q[1] as u32 + wt[2] * q[2] as u32;
                    }
                }
                out[x] = sum as f32 / (256.0 * ((y1 - y0) * (x1 - x0)) as f32);
            }
        };
        let band = th.div_ceil(4);
        std::thread::scope(|sc| {
            for (k, part) in g.d.chunks_mut(tw * band).enumerate() {
                let row = &row;
                sc.spawn(move || part.chunks_mut(tw).enumerate().for_each(|(y, out)| row(k * band + y, out)));
            }
        });
        (g, s)
    }

    #[inline]
    pub fn at(&self, x: usize, y: usize) -> f32 {
        self.d[y * self.w + x]
    }

    #[inline]
    pub fn bil(&self, x: f64, y: f64) -> Option<f32> {
        if !(x >= 0.0 && y >= 0.0) {
            return None;
        }
        let (xi, yi) = (x as usize, y as usize);
        if xi + 1 >= self.w || yi + 1 >= self.h {
            return None;
        }
        let (fx, fy) = ((x - xi as f64) as f32, (y - yi as f64) as f32);
        let i = yi * self.w + xi;
        let a = self.d[i] + (self.d[i + 1] - self.d[i]) * fx;
        let b = self.d[i + self.w] + (self.d[i + self.w + 1] - self.d[i + self.w]) * fx;
        Some(a + (b - a) * fy)
    }

    pub fn half(&self) -> Gray {
        let (w, h) = (self.w / 2, self.h / 2);
        let mut g = Gray::new(w, h);
        for y in 0..h {
            for x in 0..w {
                let i = y * 2 * self.w + x * 2;
                g.d[y * w + x] =
                    (self.d[i] + self.d[i + 1] + self.d[i + self.w] + self.d[i + self.w + 1]) * 0.25;
            }
        }
        g
    }

    /// 1-4-6-4-1 高斯
    pub fn blur5(&self) -> Gray {
        let (w, h) = (self.w, self.h);
        let mut t = Gray::new(w, h);
        const K: [f32; 5] = [0.0625, 0.25, 0.375, 0.25, 0.0625];
        for y in 0..h {
            let r = &self.d[y * w..(y + 1) * w];
            let o = &mut t.d[y * w..(y + 1) * w];
            for x in 0..w {
                let mut s = 0.0;
                for (k, c) in K.iter().enumerate() {
                    s += c * r[(x + k).saturating_sub(2).min(w - 1)];
                }
                o[x] = s;
            }
        }
        let mut g = Gray::new(w, h);
        for y in 0..h {
            for (k, c) in K.iter().enumerate() {
                let yy = (y + k).saturating_sub(2).min(h - 1);
                let src = &t.d[yy * w..(yy + 1) * w];
                for (o, v) in g.d[y * w..(y + 1) * w].iter_mut().zip(src) {
                    *o += c * v;
                }
            }
        }
        g
    }
}

/// sRGB [0..255] -> CIELAB (D65)
pub fn rgb_to_lab(rgb: [f32; 3]) -> [f32; 3] {
    let lin = |c: f32| {
        let v = (c / 255.0).clamp(0.0, 1.0);
        if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
    };
    let (r, g, b) = (lin(rgb[0]), lin(rgb[1]), lin(rgb[2]));
    let x = (0.4124564 * r + 0.3575761 * g + 0.1804375 * b) / 0.95047;
    let y = 0.2126729 * r + 0.7151522 * g + 0.0721750 * b;
    let z = (0.0193339 * r + 0.1191920 * g + 0.9503041 * b) / 1.08883;
    let f = |t: f32| if t > 0.008856 { t.cbrt() } else { 7.787 * t + 16.0 / 116.0 };
    let (fx, fy, fz) = (f(x), f(y), f(z));
    [116.0 * fy - 16.0, 500.0 * (fx - fy), 200.0 * (fy - fz)]
}
