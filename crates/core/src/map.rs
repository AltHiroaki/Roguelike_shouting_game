use crate::consts::{ARENA_H, ARENA_W, GRID};
use crate::math::{v2, V2};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MapKind {
    Plains,
    Corridor,
    Fortress,
}

impl MapKind {
    pub const ALL: [MapKind; 3] = [MapKind::Plains, MapKind::Corridor, MapKind::Fortress];

    pub fn name(self) -> &'static str {
        match self {
            MapKind::Plains => "平原",
            MapKind::Corridor => "通路",
            MapKind::Fortress => "要塞",
        }
    }
    pub fn from_index(i: u8) -> Option<MapKind> {
        MapKind::ALL.get(i as usize).copied()
    }

    pub fn walls(self) -> Vec<Wall> {
        let (cx, cy, g) = (ARENA_W / 2.0, ARENA_H / 2.0, GRID);
        let mut w = Vec::new();
        match self {
            MapKind::Plains => {
                w.push(Wall::new(cx - 150.0, cy - 100.0, cx - 150.0, cy + 100.0));
                w.push(Wall::new(cx + 150.0, cy - 100.0, cx + 150.0, cy + 100.0));
                w.push(Wall::new(cx - 50.0, cy - 150.0, cx + 50.0, cy - 150.0));
                w.push(Wall::new(cx - 50.0, cy + 150.0, cx + 50.0, cy + 150.0));
                let o = g * 3.5;
                add_rect(&mut w, o, o, g / 2.0, g / 2.0);
                add_rect(&mut w, ARENA_W - o, ARENA_H - o, g / 2.0, g / 2.0);
            }
            MapKind::Corridor => {
                let gap = 160.0;
                w.push(Wall::new(cx - gap, 0.0, cx - gap, cy + 50.0));
                w.push(Wall::new(cx + gap, 0.0, cx + gap, cy + 50.0));
                w.push(Wall::new(cx, cy - 50.0, cx, ARENA_H));
                w.push(Wall::new(0.0, cy, 150.0, cy));
                w.push(Wall::new(ARENA_W - 150.0, cy, ARENA_W, cy));
            }
            MapKind::Fortress => {
                add_rect(&mut w, cx, cy, 120.0, 90.0);
                let (ox, oy) = (g * 4.5, g * 2.0);
                for (sx, sy) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                    add_rect(&mut w, cx + sx * ox, cy + sy * oy, 30.0, 30.0);
                }
                w.push(Wall::new(0.0, g * 2.0, g, g * 2.0));
                w.push(Wall::new(ARENA_W - g, ARENA_H - g * 2.0, ARENA_W, ARENA_H - g * 2.0));
            }
        }
        w
    }
}

/// 水平または垂直な線分の壁。`a` は `b` より左上にある。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wall {
    pub a: V2,
    pub b: V2,
}

impl Wall {
    fn new(x1: f32, y1: f32, x2: f32, y2: f32) -> Wall {
        debug_assert!(x1 == x2 || y1 == y2, "壁は水平か垂直のみ");
        Wall { a: v2(x1.min(x2), y1.min(y2)), b: v2(x1.max(x2), y1.max(y2)) }
    }
    pub fn is_horizontal(&self) -> bool {
        self.a.y == self.b.y
    }
    pub fn closest_point(&self, p: V2) -> V2 {
        v2(p.x.clamp(self.a.x, self.b.x), p.y.clamp(self.a.y, self.b.y))
    }
}

fn add_rect(out: &mut Vec<Wall>, cx: f32, cy: f32, rx: f32, ry: f32) {
    out.push(Wall::new(cx - rx, cy - ry, cx + rx, cy - ry));
    out.push(Wall::new(cx + rx, cy - ry, cx + rx, cy + ry));
    out.push(Wall::new(cx - rx, cy + ry, cx + rx, cy + ry));
    out.push(Wall::new(cx - rx, cy - ry, cx - rx, cy + ry));
}

/// 半径`r`の円がアリーナの外や壁に重なるか
pub fn blocked(walls: &[Wall], p: V2, r: f32) -> bool {
    p.x < r
        || p.x > ARENA_W - r
        || p.y < r
        || p.y > ARENA_H - r
        || walls.iter().any(|w| (p - w.closest_point(p)).len_sq() < r * r)
}
