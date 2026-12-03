//! Enemy navigation: the BFS flow field of `CMap_Cell.Nav_Update` and the
//! per-step direction choice of `Nav_Direction` / `NavReal_Dir`.
//!
//! Deviation (SPEC §12.3): the original grows the field 5 BFS layers per tick
//! under a 3 ms budget and treats a cell as fresh for 2000 ms. Here the BFS
//! completes every tick, and "fresh" means "reached this tick".

use super::grid::{CellId, Grid, cf};
use super::rng::Rng;

/// `mDirection_E .. mDirection_NE` bit masks (bit index = direction index).
const D_ALL: u32 = 0xFF;
const fn bit(d: i32) -> u32 {
    1 << d
}

impl Grid {
    /// Rebuild the flow field from the given seed cells (the players' cells).
    pub fn nav_update(&mut self, seeds: &[CellId]) {
        self.nav_session = self.nav_session.wrapping_add(1);
        let s = self.nav_session;
        let mut list: Vec<CellId> = Vec::new();
        let mut dist = 0;
        for &c in seeds {
            self.nav_visit(c, s, dist, &mut list);
        }
        while !list.is_empty() {
            dist += 1;
            let prev = std::mem::take(&mut list);
            for c in prev {
                let (x, y) = self.xy(c);
                for d in [0, 2, 4, 6] {
                    let (ax, ay) = self.adj(x, y, d);
                    if let Some(a) = self.idx(ax, ay) {
                        self.nav_visit(a, s, dist, &mut list);
                    }
                }
            }
        }
    }

    /// `NF_4`.
    fn nav_visit(&mut self, c: CellId, s: u32, dist: i32, list: &mut Vec<CellId>) {
        if self.collide[c] & cf::NAVIGATION == 0 && self.nav_stamp[c] != s {
            self.nav_stamp[c] = s;
            self.nav_dist[c] = dist;
            list.push(c);
        }
    }

    pub fn nav_fresh(&self, c: CellId) -> bool {
        self.nav_stamp[c] == self.nav_session
    }

    /// Distance of a (possibly invalid) cell, `i32::MAX` when not reached this tick.
    pub fn nav_dist_xy(&self, x: i32, y: i32) -> i32 {
        match self.idx(x, y) {
            Some(c) if self.nav_fresh(c) => self.nav_dist[c],
            _ => i32::MAX,
        }
    }

    /// `Nav_VD`: directions not blocked by `mask`; a blocked orthogonal also
    /// blocks both diagonals next to it.
    fn nav_valid_dirs(&self, x: i32, y: i32, mask: u32) -> u32 {
        let mut v = D_ALL;
        let f = |d: i32| self.adj_flags(x, y, d) & mask != 0;
        if f(0) {
            v &= !(bit(0) | bit(7) | bit(1));
        }
        if f(2) {
            v &= !(bit(2) | bit(1) | bit(3));
        }
        if f(4) {
            v &= !(bit(4) | bit(3) | bit(5));
        }
        if f(6) {
            v &= !(bit(6) | bit(5) | bit(7));
        }
        for d in [1, 3, 5, 7] {
            if v & bit(d) != 0 && f(d) {
                v &= !bit(d);
            }
        }
        v
    }

    /// `Nav_Direction`: the next step direction from cell `(x, y)` for a creature
    /// facing `cur` that wants to go `target`. Returns -1 when stuck.
    #[allow(clippy::too_many_arguments)]
    pub fn nav_direction(
        &self,
        x: i32,
        y: i32,
        cur: i32,
        target: i32,
        mask: u32,
        force: bool,
        full_scans: &mut u32,
        rng: &mut Rng,
    ) -> i32 {
        let Some(c) = self.idx(x, y) else { return -1 };
        if !self.nav_fresh(c) {
            return self.nav_real_dir(x, y, target, cur, mask, rng);
        }
        let own = self.nav_dist[c];
        for d in [target, cur] {
            let (ax, ay) = self.adj(x, y, d);
            if self.nav_dist_xy(ax, ay) < own && self.flags_in_direction(x, y, d) & mask == 0 {
                return d;
            }
        }
        if !force {
            *full_scans += 1;
            if *full_scans > 5 {
                return -1;
            }
        }
        let valid = self.nav_valid_dirs(x, y, mask);
        if valid == 0 {
            return -1;
        }
        // `ac.sortOn("nDist", DESCENDING)` iterated from the end = ascending.
        let mut order: Vec<i32> = (0..8).collect();
        order.sort_by(|&a, &b| {
            let (ax, ay) = self.adj(x, y, a);
            let (bx, by) = self.adj(x, y, b);
            self.nav_dist_xy(bx, by).cmp(&self.nav_dist_xy(ax, ay))
        });
        order.into_iter().rev().find(|&d| valid & bit(d) != 0).unwrap_or(-1)
    }

    /// `NavReal_Dir`: greedy fallback when the flow field has not reached this cell.
    pub fn nav_real_dir(&self, x: i32, y: i32, d2: i32, d1: i32, mask: u32, rng: &mut Rng) -> i32 {
        let free = |d: i32| self.flags_in_direction(x, y, d & 7) & mask == 0;
        if free(d2) {
            return d2;
        }
        let s = if d1 != d2 {
            if free(d1) {
                return d1;
            }
            let near = (d2 - d1).abs() <= 4;
            if d2 <= d1 { if near { -1 } else { 1 } } else if near { 1 } else { -1 }
        } else {
            rng.below(2) * 2 - 1
        };
        if d2 & 1 == 1 {
            for k in [1, 3] {
                for cand in [(d2 + k * s) & 7, (d2 - k * s) & 7] {
                    if free(cand) {
                        return cand;
                    }
                }
            }
        } else {
            for cand in [(d2 + 2 * s) & 7, (d2 - 2 * s) & 7] {
                if free(cand) {
                    return cand;
                }
            }
        }
        -1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A wall with a gap at the bottom between a creature (left) and the player (right).
    fn walled() -> Grid {
        let mut g = Grid::new(12, 10);
        for y in 1..7 {
            g.or_flags(6, y, cf::SOLID);
        }
        g
    }

    #[test]
    fn bfs_distances_flow_around_walls() {
        let mut g = walled();
        let seed = g.idx(9, 3).unwrap();
        g.nav_update(&[seed]);
        assert_eq!(g.nav_dist_xy(9, 3), 0);
        assert_eq!(g.nav_dist_xy(8, 3), 1);
        // (5,3) is just behind the wall: it must route through the gap at y=7.
        // 9,3 -> 9,7 (4) -> 5,7 (4) -> 5,3 (4) = 12
        assert_eq!(g.nav_dist_xy(5, 3), 12);
        assert_eq!(g.nav_dist_xy(6, 3), i32::MAX); // solid, never reached
    }

    #[test]
    fn direction_follows_descending_distance() {
        let mut g = walled();
        let seed = g.idx(9, 3).unwrap();
        g.nav_update(&[seed]);
        let mut rng = Rng::new(1);
        let mut scans = 0;
        // Target is east (0) but the wall blocks: the field leads south-ish.
        let d = g.nav_direction(5, 3, 0, 0, cf::NON_MOVABLE, false, &mut scans, &mut rng);
        assert!(d == 2 || d == 3 || d == 1, "got {d}");
        let (nx, ny) = g.adj(5, 3, d);
        assert!(g.nav_dist_xy(nx, ny) < g.nav_dist_xy(5, 3));
    }

    #[test]
    fn walking_the_field_reaches_the_seed() {
        let mut g = walled();
        let seed = g.idx(9, 3).unwrap();
        g.nav_update(&[seed]);
        let mut rng = Rng::new(1);
        let (mut x, mut y, mut facing) = (2, 3, 0);
        for _ in 0..40 {
            if (x, y) == (9, 3) {
                return;
            }
            let mut scans = 0;
            let d = g.nav_direction(x, y, facing, 0, cf::NON_MOVABLE, true, &mut scans, &mut rng);
            assert!(d >= 0, "stuck at {x},{y}");
            (x, y) = g.adj(x, y, d);
            facing = d;
        }
        panic!("did not reach the seed, ended at {x},{y}");
    }

    #[test]
    fn stale_cells_fall_back_to_greedy() {
        let g = walled();
        let mut rng = Rng::new(3);
        // Field never built: east is blocked by the wall at x=6 from (5,3).
        let d = g.nav_real_dir(5, 3, 0, 0, cf::NON_MOVABLE, &mut rng);
        assert!(d == 2 || d == 6, "got {d}");
    }
}
