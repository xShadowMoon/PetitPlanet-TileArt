use crate::homography::Homography;
use crate::{Blueprint, ScreenQuad, ScreenRect};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Per-cell verification classification
/// 0 = Pending (empty / grass / snow ground), 1 = Correct, 2 = Wrong, 3 = Occluded
pub const STATUS_PENDING: u8 = 0;
pub const STATUS_CORRECT: u8 = 1;
pub const STATUS_WRONG: u8 = 2;
pub const STATUS_OCCLUDED: u8 = 3;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LightingCalibration {
    /// Observed screen RGB of empty ground/grass/snow under current game lighting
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

    /// Record a live screen RGB sample for empty ground/grass/snow.
    pub fn set_ground(&mut self, rgb: [u8; 3]) {
        self.ground_rgb = Some([rgb[0] as f32, rgb[1] as f32, rgb[2] as f32]);
    }

    /// Record a live screen RGB sample for a specific palette tile and recompute global
    /// white-balance gain so all other palette colors adapt to daytime/sunset/night lighting.
    pub fn set_tile_sample(&mut self, tile_idx: usize, observed: [u8; 3], blueprint: &Blueprint) {
        let obs = [observed[0] as f32, observed[1] as f32, observed[2] as f32];
        self.tile_overrides.insert(tile_idx, obs);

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

    /// Stabilize raw single-frame statuses across active rows [row_start, row_end):
    /// - Occluded cells retain their last known status
    /// - Wrong cells require 2 consecutive detections before flashing red
    pub fn stabilize_slice(
        &mut self,
        raw: &mut VerifyResult,
        bp: &Blueprint,
        row_start: usize,
        row_end: usize,
    ) {
        let n = raw.statuses.len();
        if self.prev_status.len() != n {
            self.prev_status = vec![STATUS_PENDING; n];
            self.wrong_streak = vec![0; n];
        }

        let r0 = row_start.min(bp.h);
        let r1 = row_end.min(bp.h);
        let mut correct = 0usize;
        let mut wrong = 0usize;
        let mut pending = 0usize;

        for cy in 0..bp.h {
            let in_slice = cy >= r0 && cy < r1;
            for cx in 0..bp.w {
                let i = cy * bp.w + cx;
                if !in_slice || bp.cells.get(i).copied().unwrap_or(-1) < 0 {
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
        }
        raw.correct_count = correct;
        raw.wrong_count = wrong;
        raw.pending_count = pending;
    }

    pub fn stabilize(&mut self, raw: &mut VerifyResult, bp: &Blueprint) {
        self.stabilize_slice(raw, bp, 0, bp.h);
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

/// Sample a robust mean RGB from a square patch around `(cx_screen, cy_screen)` for
/// interactive calibration clicks (uses wider patch so patterned tiles like polka-dot or
/// floral tiles report their true average tile color, not just the center dot).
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
    let r = radius_px.clamp(1, 24);
    let step = (r / 3).max(1);

    let mut samples: Vec<[f32; 3]> = Vec::with_capacity(49);
    let mut dy = -r;
    while dy <= r {
        let py = ly + dy;
        if py >= 0 && py < bh {
            let mut dx = -r;
            while dx <= r {
                let px = lx + dx;
                if px >= 0 && px < bw {
                    let off = ((py * bw + px) * 4) as usize;
                    samples.push([
                        rgba[off] as f32,
                        rgba[off + 1] as f32,
                        rgba[off + 2] as f32,
                    ]);
                }
                dx += step;
            }
        }
        dy += step;
    }
    aggregate_trimmed_mean(&samples)
}

/// Sample a 5x5 grid across the inner 76% of a perspective-warped tile cell.
/// Crucial for Petit Planet patterned tiles (e.g. pink/blue tiles with a large white
/// center circle, floral tiles, bordered stone tiles) whose center alone does not reflect
/// the tile's palette RGB.
fn sample_cell_homography(
    h: &Homography,
    u0: f64,
    v0: f64,
    du: f64,
    dv: f64,
    rgba: &[u8],
    buf_rect: ScreenRect,
) -> Option<[f32; 3]> {
    let bw = buf_rect.width as i32;
    let bh = buf_rect.height as i32;
    if bw <= 0 || bh <= 0 || rgba.len() < (bw * bh * 4) as usize {
        return None;
    }

    // 5x5 grid spanning [0.12 .. 0.88] of the cell along both axes (avoids seam lines)
    const OFFSETS: [f64; 5] = [0.12, 0.31, 0.50, 0.69, 0.88];
    let mut samples: Vec<[f32; 3]> = Vec::with_capacity(25);
    for &oy in &OFFSETS {
        let v = v0 + oy * dv;
        for &ox in &OFFSETS {
            let u = u0 + ox * du;
            let pt = h.project(u, v);
            let px = (pt.x.round() as i32) - buf_rect.x;
            let py = (pt.y.round() as i32) - buf_rect.y;
            if px >= 0 && px < bw && py >= 0 && py < bh {
                let off = ((py * bw + px) * 4) as usize;
                samples.push([
                    rgba[off] as f32,
                    rgba[off + 1] as f32,
                    rgba[off + 2] as f32,
                ]);
            }
        }
    }
    aggregate_trimmed_mean(&samples).map(|(rgb, _)| rgb)
}

fn aggregate_trimmed_mean(samples: &[[f32; 3]]) -> Option<([f32; 3], f32)> {
    if samples.is_empty() {
        return None;
    }
    // Sort by luminance and trim top/bottom 10% (drops cursor tip / tiny glints while keeping true tile pattern mean)
    let mut indexed: Vec<(f32, [f32; 3])> = samples
        .iter()
        .map(|&rgb| (0.299 * rgb[0] + 0.587 * rgb[1] + 0.114 * rgb[2], rgb))
        .collect();
    indexed.sort_by(|a, b| a.0.total_cmp(&b.0));

    let trim = if indexed.len() >= 10 {
        indexed.len() / 10
    } else {
        0
    };
    let slice = &indexed[trim..indexed.len() - trim];
    let denom = slice.len() as f32;
    let mut sum = [0.0f32; 3];
    for &(_, rgb) in slice {
        sum[0] += rgb[0];
        sum[1] += rgb[1];
        sum[2] += rgb[2];
    }
    let mean = [sum[0] / denom, sum[1] / denom, sum[2] / denom];
    let mut spread = 0.0f32;
    for &(_, rgb) in slice {
        spread += ((rgb[0] - mean[0]).abs() + (rgb[1] - mean[1]).abs() + (rgb[2] - mean[2]).abs())
            / 3.0;
    }
    Some((mean, spread / denom))
}

/// Evaluate every non-empty cell inside `[row_start, row_end)` where `quad` maps the
/// active slice `[0..bp.w) x [row_start..row_end)` onto the screen.
pub fn verify_frame_slice(
    bp: &Blueprint,
    quad: &ScreenQuad,
    row_start: usize,
    row_end: usize,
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
    let r0 = row_start.min(bp.h);
    let r1 = row_end.min(bp.h);
    if r1 <= r0 {
        return None;
    }
    let slice_h = r1 - r0;

    let ground_lab = rgb_to_lab(calib.effective_ground(bp));
    let pal_labs: Vec<[f32; 3]> = (0..bp.palette.len())
        .map(|i| rgb_to_lab(calib.effective_tile(i, bp)))
        .collect();

    let sens = sensitivity.clamp(0.5, 1.5);
    let correct_thr = 22.0 * sens;
    let ground_thr = 19.0 * sens;

    let mut statuses = vec![STATUS_PENDING; n];
    let mut detected = vec![-1i32; n];
    let mut total_required = 0usize;
    let mut correct_count = 0usize;
    let mut wrong_count = 0usize;
    let mut pending_count = 0usize;

    let du = 1.0 / (bp.w as f64);
    let dv = 1.0 / (slice_h as f64);

    for (local_y, cy) in (r0..r1).enumerate() {
        let v0 = (local_y as f64) * dv;
        for cx in 0..bp.w {
            let idx = cy * bp.w + cx;
            let target = bp.cells[idx];
            if target < 0 || (target as usize) >= pal_labs.len() {
                continue;
            }
            total_required += 1;
            let u0 = (cx as f64) * du;

            let Some(obs_rgb) = sample_cell_homography(&h, u0, v0, du, dv, rgba, buf_rect) else {
                statuses[idx] = STATUS_OCCLUDED;
                pending_count += 1;
                continue;
            };

            let obs_lab = rgb_to_lab(obs_rgb);
            let d_ground = lab_dist(obs_lab, ground_lab);
            let d_target = lab_dist(obs_lab, pal_labs[target as usize]);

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
            } else if (best_i != target as usize
                && d_best + 5.0 < d_target
                && d_best <= correct_thr * 1.25)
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

/// Convenience wrapper verifying all rows `[0, bp.h)`.
pub fn verify_frame(
    bp: &Blueprint,
    quad: &ScreenQuad,
    rgba: &[u8],
    buf_rect: ScreenRect,
    calib: &LightingCalibration,
    sensitivity: f32,
) -> Option<VerifyResult> {
    verify_frame_slice(bp, quad, 0, bp.h, rgba, buf_rect, calib, sensitivity)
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
            ground_rgb: [110, 175, 72],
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
        fill_cell(&mut rgba, bw, 0, 0, cell_px, [232, 228, 220]);
        fill_cell(&mut rgba, bw, 1, 0, cell_px, [235, 230, 222]);
        fill_cell(&mut rgba, bw, 0, 1, cell_px, [112, 174, 70]);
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
    }

    #[test]
    fn recognizes_real_petit_planet_white_dot_patterned_tiles() {
        // Real game tiles (like blue/pink polka-dot tiles) have a large white circle in the center!
        // Whole-cell 5x5 sampling must distinguish blue-dot vs pink-dot accurately.
        let bp = Blueprint {
            v: 1,
            w: 2,
            h: 1,
            ground_rgb: [220, 226, 212], // snowy ground
            palette: vec![
                PaletteItem {
                    id: "blue_dot".into(),
                    code: "A".into(),
                    name: "蓝点砖".into(),
                    rgb: [120, 165, 200], // average of blue outer + white center dot
                    kind: "road".into(),
                    count: 1,
                },
                PaletteItem {
                    id: "pink_dot".into(),
                    code: "B".into(),
                    name: "粉点砖".into(),
                    rgb: [236, 146, 178], // average of pink outer + white center dot
                    kind: "road".into(),
                    count: 1,
                },
            ],
            cells: vec![0, 1],
            stamps: None,
        };
        let cell_px = 60;
        let bw = 2 * cell_px;
        let bh = cell_px;
        let mut rgba = vec![0u8; bw * bh * 4];

        let draw_dot_tile = |rgba: &mut [u8], cx: usize, outer: [u8; 3]| {
            let x0 = cx * cell_px;
            let c = (cell_px as f32) * 0.5;
            let rad = (cell_px as f32) * 0.28;
            for y in 0..cell_px {
                for x in 0..cell_px {
                    let dist = ((x as f32 - c).hypot(y as f32 - c));
                    let rgb = if dist < rad { [242, 242, 240] } else { outer };
                    let off = (y * bw + x0 + x) * 4;
                    rgba[off] = rgb[0];
                    rgba[off + 1] = rgb[1];
                    rgba[off + 2] = rgb[2];
                    rgba[off + 3] = 255;
                }
            }
        };

        draw_dot_tile(&mut rgba, 0, [74, 134, 184]); // blue outer + white center dot
        draw_dot_tile(&mut rgba, 1, [236, 110, 156]); // pink outer + white center dot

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
        assert_eq!(res.statuses[0], STATUS_CORRECT);
        assert_eq!(res.statuses[1], STATUS_CORRECT);
    }

    #[test]
    fn verifies_row_slice_independently() {
        let bp = sample_bp();
        let cell_px = 40;
        let bw = bp.w * cell_px;
        let bh = cell_px; // only 1 row (row 1) mapped to quad!
        let mut rgba = vec![0u8; bw * bh * 4];
        // Row 1 has cells [0 (white), -1 (empty)]; place white at (0,0) of slice
        fill_cell(&mut rgba, bw, 0, 0, cell_px, [234, 230, 224]);
        fill_cell(&mut rgba, bw, 1, 0, cell_px, [110, 175, 72]);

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
        let res = verify_frame_slice(&bp, &quad, 1, 2, &rgba, rect, &LightingCalibration::new(), 1.0).unwrap();
        assert_eq!(res.total_required, 1);
        assert_eq!(res.statuses[2], STATUS_CORRECT);
        assert_eq!(res.correct_count, 1);
    }

    #[test]
    fn lighting_calibration_handles_sunset_tint() {
        let bp = sample_bp();
        let cell_px = 40;
        let bw = bp.w * cell_px;
        let bh = bp.h * cell_px;
        let mut rgba = vec![0u8; bw * bh * 4];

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
        calib.set_tile_sample(0, sunset_white, &bp);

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
