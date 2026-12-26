//! 地形蓝图：每格现在第几层、要改到第几层。
//!
//! 实机截图量过：地面高一层正好等于一格宽；地形格比铺砖的格子错开半格（崖壁都落在半格线上）。
//! 用「山体」工具时，游戏画的线就是地形格，不用错开。
//! 每格用一个字节记：'0'~'9' 是第几层的地，'a'~'j' 是第几层的水。0 是岛上最低的地（游戏里的第 1 层）。

use crate::geom::{Camera, H3};
use crate::locate::nearest;
use crate::mark::{self, lift, storey, Patch, Prior};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

pub const TOP: i32 = 9;

/// 谷地工坊蓝图里的单个可放置物件（建筑、桥、斜坡、道路/印花、家具、装饰品、树、花、作物）
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlaceItem {
    pub id: String,
    pub name: String,
    /// 分组：road | struct | decor | plant
    pub group: String,
    /// 对象网格坐标（相对地形格偏移 +0.5）
    pub x: f64,
    pub y: f64,
    /// 旋转后的占地宽高（格）
    pub w: f64,
    pub h: f64,
    /// 所在高度层（0~9，0 为第 1 层）
    pub lv: i32,
    /// 朝向：0=南, 90=西, 180=北, 270=东
    #[serde(default)]
    pub rot: i32,
    /// 若为路面/印花且匹配本工具色板，记录对应贴图 id
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tile: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Terrain {
    pub now: String,
    pub goal: String,
    /// now 只是个大概（用的是岛原来的样子），游戏里量到几层就是几层
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub rough: bool,
    /// 游戏里能改地形的范围（那圈虚线以内是 '1'）。不知道就没有
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub area: Option<String>,
    /// 蓝图里附带的物品、装饰品、建筑、道路与植物
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub items: Vec<PlaceItem>,
}

pub fn level(c: u8) -> i32 {
    match c {
        b'0'..=b'9' => (c - b'0') as i32,
        b'a'..=b'j' => (c - b'a') as i32,
        _ => 0,
    }
}
pub fn water(c: u8) -> bool {
    c.is_ascii_lowercase()
}
pub fn valid(c: u8) -> bool {
    c.is_ascii_digit() || (b'a'..=b'j').contains(&c)
}
pub fn land(l: i32) -> u8 {
    b'0' + l.clamp(0, TOP) as u8
}

impl Terrain {
    pub fn check(&self, n: usize) -> Result<(), &'static str> {
        if self.now.len() != n || self.goal.len() != n || !self.now.bytes().chain(self.goal.bytes()).all(valid) {
            return Err("地形数据不完整");
        }
        if self.area.as_ref().is_some_and(|a| a.len() != n || !a.bytes().all(|c| c == b'0' || c == b'1')) {
            return Err("可改范围不完整");
        }
        if self.items.iter().any(|o| !o.x.is_finite() || !o.y.is_finite() || !(o.w > 0.0 && o.h > 0.0 && o.w.is_finite() && o.h.is_finite())) {
            return Err("物品蓝图数据不完整");
        }
        if self.now == self.goal && self.items.is_empty() {
            return Err("两份地形一模一样，也没有要摆的物品");
        }
        Ok(())
    }
    /// 一共要改几格、改好了几格。g 是现在的地面；和 now 对不上的格子也算要改
    pub fn count(&self, g: &[u8]) -> (usize, usize) {
        let v = || self.now.bytes().zip(self.goal.bytes()).zip(g);
        (v().filter(|((a, b), c)| a != b || b != *c).count(), v().filter(|((a, b), c)| a != b && b == *c).count())
    }
    /// 量到这一格是第 l 层，该不该信：存档准的话，只认往设计图那边改的
    pub fn plausible(&self, i: usize, l: i32) -> bool {
        let (a, b) = (level(self.now.as_bytes()[i]), level(self.goal.as_bytes()[i]));
        self.rough || (a.min(b)..=a.max(b)).contains(&l)
    }
    /// 从哪里开始看：离所有要改的格子（或物品）的中心最近的位置
    pub fn focus(&self, w: usize) -> (usize, usize) {
        let v: Vec<(f64, f64)> = self.now.bytes().zip(self.goal.bytes()).enumerate().filter(|(_, (a, b))| a != b).map(|(i, _)| ((i % w) as f64, (i / w) as f64)).collect();
        if !v.is_empty() {
            let n = v.len() as f64;
            let c = (v.iter().map(|p| p.0).sum::<f64>() / n, v.iter().map(|p| p.1).sum::<f64>() / n);
            let d = |p: &(f64, f64)| (p.0 - c.0).hypot(p.1 - c.1);
            return v.iter().min_by(|a, b| d(a).total_cmp(&d(b))).map_or((0, 0), |p| (p.0 as usize, p.1 as usize));
        }
        if !self.items.is_empty() {
            let n = self.items.len() as f64;
            let cx = self.items.iter().map(|o| o.x + o.w * 0.5 + 0.5).sum::<f64>() / n;
            let cy = self.items.iter().map(|o| o.y + o.h * 0.5 + 0.5).sum::<f64>() / n;
            return (cx.max(0.0) as usize, cy.max(0.0) as usize);
        }
        (w / 2, self.now.len() / w.max(1) / 2)
    }
}

/// 地面的高低。base 是蓝图贴着的那块地是第几层
#[derive(Debug, Clone)]
pub struct Relief {
    w: usize,
    h: usize,
    cells: Arc<Vec<u8>>,
    pub base: i32,
    low: i32,
    high: i32,
}

impl Relief {
    pub fn new(w: usize, h: usize, cells: Arc<Vec<u8>>, base: i32) -> Relief {
        let l = || cells.iter().map(|c| level(*c));
        let (low, high) = (l().min().unwrap_or(0), l().max().unwrap_or(0));
        Relief { w, h, cells, base, low, high }
    }
    /// 这一格第几层；岛外算没有
    pub fn at(&self, x: f64, y: f64) -> Option<i32> {
        (x >= 0.0 && y >= 0.0 && x < self.w as f64 && y < self.h as f64).then(|| level(self.cells[y as usize * self.w + x as usize]))
    }
    /// 准备好从画面找地面。cam 是镜头，fix 是蓝图格子 -> 镜头用的地面坐标
    pub fn planes(&self, cam: &Camera, fix: &H3, w: f64, h: f64) -> Planes<'_> {
        let v = (self.low..=self.high).rev().filter_map(|l| Some((l, lift(cam, (l - self.base) as f64).h3(w, h).mul(fix).inv()?))).collect();
        Planes { r: self, v }
    }
}

pub struct Planes<'a> {
    r: &'a Relief,
    v: Vec<(i32, H3)>,
}

/// 画面上一点落在哪
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hit {
    /// 蓝图格子坐标
    pub at: (f64, f64),
    pub level: i32,
    /// 落在崖壁上，不是格子的顶面
    pub side: bool,
}

impl Planes<'_> {
    /// 从最高一层往下找，先碰到的就是看得见的那块地
    pub fn hit(&self, p: (f64, f64)) -> Option<Hit> {
        self.v.iter().find_map(|(l, i)| {
            let q = i.at(p.0, p.1);
            let z = self.r.at(q.0, q.1)?;
            (z >= *l).then_some(Hit { at: q, level: *l, side: z > *l })
        })
    }
}

/// 鼠标那里的方框说明了什么
#[derive(Debug, Clone, Copy)]
pub struct Sight {
    /// 贴住的那套格子里的哪一格
    pub cell: (f64, f64),
    /// 第几层
    pub level: i32,
    /// 这一格换算到蓝图贴着的那层，拿来修准位置
    pub low: Camera,
    /// 绿框：能放东西，说明这一格底下是平的
    pub green: bool,
}

/// 看鼠标那里的方框落在哪一格、第几层。hw 是蓝图的位置，off 是地形格和贴住的格子错开多少，
/// want 是存档说那里比贴着的那层高几层；wide 是再往旁边找找
#[allow(clippy::too_many_arguments)]
pub fn sight(p: &Patch, hw: &H3, off: f64, base: i32, want: i32, wide: bool, w: f64, h: f64) -> Option<Sight> {
    let (cam, _) = Camera::from_h3(&hw.mul(&H3::translate(off, off)), w, h)?;
    let span = -base..=TOP - base;
    // 先看它是不是就在存档说的那一层，再看上下两层
    let near = [0, 1, -1, 2, -2].into_iter().map(|d| want + d).filter(|z| span.contains(z)).find_map(|z| Some(mark::near(p, &lift(&cam, z as f64))?.1));
    let m = near.or_else(|| wide.then(|| mark::seek(p, Prior { pitch: cam.pitch, sd: 0.1 }).into_iter().find(|m| m.strong())).flatten())?;
    let mid = m.cam.h3(w, h).at(0.5, 0.5);
    let z = storey(&m.cam, &cam, mid, span, w, h)?;
    let q = lift(&cam, z as f64).h3(w, h).inv()?.at(mid.0, mid.1);
    let cell = (q.0.floor(), q.1.floor());
    let far = (q.0 - cell.0 - 0.5).abs().max((q.1 - cell.1 - 0.5).abs());
    (far <= 0.34).then_some(Sight { cell, level: base + z, low: lift(&m.cam, -z as f64), green: m.hue == 0 })
}

/// 在画面 at 那里认出了格子 cam，把蓝图贴上去。原来就贴着（held）的话，换到高处低处来贴也认得还是原来那一格。
/// 返回新的位置，和这层比原来贴着的高几层（说不准就是 None）
#[allow(clippy::too_many_arguments)]
pub fn moor(cam: &Camera, hw: &H3, off: f64, base: i32, held: bool, at: (f64, f64), w: f64, h: f64) -> (H3, Option<i32>) {
    let lat = hw.mul(&H3::translate(off, off));
    let up = Camera::from_h3(&lat, w, h).filter(|_| held).and_then(|(old, _)| {
        let z = storey(cam, &old, at, -base..=TOP - base, w, h)?;
        Some((lift(&old, z as f64).h3(w, h), z))
    });
    let from = up.map_or(lat, |u| u.0);
    let mid = from.inv().map_or((0.0, 0.0), |i| i.at(at.0, at.1));
    (nearest(&cam.h3(w, h), &from, mid).mul(&H3::translate(-off, -off)), up.map(|u| u.1))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picks_what_you_see() {
        // 中间一块 3 层高的台子，其余 1 层
        let (w, h) = (20usize, 16usize);
        let cells: Vec<u8> = (0..w * h).map(|i| if (8..12).contains(&(i % w)) && (6..9).contains(&(i / w)) { b'3' } else { b'1' }).collect();
        let cam = Camera { pitch: 0.95, yaw: 0.1, dist: 28.0, tx: 10.0, ty: 8.0 };
        for base in [1, 3] {
            // 贴在哪一层都应该指到同一格
            let c = lift(&cam, (base - 1) as f64);
            let r = Relief::new(w, h, Arc::new(cells.clone()), base);
            let p = r.planes(&c, &H3::IDENTITY, 1280.0, 720.0);
            let see = |x: f64, y: f64, l: i32| lift(&cam, (l - 1) as f64).h3(1280.0, 720.0).at(x, y);
            let t = p.hit(see(9.5, 7.5, 3)).unwrap();
            assert_eq!((t.at.0.floor(), t.at.1.floor(), t.level, t.side), (9.0, 7.0, 3, false));
            let g = p.hit(see(4.5, 12.5, 1)).unwrap();
            assert_eq!((g.at.0.floor(), g.at.1.floor(), g.level, g.side), (4.0, 12.0, 1, false));
            // 台子正后方那格被挡住，指到的是台子
            assert_eq!(p.hit(see(9.5, 5.7, 1)).unwrap().level, 3);
            // 台子朝镜头这面的崖壁
            assert!(p.hit(see(9.5, 8.99, 2)).unwrap().side);
        }
    }

    #[test]
    fn checks_and_focus() {
        let t = Terrain { now: "1111111111".into(), goal: "11111113b1".into(), rough: false, area: None, items: vec![] };
        assert_eq!(t.count(b"1111111111"), (2, 0));
        assert_eq!(t.count(b"2111111311"), (3, 1)); // 第 1 格实际上高一层，也要改
        assert!(t.plausible(7, 2) && !t.plausible(7, 5) && Terrain { rough: true, ..t.clone() }.plausible(7, 5));
        assert!(t.check(10).is_ok() && t.check(9).is_err());
        assert!(Terrain { now: "11".into(), goal: "11".into(), rough: false, area: None, items: vec![] }.check(2).is_err());
        assert!(Terrain { now: "1x".into(), goal: "11".into(), rough: false, area: None, items: vec![] }.check(2).is_err());
        assert_eq!(t.focus(5).1, 1);
        for (area, ok) in [("1111111111", true), ("111", false), ("11111x1111", false)] {
            assert_eq!(Terrain { area: Some(area.into()), ..t.clone() }.check(10).is_ok(), ok);
        }
        // 纯摆物品蓝图（地形不变，只有物品）也必须合法，且聚焦到物品中心
        let flat = Terrain {
            now: "1111111111".into(),
            goal: "1111111111".into(),
            rough: false,
            area: None,
            items: vec![PlaceItem { id: "building-myhouse".into(), name: "温馨小别墅".into(), group: "struct".into(), x: 2.0, y: 0.0, w: 2.0, h: 1.0, lv: 1, rot: 0, tile: None }],
        };
        assert!(flat.check(10).is_ok());
        assert_eq!(flat.focus(5), (3, 1));
        assert!(water(b'b') && level(b'b') == 1 && !water(b'3') && land(3) == b'3');
    }
}
