//! The cell map (`CMap`, `CMap_Cell`, `CMap_Mapwho`).

use super::math::{DIR_DELTAS, V3, js_round};

/// `CMap_Cell.mCollide_*`.
pub mod cf {
    pub const NONE: u32 = 0;
    pub const SOLID: u32 = 1;
    pub const LEDGE: u32 = 2;
    pub const CREATURE: u32 = 32;
    pub const PLAYER: u32 = 64;
    pub const OBJECT: u32 = 128;
    pub const EDGE_OF_MAP: u32 = 256;
    pub const STATIC_IMPASSABLE: u32 = LEDGE | SOLID;
    pub const NON_MOVABLE: u32 = STATIC_IMPASSABLE | CREATURE | OBJECT | PLAYER;
    pub const NO_SPAWN: u32 = CREATURE | OBJECT;
    pub const NAVIGATION: u32 = STATIC_IMPASSABLE | OBJECT;
}

pub type CellId = usize;

/// Axis-aligned rectangle in cell units (`flash.geom.Rectangle`).
#[derive(Clone, Copy, Debug)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl Rect {
    pub fn around(p: V3, r: f64) -> Rect {
        Rect { x: p.x - r, y: p.y - r, w: r * 2.0, h: r * 2.0 }
    }
}

#[derive(Clone, Debug)]
pub struct Grid {
    pub w: i32,
    pub h: i32,
    pub collide: Vec<u32>,
    /// Things registered in each cell (mapwho), in insertion order.
    pub objects: Vec<Vec<u32>>,
    /// Flow-field distance (`nDist`) and the session that wrote it (`nID`).
    pub nav_dist: Vec<i32>,
    pub nav_stamp: Vec<u32>,
    pub nav_session: u32,
    /// Per-cell stamp used to visit each cell once per line cast (`mSessionIDCheck`).
    pub line_stamp: Vec<u32>,
    pub line_session: u32,
}

impl Grid {
    /// `CMap.InitCells`: border cells are `EdgeOfMap | Solid`.
    pub fn new(w: i32, h: i32) -> Grid {
        let n = (w.max(1) * h.max(1)) as usize;
        let mut g = Grid {
            w,
            h,
            collide: vec![cf::NONE; n],
            objects: vec![Vec::new(); n],
            nav_dist: vec![i32::MAX; n],
            nav_stamp: vec![0; n],
            nav_session: 0,
            line_stamp: vec![0; n],
            line_session: 0,
        };
        let edge = cf::EDGE_OF_MAP | cf::SOLID;
        for x in 0..w {
            g.or_flags(x, 0, edge);
            g.or_flags(x, h - 1, edge);
        }
        for y in 0..h {
            g.or_flags(0, y, edge);
            g.or_flags(w - 1, y, edge);
        }
        g
    }

    pub fn idx(&self, x: i32, y: i32) -> Option<CellId> {
        if x >= 0 && y >= 0 && x < self.w && y < self.h { Some((y * self.w + x) as usize) } else { None }
    }

    pub fn xy(&self, c: CellId) -> (i32, i32) {
        (c as i32 % self.w, c as i32 / self.w)
    }

    /// Cell containing a position (`mCells[p.mY & 0xFFFFFF][p.mX & 0xFFFFFF]`).
    pub fn cell_at(&self, p: V3) -> Option<CellId> {
        self.idx(p.x.floor() as i32, p.y.floor() as i32)
    }

    /// Collision flags; anything outside the map is the solid `mInvalidCell`.
    pub fn flags(&self, x: i32, y: i32) -> u32 {
        self.idx(x, y).map_or(cf::SOLID, |i| self.collide[i])
    }

    pub fn flags_at(&self, p: V3) -> u32 {
        self.flags(p.x.floor() as i32, p.y.floor() as i32)
    }

    pub fn or_flags(&mut self, x: i32, y: i32, f: u32) {
        if let Some(i) = self.idx(x, y) {
            self.collide[i] |= f;
        }
    }

    pub fn clear_flags(&mut self, c: CellId, f: u32) {
        self.collide[c] &= !f;
    }

    pub fn adj(&self, x: i32, y: i32, d: i32) -> (i32, i32) {
        let (dx, dy) = DIR_DELTAS[(d & 7) as usize];
        (x + dx, y + dy)
    }

    pub fn adj_flags(&self, x: i32, y: i32, d: i32) -> u32 {
        let (ax, ay) = self.adj(x, y, d);
        self.flags(ax, ay)
    }

    /// `CollideFlagsInDirection` / `NavReal_d`: a diagonal also reports the
    /// two orthogonal cells it squeezes between.
    pub fn flags_in_direction(&self, x: i32, y: i32, d: i32) -> u32 {
        let f = self.adj_flags(x, y, d);
        if d & 1 == 0 { f } else { f | self.adj_flags(x, y, d - 1) | self.adj_flags(x, y, d + 1) }
    }

    /// `CMap_Collide.MarkArea_PP`: half-open rectangle of cells.
    pub fn mark_area(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, f: u32) {
        for y in y0..y1 {
            for x in x0..x1 {
                self.or_flags(x, y, f);
            }
        }
    }

    /// `CMap.GetCellBounds`: inclusive cell range used by area queries.
    pub fn cell_bounds(&self, r: Rect) -> (i32, i32, i32, i32) {
        let left = 0.max(js_round(r.x) as i32 - 1);
        let top = 0.max(js_round(r.y) as i32 - 1);
        let right = (self.w - 1).min(js_round(r.x + r.w) as i32);
        let bottom = (self.h - 1).min(js_round(r.y + r.h) as i32);
        (left, top, right, bottom)
    }

    /// `CMap.GetCellBounds_Min`: tight inclusive cell range.
    pub fn cell_bounds_min(&self, r: Rect) -> (i32, i32, i32, i32) {
        let left = 0.max(r.x.floor() as i32);
        let top = 0.max(r.y.floor() as i32);
        let right = (self.w - 1).min((r.x + r.w).floor() as i32);
        let bottom = (self.h - 1).min((r.y + r.h).floor() as i32);
        (left, top, right, bottom)
    }

    /// `GetCellList_Area`.
    pub fn cells_in(&self, r: Rect, tight: bool) -> Vec<CellId> {
        if r.x.is_nan() {
            return Vec::new();
        }
        let (x0, y0, x1, y1) = if tight { self.cell_bounds_min(r) } else { self.cell_bounds(r) };
        let mut out = Vec::new();
        for y in y0..=y1 {
            for x in x0..=x1 {
                if let Some(i) = self.idx(x, y) {
                    out.push(i);
                }
            }
        }
        out
    }

    /// Like [`Grid::cells_in`] but each cell is returned at most once per line session.
    pub fn cells_in_session(&mut self, r: Rect) -> Vec<CellId> {
        let cells = self.cells_in(r, false);
        let s = self.line_session;
        cells
            .into_iter()
            .filter(|&c| {
                if self.line_stamp[c] == s {
                    false
                } else {
                    self.line_stamp[c] = s;
                    true
                }
            })
            .collect()
    }

    pub fn begin_line_session(&mut self) {
        self.line_session = self.line_session.wrapping_add(1);
    }

    // ----- mapwho -------------------------------------------------------

    pub fn mapwho_add(&mut self, c: CellId, id: u32) {
        self.objects[c].push(id);
    }

    pub fn mapwho_remove(&mut self, c: CellId, id: u32) {
        if let Some(i) = self.objects[c].iter().position(|&o| o == id) {
            self.objects[c].remove(i);
        }
    }

    /// `CMap_Mapwho.MoveThing`: returns true when the thing changed cell.
    pub fn mapwho_move(&mut self, cell: &mut Option<CellId>, p: V3, id: u32) -> bool {
        let new = self.cell_at(p);
        if new == *cell {
            return false;
        }
        if let Some(old) = *cell {
            self.mapwho_remove(old, id);
        }
        if let Some(n) = new {
            self.mapwho_add(n, id);
        }
        *cell = new;
        true
    }

    pub fn child_count(&self, c: CellId) -> usize {
        self.objects[c].len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn border_is_solid_edge() {
        let g = Grid::new(5, 4);
        assert_eq!(g.flags(0, 0), cf::EDGE_OF_MAP | cf::SOLID);
        assert_eq!(g.flags(4, 2), cf::EDGE_OF_MAP | cf::SOLID);
        assert_eq!(g.flags(2, 2), cf::NONE);
        assert_eq!(g.flags(-1, 2), cf::SOLID);
    }

    #[test]
    fn diagonal_direction_includes_orthogonals() {
        let mut g = Grid::new(6, 6);
        g.or_flags(3, 2, cf::OBJECT); // east of (2,2)
        assert_eq!(g.flags_in_direction(2, 2, 1) & cf::OBJECT, cf::OBJECT); // SE squeezes past E
        assert_eq!(g.flags_in_direction(2, 2, 2) & cf::OBJECT, 0);
    }

    #[test]
    fn cell_bounds_match_get_cell_bounds() {
        let g = Grid::new(20, 20);
        // a 0.08 box around (5.3, 5.3): round(5.26)-1 .. round(5.34)
        assert_eq!(g.cell_bounds(Rect::around(V3::new(5.3, 5.3, 0.0), 0.04)), (4, 4, 5, 5));
        assert_eq!(g.cell_bounds_min(Rect::around(V3::new(5.5, 5.5, 0.0), 0.4)), (5, 5, 5, 5));
    }
}
