pub mod homography;
pub mod verify;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PaletteItem {
    pub id: String,
    pub code: String,
    pub name: String,
    pub rgb: [u8; 3],
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StampItem {
    pub code: String,
    pub name: String,
    #[serde(default)]
    pub rot: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Blueprint {
    #[serde(default = "default_version")]
    pub v: u32,
    pub w: usize,
    pub h: usize,
    pub ground_rgb: [u8; 3],
    pub palette: Vec<PaletteItem>,
    /// Flat length w * h; -1 = empty/ground, >= 0 = index into palette
    pub cells: Vec<i32>,
    #[serde(default)]
    pub stamps: Option<Vec<Option<StampItem>>>,
}

fn default_version() -> u32 {
    1
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct Point2D {
    pub x: f64,
    pub y: f64,
}

/// Screen-space quadrilateral corners in clockwise order:
/// [top-left, top-right, bottom-right, bottom-left]
pub type ScreenQuad = [Point2D; 4];

/// Bounding box in physical screen pixels (left, top, width, height)
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct ScreenRect {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}
