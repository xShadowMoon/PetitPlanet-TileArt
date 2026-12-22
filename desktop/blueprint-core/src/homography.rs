use crate::{Point2D, ScreenQuad, ScreenRect};

/// Exact 3x3 projective homography mapping unit square [0,1]^2 <-> arbitrary screen quad.
/// Matches the closed-form transform used by overlay.html so rendering and pixel verification
/// stay aligned to sub-pixel precision at any camera angle.
#[derive(Debug, Clone, Copy)]
pub struct Homography {
    /// Forward matrix coefficients:
    /// x = (a*u + b*v + c) / (g*u + h*v + 1)
    /// y = (d*u + e*v + f) / (g*u + h*v + 1)
    a: f64,
    b: f64,
    c: f64,
    d: f64,
    e: f64,
    f: f64,
    g: f64,
    h: f64,
}

impl Homography {
    /// Build projective transform from clockwise corners: [TL, TR, BR, BL].
    /// Returns None if the quad is degenerate (collinear or near-zero area).
    pub fn from_quad(q: &ScreenQuad) -> Option<Self> {
        let (x0, y0) = (q[0].x, q[0].y);
        let (x1, y1) = (q[1].x, q[1].y);
        let (x2, y2) = (q[2].x, q[2].y);
        let (x3, y3) = (q[3].x, q[3].y);

        let dx1 = x1 - x2;
        let dx2 = x3 - x2;
        let sx = x0 - x1 + x2 - x3;
        let dy1 = y1 - y2;
        let dy2 = y3 - y2;
        let sy = y0 - y1 + y2 - y3;

        let det = dx1 * dy2 - dx2 * dy1;
        if det.abs() < 1e-6 {
            return None;
        }

        let (g, h) = if sx.abs() < 1e-9 && sy.abs() < 1e-9 {
            (0.0, 0.0)
        } else {
            ((sx * dy2 - sy * dx2) / det, (dx1 * sy - dy1 * sx) / det)
        };

        let a = x1 - x0 + g * x1;
        let b = x3 - x0 + h * x3;
        let c = x0;
        let d = y1 - y0 + g * y1;
        let e = y3 - y0 + h * y3;
        let f = y0;

        // Verify matrix is invertible
        let m_det = a * (e - f * h) - b * (d - f * g) + c * (d * h - e * g);
        if m_det.abs() < 1e-6 {
            return None;
        }

        Some(Self {
            a,
            b,
            c,
            d,
            e,
            f,
            g,
            h,
        })
    }

    /// Map normalized blueprint coordinates (u, v) in [0, 1]^2 to screen pixels.
    pub fn project(&self, u: f64, v: f64) -> Point2D {
        let w = self.g * u + self.h * v + 1.0;
        let denom = if w.abs() < 1e-9 { 1e-9 } else { w };
        Point2D {
            x: (self.a * u + self.b * v + self.c) / denom,
            y: (self.d * u + self.e * v + self.f) / denom,
        }
    }

    /// Inverse map screen pixels (x, y) back to normalized blueprint coordinates (u, v).
    pub fn unproject(&self, x: f64, y: f64) -> Option<Point2D> {
        // Adjugate of [[a, b, c], [d, e, f], [g, h, 1]]
        let ia = self.e - self.f * self.h;
        let ib = self.c * self.h - self.b;
        let ic = self.b * self.f - self.c * self.e;
        let id = self.f * self.g - self.d;
        let ie = self.a - self.c * self.g;
        let if_ = self.c * self.d - self.a * self.f;
        let ig = self.d * self.h - self.e * self.g;
        let ih = self.b * self.g - self.a * self.h;
        let ii = self.a * self.e - self.b * self.d;

        let w = ig * x + ih * y + ii;
        if w.abs() < 1e-9 {
            return None;
        }
        Some(Point2D {
            x: (ia * x + ib * y + ic) / w,
            y: (id * x + ie * y + if_) / w,
        })
    }

    /// Compute padded integer bounding box covering all 4 screen corners.
    pub fn quad_bounds(q: &ScreenQuad, pad: i32) -> ScreenRect {
        let mut min_x = q[0].x;
        let mut max_x = q[0].x;
        let mut min_y = q[0].y;
        let mut max_y = q[0].y;
        for p in q.iter().skip(1) {
            min_x = min_x.min(p.x);
            max_x = max_x.max(p.x);
            min_y = min_y.min(p.y);
            max_y = max_y.max(p.y);
        }
        let x0 = (min_x.floor() as i32) - pad;
        let y0 = (min_y.floor() as i32) - pad;
        let x1 = (max_x.ceil() as i32) + pad;
        let y1 = (max_y.ceil() as i32) + pad;
        ScreenRect {
            x: x0,
            y: y0,
            width: (x1 - x0).max(1) as u32,
            height: (y1 - y0).max(1) as u32,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identity_and_affine_rect_roundtrip() {
        let q = [
            Point2D { x: 100.0, y: 200.0 },
            Point2D { x: 500.0, y: 200.0 },
            Point2D { x: 500.0, y: 450.0 },
            Point2D { x: 100.0, y: 450.0 },
        ];
        let h = Homography::from_quad(&q).unwrap();
        let mid = h.project(0.5, 0.5);
        assert!((mid.x - 300.0).abs() < 1e-6);
        assert!((mid.y - 325.0).abs() < 1e-6);

        let inv = h.unproject(mid.x, mid.y).unwrap();
        assert!((inv.x - 0.5).abs() < 1e-6);
        assert!((inv.y - 0.5).abs() < 1e-6);
    }

    #[test]
    fn perspective_trapezoid_corners_and_roundtrip() {
        // Typical tilted 3D build-mode trapezoid (top narrower than bottom)
        let q = [
            Point2D { x: 380.0, y: 180.0 },
            Point2D { x: 900.0, y: 195.0 },
            Point2D { x: 1080.0, y: 760.0 },
            Point2D { x: 210.0, y: 740.0 },
        ];
        let h = Homography::from_quad(&q).unwrap();
        let corners = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)];
        for (idx, (u, v)) in corners.iter().enumerate() {
            let p = h.project(*u, *v);
            assert!((p.x - q[idx].x).abs() < 1e-4, "corner {idx} x mismatch");
            assert!((p.y - q[idx].y).abs() < 1e-4, "corner {idx} y mismatch");
        }
        for &(u, v) in &[(0.25, 0.35), (0.73, 0.81), (0.12, 0.91)] {
            let p = h.project(u, v);
            let back = h.unproject(p.x, p.y).unwrap();
            assert!((back.x - u).abs() < 1e-5);
            assert!((back.y - v).abs() < 1e-5);
        }
    }

    #[test]
    fn degenerate_quad_returns_none() {
        let q = [
            Point2D { x: 10.0, y: 10.0 },
            Point2D { x: 20.0, y: 20.0 },
            Point2D { x: 30.0, y: 30.0 },
            Point2D { x: 40.0, y: 40.0 },
        ];
        assert!(Homography::from_quad(&q).is_none());
    }
}
