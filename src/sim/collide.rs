//! Collision and area queries (`CMap_Collide`, `CMap_Affect`).

use super::World;
use super::grid::{CellId, Rect, cf};
use super::math::{V3, sign};
use super::thing::{Affect, Thing, tf};

/// Result of a line cast (`Collide_Line`).
#[derive(Clone, Copy, Debug)]
pub struct LineHit {
    /// `Some(uid)` for a thing hit, `None` for a wall.
    pub thing: Option<u32>,
    /// Point of impact (cells).
    pub poi: (f64, f64),
}

/// Pre-computed line description (`cLine.mTag`).
struct Ray {
    p1: (f64, f64),
    dir: (f64, f64),
    len2: f64,
    x_grad: f64,
    y_grad: f64,
    x_dir: f64,
    y_dir: f64,
    id: u32,
    flags: u32,
}

impl Ray {
    fn new(p1: V3, p2: V3, id: u32, flags: u32) -> Ray {
        let dx = p2.x - p1.x;
        let dy = p2.y - p1.y;
        Ray {
            p1: (p1.x, p1.y),
            dir: (dx, dy),
            len2: dx * dx + dy * dy,
            x_grad: dy / dx,
            y_grad: dx / dy,
            x_dir: sign(dx),
            y_dir: sign(dy),
            id,
            flags,
        }
    }

    /// Deviation (SPEC §12.4): only points ahead of the start are accepted.
    fn ahead(&self, p: (f64, f64), slack: f64) -> bool {
        let t = (p.0 - self.p1.0) * self.dir.0 + (p.1 - self.p1.1) * self.dir.1;
        t >= -slack * self.len2.sqrt() - 1e-9
    }

    fn dist2_to_start(&self, p: (f64, f64)) -> f64 {
        let (dx, dy) = (p.0 - self.p1.0, p.1 - self.p1.1);
        dx * dx + dy * dy
    }

    /// `QDistance_PointToLine_SQR` (infinite line).
    fn dist2_to_line(&self, p: (f64, f64)) -> f64 {
        if self.len2 == 0.0 {
            return self.dist2_to_start(p);
        }
        let t = ((p.0 - self.p1.0) * self.dir.0 + (p.1 - self.p1.1) * self.dir.1) / self.len2;
        let (cx, cy) = (self.p1.0 + self.dir.0 * t, self.p1.1 + self.dir.1 * t);
        (p.0 - cx) * (p.0 - cx) + (p.1 - cy) * (p.1 - cy)
    }
}

impl World {
    /// `QCollide_Map`: does a square of half-size `r` overlap static cells?
    pub(crate) fn qcollide_map(&self, p: V3, r: f64) -> bool {
        self.grid.cells_in(Rect::around(p, r), true).into_iter().any(|c| self.grid.collide[c] & cf::STATIC_IMPASSABLE != 0)
    }

    /// `Collide_Map`: slide along static cells (full step, then x only, then y only).
    pub(crate) fn collide_map(&self, p: V3, d: V3, r: f64, flag: &mut bool) -> V3 {
        if self.grid.flags_at(p) & cf::EDGE_OF_MAP != 0 {
            return p;
        }
        let mut n = p + d;
        if !self.qcollide_map(n, r) {
            return n;
        }
        *flag = true;
        n.y = p.y;
        if !self.qcollide_map(n, r) {
            return n;
        }
        n.y = p.y + d.y;
        n.x = p.x;
        if !self.qcollide_map(n, r) {
            return n;
        }
        p
    }

    /// `Collide_Mapwho` / `Collide_Mapwho_Height`: push `p` out of every
    /// collidable thing it overlaps.
    pub(crate) fn collide_mapwho(&self, mut p: V3, r: f64, id: u32, height: bool, flag: &mut bool) -> V3 {
        for c in self.grid.cells_in(Rect::around(p, r), false) {
            for uid in &self.grid.objects[c] {
                let Some(o) = self.things.get(uid) else { continue };
                if o.flags & tf::COLLIDABLE == 0 || o.id == id {
                    continue;
                }
                let dist = o.pos.dist2d(p);
                if dist < r + o.radius && (!height || p.z < o.pos.z + o.height) {
                    if dist > 1e-9 {
                        let push = (p - o.pos) * ((r + o.radius - dist) / dist);
                        p += V3::new(push.x, push.y, 0.0);
                    }
                    *flag = true;
                }
            }
        }
        p
    }

    /// `PlayerCollide`.
    pub(crate) fn player_collide(&self, t: &Thing, delta: &mut V3) -> V3 {
        if self.grid.flags_at(t.pos) & cf::STATIC_IMPASSABLE != 0 {
            return t.pos;
        }
        let mut out = t.pos;
        for _ in 0..3 {
            let mut flag = false;
            if self.config.collisions {
                let p = self.collide_mapwho(t.pos + *delta, t.radius, t.id, false, &mut flag);
                delta.x = p.x - t.pos.x;
                delta.y = p.y - t.pos.y;
            }
            out = self.collide_map(t.pos, *delta, t.radius * 0.85, &mut flag);
            if !flag {
                break;
            }
        }
        out
    }

    /// `CreatureCollide` (knock-back movement).
    pub(crate) fn creature_collide(&self, t: &Thing, delta: &mut V3) -> V3 {
        if self.grid.flags_at(t.pos) & cf::EDGE_OF_MAP != 0 {
            return t.pos;
        }
        let mut flag = false;
        let p = self.collide_mapwho(t.pos + *delta, t.radius, t.id, false, &mut flag);
        delta.x = p.x - t.pos.x;
        delta.y = p.y - t.pos.y;
        let out = self.collide_map(t.pos, *delta, t.radius, &mut flag);
        delta.x = out.x - t.pos.x;
        delta.y = out.y - t.pos.y;
        out
    }

    /// `BounceCollide`: reflect `delta` off whatever the step would hit.
    pub(crate) fn bounce_collide(&self, t: &Thing, delta: &mut V3) -> bool {
        let mut flag = false;
        let mut d = *delta;
        let p = self.collide_mapwho(t.pos + d, t.radius, t.id, true, &mut flag);
        d.x = p.x - t.pos.x;
        d.y = p.y - t.pos.y;
        let p = self.collide_map(t.pos, d, t.radius, &mut flag);
        if !flag {
            return false;
        }
        let n = (p - (t.pos + *delta)).normalize2d(1.0);
        let dot = 2.0 * (delta.x * n.x + delta.y * n.y);
        delta.x -= n.x * dot;
        delta.y -= n.y * dot;
        true
    }

    /// `GenericCollide`: would this step touch anything?
    pub(crate) fn generic_collide(&self, t: &Thing, delta: V3) -> bool {
        let mut flag = false;
        let p = self.collide_mapwho(t.pos + delta, t.radius, t.id, false, &mut flag);
        let d = V3::new(p.x - t.pos.x, p.y - t.pos.y, delta.z);
        self.collide_map(t.pos, d, t.radius, &mut flag);
        flag
    }

    // ----- line casts ----------------------------------------------------

    /// `CMap_Cell.LineIntersection_Map`.
    fn line_vs_cell(&self, c: CellId, ray: &Ray) -> Option<(f64, f64)> {
        if self.grid.collide[c] & cf::SOLID != cf::SOLID {
            return None;
        }
        let (cx, cy) = self.grid.xy(c);
        let (x0, y0, x1, y1) = (cx as f64, cy as f64, cx as f64 + 1.0, cy as f64 + 1.0);
        let (px, py) = ray.p1;
        let mut xh = None;
        let mut yh = None;
        if ray.x_dir > 0.0 {
            let v = py + (x0 - px) * ray.x_grad;
            if v >= y0 && v <= y1 {
                xh = Some((x0, v));
            }
        } else if ray.x_dir < 0.0 {
            let v = py + (x1 - px) * ray.x_grad;
            if v >= y0 && v <= y1 {
                xh = Some((x1, v));
            }
        }
        if ray.y_dir > 0.0 {
            let v = px + (y0 - py) * ray.y_grad;
            if v >= x0 && v <= x1 {
                yh = Some((v, y0));
            }
        } else if ray.y_dir < 0.0 {
            let v = px + (y1 - py) * ray.y_grad;
            if v >= x0 && v <= x1 {
                yh = Some((v, y1));
            }
        }
        let xh = xh.filter(|&p| ray.ahead(p, 0.0));
        let yh = yh.filter(|&p| ray.ahead(p, 0.0));
        match (xh, yh) {
            (Some(a), Some(b)) => Some(if ray.dist2_to_start(a) >= ray.dist2_to_start(b) { b } else { a }),
            (a, b) => a.or(b),
        }
    }

    /// Things in a cell crossed by the ray (`LineIntersection_ThingList`).
    fn line_things(&self, c: CellId, ray: &Ray) -> Vec<u32> {
        let mut out = Vec::new();
        for uid in &self.grid.objects[c] {
            let Some(o) = self.things.get(uid) else { continue };
            if o.id == ray.id || o.affect_flags & ray.flags == 0 {
                continue;
            }
            let p = (o.pos.x, o.pos.y);
            if ray.dist2_to_line(p) < o.radius * o.radius && ray.ahead(p, o.radius) {
                out.push(*uid);
            }
        }
        out
    }

    /// `CMap_Cell.LineIntersection`: wall first, then the first thing found.
    fn line_vs_cell_full(&self, c: CellId, ray: &Ray, map_only: bool) -> Option<LineHit> {
        if let Some(poi) = self.line_vs_cell(c, ray) {
            return Some(LineHit { thing: None, poi });
        }
        if map_only {
            return None;
        }
        let uid = *self.line_things(c, ray).first()?;
        let o = &self.things[&uid];
        Some(LineHit { thing: Some(uid), poi: (o.pos.x, o.pos.y) })
    }

    /// Walk the segment in 1-cell steps, examining every new cell under a
    /// `2r` box (`Collide_Line` / `Affect_Line` sampling).
    fn sample_line(&mut self, p1: V3, p2: V3, r: f64, mut visit: impl FnMut(&World, CellId) -> bool) {
        let d = p2 - p1;
        let len = d.length();
        self.grid.begin_line_session();
        let mut rect = Rect::around(p1, r);
        if len > 0.0 {
            let (sx, sy) = (d.x / len, d.y / len);
            let mut steps = len;
            while steps > 0.0 {
                for c in self.grid.cells_in_session(rect) {
                    if visit(self, c) {
                        return;
                    }
                }
                steps -= 1.0;
                rect.x += sx;
                rect.y += sy;
            }
        }
        rect.x = p2.x;
        rect.y = p2.y;
        for c in self.grid.cells_in_session(rect) {
            if visit(self, c) {
                return;
            }
        }
    }

    /// `CMap_Collide.Collide_Line`: first wall or thing along `p1 → p2`.
    pub(crate) fn collide_line(&mut self, id: u32, p1: V3, p2: V3, r: f64, flags: u32, map_only: bool) -> Option<LineHit> {
        let ray = Ray::new(p1, p2, id, flags);
        let d = p2 - p1;
        let len = d.length();
        self.grid.begin_line_session();
        let mut rect = Rect::around(p1, r);
        let best_in = |w: &mut World, rect: Rect| -> Option<LineHit> {
            let mut best: Option<(f64, LineHit)> = None;
            for c in w.grid.cells_in_session(rect) {
                if let Some(h) = w.line_vs_cell_full(c, &ray, map_only) {
                    let dd = ray.dist2_to_start(h.poi);
                    if best.as_ref().is_none_or(|b| dd < b.0) {
                        best = Some((dd, h));
                    }
                }
            }
            best.map(|b| b.1)
        };
        let mut hit = None;
        if len > 0.0 {
            let (sx, sy) = (d.x / len, d.y / len);
            let mut steps = len;
            while steps > 0.0 {
                hit = best_in(self, rect);
                if hit.is_some() {
                    break;
                }
                steps -= 1.0;
                rect.x += sx;
                rect.y += sy;
            }
        }
        let mut hit = match hit {
            Some(h) => h,
            None => {
                rect.x = p2.x;
                rect.y = p2.y;
                return best_in(self, rect);
            }
        };
        if let Some(uid) = hit.thing {
            let rad = self.things[&uid].radius;
            let (vx, vy) = (hit.poi.0 - p1.x, hit.poi.1 - p1.y);
            let l = (vx * vx + vy * vy).sqrt();
            if l > 0.0 {
                let s = (l - rad) / l;
                hit.poi = (p1.x + vx * s, p1.y + vy * s);
            }
        }
        Some(hit)
    }

    /// `CMap_Affect.Affect_Line`: affect every thing along the segment (railgun).
    pub(crate) fn affect_line(&mut self, id: u32, p1: V3, p2: V3, r: f64, a: &Affect) -> usize {
        let ray = Ray::new(p1, p2, id, a.kind);
        let mut found: Vec<u32> = Vec::new();
        self.sample_line(p1, p2, r, |w, c| {
            found.extend(w.line_things(c, &ray));
            false
        });
        for &uid in &found {
            let ok = self.things.get(&uid).is_some_and(|o| o.affect_flags & a.kind != 0 && o.id != a.affector_id);
            if ok {
                self.affect(uid, a);
            }
        }
        found.len()
    }

    /// `CMap_Affect.AffectArea`.
    pub(crate) fn affect_area(&mut self, rect: Rect, a: &Affect) {
        for c in self.grid.cells_in(rect, false) {
            self.affect_cell(c, a);
        }
    }
}
