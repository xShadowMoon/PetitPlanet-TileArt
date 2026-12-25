pub mod follow;
pub mod geom;
pub mod img;
pub mod locate;
pub mod mark;
mod motif;
pub mod pins;
mod real;
pub mod snap;
pub mod terrain;
pub mod track;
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
    /// 16x16 贴图的 RGB 字节，用来认砖；没有就只按 rgb
    #[serde(default)]
    pub px: Vec<u8>,
    /// 贴图地址，只给界面显示用
    #[serde(default)]
    pub tex: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StampItem {
    pub code: String,
    pub name: String,
    #[serde(default)]
    pub rot: i32,
    #[serde(default)]
    pub tex: String,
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
    /// 蓝图没用到的其他路面，铺错时用来说出铺成了什么
    #[serde(default)]
    pub others: Vec<PaletteItem>,
    /// 有这个就是改地形，不是铺砖
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub terrain: Option<terrain::Terrain>,
}

fn default_version() -> u32 {
    1
}
