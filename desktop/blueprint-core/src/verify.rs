use crate::homography::Homography;
use crate::{Blueprint, ScreenQuad, ScreenRect};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Per-cell verification classification
/// 0 = Pending (empty / grass), 1 = Correct, 2 = Wrong, 3 = Occluded (character/UI)
pub const STATUS_PENDING: u8 = 0;
pub const STATUS_CORRECT: u8 = 1;
pub const STATUS_WRONG: u8 = 2;
pub const STATUS_OCCLUDED: u8 = 3;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LightingCalibration {
    /// Observed screen RGB of empty ground/grass under current game lighting
    pub ground_rgb: Option<[f32; 3]>,
    /// Exact observed screen RGB for specific palette indices
    pub tile_overrides: HashMap<usize, [f32; 3]>,
    /// Multiplicative white-balance RGB gain (default [1.0, 1.0, 1.0])
    pub rgb_gain: [f32; 3],
    pub has_gain: bool,
}

impl LightingCalibration {
    pub fn new() -> Self {
        Self {
            ground_rgb: None,
            tile_overrides: HashMap::new(),
            rgb_gain: [1.0, 1.0, 1.0],
            has_gain: false,
        }
    }

    /// Record a live screen RGB sample for empty ground/grass.
    pub fn set_ground(&mut self, rgb: [u8; 3]) {
        self.ground_rgb = Some([rgb[0] as f32, rgb[1] as f32, rgb[2] as f32]);
    }

    /// Record a live screen RGB sample for a specific palette tile and recompute global
    /// white-balance gain so all other palette colors adapt to daytime/sunset/night lighting.
    pub fn set_tile_sample(&mut self, tile_idx: usize, observed: [u8; 3], blueprint: &Blueprint) {
        let obs = [observed[0] as f32, observed[1] as f32, observed[2] as f32];
        self.tile_overrides.insert(tile_idx, obs);

        // Compute average multiplicative gain across all calibrated tiles with non-black refs
        let mut sum = [0.0f32; 3];
        let mut cnt = [0.0f32; 3];
        for (&idx, &o) in &self.tile_overrides {
            if let Some(item) = blueprint.palette.get(idx) {
                for ch in 0..3 {
                    let r = item.rgb[ch] as f32;
                    if r >= 28.0 {
                        let ratio = (o[ch] / r).clamp(0.55, 1.55);
                        sum[ch] += ratio;
                        cnt[ch] += 1.0;
                    }
                }
            }
        }
        let mut gain = [1.0f32; 3];
        let mut any = false;
        for ch in 0..3 {
            if cnt[ch] > 0.0 {
                gain[ch] = (sum[ch] / cnt[ch]).clamp(0.55, 1.55);
                any = true;
            }
        }
        self.rgb_gain = gain;
        self.has_gain = any;
    }

    pub fn effective_ground(&self, bp: &Blueprint) -> [f32; 3] {
        if let Some(g) = self.ground_rgb {
            g
        } else if self.has_gain {
            [
                (bp.ground_rgb[0] as f32 * self.rgb_gain[0]).clamp(0.0, 255.0),
                (bp.ground_rgb[1] as f32 * self.rgb_gain[1]).clamp(0.0, 255.0),
                (bp.ground_rgb[2] as f32 * self.rgb_gain[2]).clamp(0.0, 255.0),
            ]
        } else {
            [
                bp.ground_rgb[0] as f32,
                bp.ground_rgb[1] as f32,
                bp.ground_rgb[2] as f32,
            ]
        }
    }

    pub fn effective_tile(&self, idx: usize, bp: &Blueprint) -> [f32; 3] {
        if let Some(&o) = self.tile_overrides.get(&idx) {
            return o;
        }
        let raw = bp.palette[idx].rgb;
        if self.has_gain {
            [
                (raw[0] as f32 * self.rgb_gain[0]).clamp(0.0, 255.0),
                (raw[1] as f32 * self.rgb_gain[1]).clamp(0.0, 255.0),
                (raw[2] as f32 * self.rgb_gain[2]).clamp(0.0, 255.0),
            ]
        } else {
            [raw[0] as f32, raw[1] as f32, raw[2] as f32]
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VerifyResult {
    /// Length w * h, values are STATUS_PENDING/CORRECT/WRONG/OCCLUDED
    pub statuses: Vec<u8>,
    /// Length w * h, -1 if not wrong or unknown, else palette index of detected wrong tile
    pub detected: Vec<i32>,
    pub total_required: usize,
    pub correct_count: usize,
    pub wrong_count: usize,
    pub pending_count: usize,
}

#[derive(Debug, Clone, Default)]
pub struct VerifyTracker {
    prev_status: Vec<u8>,
    wrong_streak: Vec<u8>,
}

impl VerifyTracker {
    pub fn reset(&mut self) {
        self.prev_status.clear();
        self.wrong_streak.clear();
    }

    /// Stabilize raw single-frame statuses:
    /// - Occluded cells retain their last known status (prevents character walk-by flicker)
    /// - Wrong cells require 2 consecutive detections before flashing red
    pub fn stabilize(&mut self, raw: &mut VerifyResult, bp: &Blueprint) {
        let n = raw.statuses.len();
        if self.prev_status.len() != n {
            self.prev_status = vec![STATUS_PENDING; n];
            self.wrong_streak = vec![0; n];
        }

        let mut correct = 0usize;
        let mut wrong = 0usize;
        let mut pending = 0usize;

        for i in 0..n {
            if bp.cells.get(i).copied().unwrap_or(-1) < 0 {
                raw.statuses[i] = STATUS_PENDING;
                raw.detected[i] = -1;
                continue;
            }
            let st = raw.statuses[i];
            let final_st = match st {
                STATUS_OCCLUDED => self.prev_status[i],
                STATUS_WRONG => {
                    self.wrong_streak[i] = self.wrong_streak[i].saturating_add(1);
                    if self.wrong_streak[i] >= 2 {
                        STATUS_WRONG
                    } else {
                        self.prev_status[i]
                    }
                }
                STATUS_CORRECT => {
                    self.wrong_streak[i] = 0;
                    STATUS_CORRECT
                }
                _ => {
                    self.wrong_streak[i] = 0;
                    STATUS_PENDING
                }
            };
            raw.statuses[i] = final_st;
            if final_st != STATUS_WRONG {
                raw.detected[i] = -1;
            }
            self.prev_status[i] = final_st;

            match final_st {
                STATUS_CORRECT => correct += 1,
                STATUS_WRONG => wrong += 1,
                _ => pending += 1,
            }
        }
        raw.correct_count = correct;
        raw.wrong_count = wrong;
        raw.pending_count = pending;
    }
}

/// Convert sRGB [0..255] to CIELAB (D65)
pub fn rgb_to_lab(rgb: [f32; 3]) -> [f32; 3] {
    let lin = |c: f32| {
        let v = (c / 255.0).clamp(0.0, 1.0);
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    let r = lin(rgb[0]);
    let g = lin(rgb[1]);
    let b = lin(rgb[2]);

    let x = (0.4124564 * r + 0.3575761 * g + 0.1804375 * b) / 0.95047;
    let y = 0.2126729 * r + 0.7151522 * g + 0.0721750 * b;
    let z = (0.0193339 * r + 0.1191920 * g + 0.9503041 * b) / 1.08883;

    let f = |t: f32| {
        if t > 0.008856 {
            t.cbrt()
        } else {
            7.787 * t + 16.0 / 116.0
        }
    };
    let fx = f(x);
    let fy = f(y);
    let fz = f(z);
    [116.0 * fy - 16.0, 500.0 * (fx - fy), 200.0 * (fy - fz)]
}

#[inline]
pub fn lab_dist(a: [f32; 3], b: [f32; 3]) -> f32 {
    let dl = a[0] - b[0];
    let da = a[1] - b[1];
    let db = a[2] - b[2];
    (dl * dl + da * da + db * db).sqrt()
}

/// Sample a robust median RGB and color spread (MAD) from an RGBA8 capture buffer
/// inside the inner safe region of a cell centered around normalized (u, v).
pub fn sample_patch_rgba(
    rgba: &[u8],
    buf_rect: ScreenRect,
    cx_screen: f64,
    cy_screen: f64,
    radius_px: i32,
) -> Option<([f32; 3], f32)> {
    let bw = buf_rect.width as i32;
    let bh = buf_rect.height as i32;
    if bw <= 0 || bh <= 0 || rgba.len() < (bw * bh * 4) as usize {
        return None;
    }

    let lx = (cx_screen.round() as i32) - buf_rect.x;
    let ly = (cy_screen.round() as i32) - buf_rect.y;
    let r = radius_px.clamp(1, 6);
    let step = if r >= 4 { 2 } else { 1 };

    let mut rs = Vec::with_capacity(25);
    let mut gs = Vec::with_capacity(25);
    let mut bs = Vec::with_capacity(25);

    let mut dy = -r;
    while dy <= r {
        let py = ly + dy;
        if py >= 0 && py < bh {
            let mut dx = -r;
            while dx <= r {
                let px = lx + dx;
                if px >= 0 && px < bw {
                    let off = ((py * bw + px) * 4) as usize;
                    rs.push(rgba[off] as f32);
                    gs.push(rgba[off + 1] as f32);
                    bs.push(rgba[off + 2] as f32);
                }
                dx += step;
            }
        }
        dy += step;
    }

    if rs.is_empty() {
        return None;
    }

    let median_and_mad = |vals: &mut [f32]| -> (f32, f32) {
        vals.sort_by(|a, b| a.total_cmp(b));
        let med = vals[vals.len() / 2];
        let mut devs: Vec<f32> = vals.iter().map(|v| (v - med).abs()).collect();
        devs.sort_by(|a, b| a.total_cmp(b));
        (med, devs[devs.len() / 2])
    };

    let (mr, dr) = median_and_mad(&mut rs);
    let (mg, dg) = median_and_mad(&mut gs);
    let (mb, db) = median_and_mad(&mut bs);
    let spread = (dr + dg + db) / 3.0;
    Some(([mr, mg, mb], spread))
}

/// Evaluate every non-empty cell of `bp` against captured RGBA pixels covering `buf_rect`.
pub fn verify_frame(
    bp: &Blueprint,
    quad: &ScreenQuad,
    rgba: &[u8],
    buf_rect: ScreenRect,
    calib: &LightingCalibration,
    sensitivity: f32,
) -> Option<VerifyResult> {
    let h = Homography::from_quad(quad)?;
    let n = bp.w * bp.h;
    if bp.w == 0 || bp.h == 0 || bp.cells.len() < n {
        return None;
    }

    let ground_lab = rgb_to_lab(calib.effective_ground(bp));
    let pal_labs: Vec<[f32; 3]> = (0..bp.palette.len())
        .map(|i| rgb_to_lab(calib.effective_tile(i, bp)))
        .collect();

    // Sensitivity 0.5 (strict) .. 1.5 (lenient), default 1.0
    let sens = sensitivity.clamp(0.5, 1.5);
    let correct_thr = 21.0 * sens;
    let ground_thr = 18.0 * sens;
    let occlude_mad_thr = 32.0;

    let mut statuses = vec![STATUS_PENDING; n];
    let mut detected = vec![-1i32; n];
    let mut total_required = 0usize;
    let mut correct_count = 0usize;
    let mut wrong_count = 0usize;
    let mut pending_count = 0usize;

    let inv_w = 1.0 / (bp.w as f64);
    let inv_h = 1.0 / (bp.h as f64);

    for cy in 0..bp.h {
        let v = (cy as f64 + 0.5) * inv_h;
        for cx in 0..bp.w {
            let idx = cy * bp.w + cx;
            let target = bp.cells[idx];
            if target < 0 || (target as usize) >= pal_labs.len() {
                continue;
            }
            total_required += 1;
            let u = (cx as f64 + 0.5) * inv_w;
            let pt = h.project(u, v);

            // Estimate local cell size in screen pixels for inner-patch sampling
            let p_right = h.project(u + inv_w * 0.5, v);
            let p_down = h.project(u, v + inv_h * 0.5);
            let half_span = ((p_right.x - pt.x).hypot(p_right.y - pt.y))
                .min((p_down.x - pt.x).hypot(p_down.y - pt.y));
            let radius = ((half_span * 0.34).round() as i32).clamp(1, 5);

            let Some((obs_rgb, spread)) = sample_patch_rgba(rgba, buf_rect, pt.x, pt.y, radius)
            else {
                statuses[idx] = STATUS_OCCLUDED;
                pending_count += 1;
                continue;
            };

            if spread > occlude_mad_thr {
                statuses[idx] = STATUS_OCCLUDED;
                pending_count += 1;
                continue;
            }

            let obs_lab = rgb_to_lab(obs_rgb);
            let d_ground = lab_dist(obs_lab, ground_lab);
            let d_target = lab_dist(obs_lab, pal_labs[target as usize]);

            // Best palette candidate
            let mut best_i = target as usize;
            let mut d_best = d_target;
            for (pi, &plab) in pal_labs.iter().enumerate() {
                let d = lab_dist(obs_lab, plab);
                if d < d_best {
                    d_best = d;
                    best_i = pi;
                }
            }

            if d_target <= correct_thr && d_target <= d_ground + 2.5 && d_target <= d_best + 4.5 {
                statuses[idx] = STATUS_CORRECT;
                correct_count += 1;
            } else if d_ground <= ground_thr && d_ground < d_target {
                statuses[idx] = STATUS_PENDING;
                pending_count += 1;
            } else if (best_i != target as usize && d_best + 5.0 < d_target && d_best <= correct_thr * 1.25)
                || (d_ground > ground_thr + 8.0 && d_target > correct_thr + 6.0)
            {
                statuses[idx] = STATUS_WRONG;
                detected[idx] = if best_i != target as usize {
                    best_i as i32
                } else {
                    -1
                };
                wrong_count += 1;
            } else {
                statuses[idx] = STATUS_PENDING;
                pending_count += 1;
            }
        }
    }

    Some(VerifyResult {
        statuses,
        detected,
        total_required,
        correct_count,
        wrong_count,
        pending_count,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{PaletteItem, Point2D};

    fn sample_bp() -> Blueprint {
        Blueprint {
            v: 1,
            w: 2,
            h: 2,
            ground_rgb: [110, 175, 72], // grass green
            palette: vec![
                PaletteItem {
                    id: "white".into(),
                    code: "A".into(),
                    name: "白石砖".into(),
                    rgb: [235, 232, 224],
                    kind: "road".into(),
                    count: 2,
                },
                PaletteItem {
                    id: "red".into(),
                    code: "B".into(),
                    name: "红砖".into(),
                    rgb: [200, 68, 58],
                    kind: "road".into(),
                    count: 1,
                },
            ],
            // [0]=A(white), [1]=B(red), [2]=A(white), [3]=-1(empty)
            cells: vec![0, 1, 0, -1],
            stamps: None,
        }
    }

    fn fill_cell(rgba: &mut [u8], bw: usize, cx: usize, cy: usize, cell_px: usize, rgb: [u8; 3]) {
        for y in cy * cell_px..(cy + 1) * cell_px {
            for x in cx * cell_px..(cx + 1) * cell_px {
                let off = (y * bw + x) * 4;
                rgba[off] = rgb[0];
                rgba[off + 1] = rgb[1];
                rgba[off + 2] = rgb[2];
                rgba[off + 3] = 255;
            }
        }
    }

    #[test]
    fn verifies_pending_correct_and_wrong_tiles() {
        let bp = sample_bp();
        let cell_px = 40;
        let bw = bp.w * cell_px;
        let bh = bp.h * cell_px;
        let mut rgba = vec![0u8; bw * bh * 4];
        // Cell (0,0): placed white -> CORRECT
        fill_cell(&mut rgba, bw, 0, 0, cell_px, [232, 228, 220]);
        // Cell (1,0): placed white instead of red -> WRONG (detected A=0)
        fill_cell(&mut rgba, bw, 1, 0, cell_px, [235, 230, 222]);
        // Cell (0,1): still grass -> PENDING
        fill_cell(&mut rgba, bw, 0, 1, cell_px, [112, 174, 70]);
        // Cell (1,1): empty cell -> ignored
        fill_cell(&mut rgba, bw, 1, 1, cell_px, [110, 175, 72]);

        let quad = [
            Point2D { x: 0.0, y: 0.0 },
            Point2D { x: bw as f64, y: 0.0 },
            Point2D { x: bw as f64, y: bh as f64 },
            Point2D { x: 0.0, y: bh as f64 },
        ];
        let rect = ScreenRect {
            x: 0,
            y: 0,
            width: bw as u32,
            height: bh as u32,
        };
        let res = verify_frame(&bp, &quad, &rgba, rect, &LightingCalibration::new(), 1.0).unwrap();
        assert_eq!(res.total_required, 3);
        assert_eq!(res.statuses[0], STATUS_CORRECT);
        assert_eq!(res.statuses[1], STATUS_WRONG);
        assert_eq!(res.detected[1], 0);
        assert_eq!(res.statuses[2], STATUS_PENDING);
        assert_eq!(res.correct_count, 1);
        assert_eq!(res.wrong_count, 1);
        assert_eq!(res.pending_count, 1);
    }

    #[test]
    fn lighting_calibration_handles_sunset_tint() {
        let bp = sample_bp();
        let cell_px = 40;
        let bw = bp.w * cell_px;
        let bh = bp.h * cell_px;
        let mut rgba = vec![0u8; bw * bh * 4];

        // Warm sunset tint: R * 1.05, G * 0.78, B * 0.62
        let tint = |rgb: [u8; 3]| {
            [
                (rgb[0] as f32 * 1.05).min(255.0) as u8,
                (rgb[1] as f32 * 0.78) as u8,
                (rgb[2] as f32 * 0.62) as u8,
            ]
        };

        let sunset_white = tint([235, 232, 224]);
        let sunset_red = tint([200, 68, 58]);
        let sunset_grass = tint([110, 175, 72]);

        fill_cell(&mut rgba, bw, 0, 0, cell_px, sunset_white);
        fill_cell(&mut rgba, bw, 1, 0, cell_px, sunset_red);
        fill_cell(&mut rgba, bw, 0, 1, cell_px, sunset_grass);
        fill_cell(&mut rgba, bw, 1, 1, cell_px, sunset_grass);

        let mut calib = LightingCalibration::new();
        calib.set_ground(sunset_grass);
        calib.set_tile_sample(0, sunset_white, &bp); // calibrate only white; red adapts via rgb_gain!

        let quad = [
            Point2D { x: 0.0, y: 0.0 },
            Point2D { x: bw as f64, y: 0.0 },
            Point2D { x: bw as f64, y: bh as f64 },
            Point2D { x: 0.0, y: bh as f64 },
        ];
        let rect = ScreenRect {
            x: 0,
            y: 0,
            width: bw as u32,
            height: bh as u32,
        };
        let res = verify_frame(&bp, &quad, &rgba, rect, &calib, 1.0).unwrap();
        assert_eq!(res.statuses[0], STATUS_CORRECT);
        assert_eq!(res.statuses[1], STATUS_CORRECT);
        assert_eq!(res.statuses[2], STATUS_PENDING);
    }

    #[test]
    fn tracker_debounces_single_frame_wrong_and_occlusion() {
        let bp = sample_bp();
        let mut tracker = VerifyTracker::default();

        // Frame 1: cell 0 correct, cell 1 wrong once (should stay pending)
        let mut f1 = VerifyResult {
            statuses: vec![STATUS_CORRECT, STATUS_WRONG, STATUS_PENDING, STATUS_PENDING],
            detected: vec![-1, 0, -1, -1],
            total_required: 3,
            correct_count: 1,
            wrong_count: 1,
            pending_count: 1,
        };
        tracker.stabilize(&mut f1, &bp);
        assert_eq!(f1.statuses[0], STATUS_CORRECT);
        assert_eq!(f1.statuses[1], STATUS_PENDING);

        // Frame 2: cell 0 occluded (stays correct!), cell 1 wrong second time (now WRONG)
        let mut f2 = VerifyResult {
            statuses: vec![STATUS_OCCLUDED, STATUS_WRONG, STATUS_PENDING, STATUS_PENDING],
            detected: vec![-1, 0, -1, -1],
            total_required: 3,
            correct_count: 0,
            wrong_count: 1,
            pending_count: 2,
        };
        tracker.stabilize(&mut f2, &bp);
        assert_eq!(f2.statuses[0], STATUS_CORRECT);
        assert_eq!(f2.statuses[1], STATUS_WRONG);
        assert_eq!(f2.detected[1], 0);
    }
}
