//! 2.5D renderer (procedural geometry) on top of the headless simulation.

pub mod figures;
pub mod hud;

use std::collections::BTreeMap;

use macroquad::prelude::*;

use crate::maps::MapData;
use crate::sim::math::{CELL_PX, P_FACTOR, V3};
use crate::sim::objects::EXPLOSION_FRAMES;
use crate::sim::player::weapon_position;
use crate::sim::thing::{CreatureKind, Kind, Thing, tf};
use crate::sim::{Event, Mode, World};
use figures::{CreatureView, Style, rgb};
use hud::Hud;

/// Logical screen size of the original (`Stage` 640 × 480).
pub const VIEW_W: f32 = 640.0;
pub const VIEW_H: f32 = 480.0;
/// Deathmatch half-view size (`mSplitScreen.mScreenSize`).
pub const SPLIT: f32 = 480.0;

const FLOOR: u32 = 0xEBDCC7;

/// A scenery box in room pixels.
#[derive(Clone, Copy, Debug)]
struct PieceBox {
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
    h: f32,
}

/// Room pixel position of a sim position (`ConvertCellToScreen`, unrounded).
pub fn to_px(p: V3) -> Vec2 {
    vec2((p.x * CELL_PX) as f32, ((p.y + p.z * P_FACTOR) * CELL_PX) as f32)
}

/// A render target with a y-down pixel camera.
struct Canvas {
    rt: RenderTarget,
    w: f32,
    h: f32,
}

impl Canvas {
    fn new(w: f32, h: f32) -> Canvas {
        let rt = render_target(w as u32, h as u32);
        rt.texture.set_filter(FilterMode::Linear);
        Canvas { rt, w, h }
    }

    /// Begin drawing into the canvas with room-pixel coordinates starting at `origin`.
    fn begin(&self, origin: Vec2) {
        let cam = Camera2D {
            target: vec2(origin.x + self.w / 2.0, origin.y + self.h / 2.0),
            zoom: vec2(2.0 / self.w, 2.0 / self.h),
            render_target: Some(self.rt.clone()),
            ..Default::default()
        };
        set_camera(&cam);
    }
}

pub struct Renderer {
    pub styles: [Style; 2],
    floor: Canvas,
    pieces: Vec<PieceBox>,
    room_px: Vec2,
    views: Vec<Canvas>,
    /// `lTrackPosition` per view, in cells.
    track: [Option<V3>; 2],
    /// View top-left per view (room pixels).
    view_pos: [Vec2; 2],
    shake: Vec2,
    brightness: f32,
    pending_decals: Vec<Event>,
    pub hud: Hud,
    frame: u64,
    /// Render interpolation: thing positions and view origins at the previous
    /// tick, and how far (0..1) the current frame is between that tick and now.
    prev_pos: BTreeMap<u32, V3>,
    cur_pos: BTreeMap<u32, V3>,
    prev_view: [Option<Vec2>; 2],
    alpha: f32,
}

impl Renderer {
    pub fn new(map: &MapData, mode: Mode, styles: [Style; 2]) -> Renderer {
        let info = crate::maps::pieces();
        let mut pieces = Vec::new();
        for p in &map.pieces {
            if let Some(i) = info.get(&p.kind) {
                let (x, y) = (p.x as f32, p.y as f32);
                let s = i.solid_px;
                pieces.push(PieceBox {
                    x0: x + s[0] as f32,
                    y0: y + s[1] as f32,
                    x1: x + s[2] as f32,
                    y1: y + s[3] as f32,
                    h: (s[1] - i.art_px[1]) as f32,
                });
            }
        }
        let room_px = vec2(map.size_cells[0] as f32 * 32.0, map.size_cells[1] as f32 * 32.0);
        let floor = Canvas::new(room_px.x, room_px.y);
        floor.begin(Vec2::ZERO);
        clear_background(rgb(FLOOR));
        for b in &pieces {
            figures::draw_box_shadow(b.x0, b.y0, b.x1, b.y1, b.h);
        }
        set_default_camera();
        let views = if mode == Mode::DeathMatch {
            vec![Canvas::new(SPLIT, SPLIT), Canvas::new(SPLIT, SPLIT)]
        } else {
            vec![Canvas::new(VIEW_W, VIEW_H)]
        };
        Renderer {
            styles,
            floor,
            pieces,
            room_px,
            views,
            track: [None; 2],
            view_pos: [Vec2::ZERO; 2],
            shake: Vec2::ZERO,
            brightness: 0.0,
            pending_decals: Vec::new(),
            hud: Hud::default(),
            frame: 0,
            prev_pos: BTreeMap::new(),
            cur_pos: BTreeMap::new(),
            prev_view: [None; 2],
            alpha: 1.0,
        }
    }

    /// Position of a thing for drawing: interpolated between the previous and
    /// the current tick. Things that just appeared or teleported (respawn) snap.
    pub fn pos_of(&self, t: &Thing) -> V3 {
        match self.prev_pos.get(&t.uid) {
            Some(&p) if p.dist2d(t.pos) < 2.0 => p + (t.pos - p) * self.alpha as f64,
            _ => t.pos,
        }
    }

    /// View origin of view `i` for this frame (interpolated, whole pixels).
    fn view_origin(&self, i: usize) -> Vec2 {
        let cur = self.view_pos[i];
        let prev = self.prev_view[i].unwrap_or(cur);
        (prev + (cur - prev) * self.alpha + self.shake).round()
    }

    /// React to simulation events (decals, shake, HUD text).
    pub fn handle_event(&mut self, e: &Event, world: &World) {
        match e {
            Event::Blood { .. } | Event::Scorch { .. } => self.pending_decals.push(e.clone()),
            Event::Explosion { .. } => {
                if self.shake.length() < 32.0 {
                    self.shake += vec2(0.0, 30.0);
                }
                self.brightness = 1.0;
            }
            _ => self.hud.handle_event(e, world),
        }
    }

    /// Per-tick camera work (`Process_Tracking`, `Process_Shake`, `Process_Brightness`).
    pub fn on_tick(&mut self, world: &World) {
        self.prev_pos = std::mem::take(&mut self.cur_pos);
        self.cur_pos = world.things.iter().map(|(u, t)| (*u, t.pos)).collect();
        let dm = world.config.mode == Mode::DeathMatch;
        if dm {
            for i in 0..2 {
                if let Some(p) = world.player(i) {
                    self.track[i] = Some(p.pos);
                }
            }
        } else {
            let alive: Vec<V3> = world.players.iter().filter_map(|u| world.things.get(u)).filter(|t| !t.is_dead()).map(|t| t.pos).collect();
            let target = alive.iter().copied().reduce(|a, b| (a + b) * 0.5).or(self.track[0]);
            if let Some(mut t) = target {
                if let Some(last) = self.track[0] {
                    let d = last.dist2d(t);
                    let max = 0.16;
                    if d > max {
                        let step = max * ((d - max) / 5.0 + 1.0);
                        t = last + (t - last).normalize(step);
                    }
                }
                self.track[0] = Some(t);
            }
        }
        let (vw, vh) = if dm { (SPLIT, SPLIT) } else { (VIEW_W, VIEW_H) };
        for i in 0..if dm { 2 } else { 1 } {
            if let Some(t) = self.track[i] {
                let c = to_px(t);
                let cell = 32.0;
                let clamp_axis = |v: f32, size: f32, area: f32| {
                    let hi = area - (size + cell);
                    (v - size / 2.0).round().max(cell).min(hi.max(cell))
                };
                let new = vec2(clamp_axis(c.x, vw, self.room_px.x), clamp_axis(c.y, vh, self.room_px.y));
                self.prev_view[i] = Some(if self.prev_view[i].is_some() { self.view_pos[i] } else { new });
                self.view_pos[i] = new;
            }
        }
        self.shake = -self.shake * 0.5;
        if self.shake.length() < 0.1 {
            self.shake = Vec2::ZERO;
        }
        if self.brightness != 0.0 {
            self.brightness -= 0.2;
            if self.brightness.abs() < 0.2 {
                self.brightness = 0.0;
            }
        }
        self.hud.on_tick(world);
    }

    fn stamp_decals(&mut self) {
        if self.pending_decals.is_empty() {
            return;
        }
        self.floor.begin(Vec2::ZERO);
        for e in self.pending_decals.drain(..) {
            match e {
                Event::Blood { x, y, variant } => figures::draw_blood((x * 32.0) as f32, (y * 32.0) as f32, variant),
                Event::Scorch { x, y, variant } => figures::draw_scorch((x * 32.0) as f32, (y * 32.0) as f32, variant),
                _ => {}
            }
        }
        set_default_camera();
    }

    /// Draw the whole frame to the screen. `alpha` (0..1) is how far the
    /// frame lies between the previous and the current simulation tick.
    pub fn draw(&mut self, world: &World, paused: bool, alpha: f32) {
        self.frame += 1;
        self.alpha = alpha.clamp(0.0, 1.0);
        self.stamp_decals();
        for i in 0..self.views.len() {
            let origin = self.view_origin(i);
            self.draw_view(world, i, origin);
        }
        set_default_camera();
        clear_background(BLACK);
        let scale = (screen_width() / VIEW_W).min(screen_height() / VIEW_H);
        let off = vec2((screen_width() - VIEW_W * scale) / 2.0, (screen_height() - VIEW_H * scale) / 2.0);
        let mut view_rects = Vec::new();
        if self.views.len() == 1 {
            let r = Rect::new(off.x, off.y, VIEW_W * scale, VIEW_H * scale);
            draw_texture_ex(&self.views[0].rt.texture, r.x, r.y, WHITE, DrawTextureParams { dest_size: Some(vec2(r.w, r.h)), ..Default::default() });
            view_rects.push((r, self.view_origin(0), 1.0));
        } else {
            let s = VIEW_W / 2.0 / SPLIT;
            for i in 0..2 {
                // `mViewSide_DeathMatch = 1`: player 1 (arrow keys) gets the right half.
                let half = 1 - i;
                let x = off.x + half as f32 * VIEW_W / 2.0 * scale;
                let y = off.y + (VIEW_H - SPLIT * s) / 2.0 * scale;
                let r = Rect::new(x, y, SPLIT * s * scale, SPLIT * s * scale);
                draw_texture_ex(&self.views[i].rt.texture, r.x, r.y, WHITE, DrawTextureParams { dest_size: Some(vec2(r.w, r.h)), ..Default::default() });
                view_rects.push((r, self.view_origin(i), s));
            }
            draw_line(off.x + VIEW_W / 2.0 * scale, off.y, off.x + VIEW_W / 2.0 * scale, off.y + VIEW_H * scale, 2.0 * scale, BLACK);
        }
        self.hud.draw(world, scale, off, &view_rects, paused, &|t| self.pos_of(t));
    }

    fn draw_view(&self, world: &World, i: usize, origin: Vec2) {
        let canvas = &self.views[i];
        canvas.begin(origin);
        clear_background(BLACK);
        // Floor plane (room plan, shadows and every decal so far).
        draw_texture_ex(&self.floor.rt.texture, 0.0, 0.0, WHITE, DrawTextureParams { dest_size: Some(self.room_px), ..Default::default() });
        let view = Rect::new(origin.x - 64.0, origin.y - 64.0, canvas.w + 128.0, canvas.h + 192.0);

        // y-sorted draw list: scenery boxes keyed by their footprint's south
        // edge, things by `mY` (floor items by their row).
        enum Item<'a> {
            Piece(&'a PieceBox),
            Thing(&'a Thing),
        }
        let mut items: Vec<(f32, u8, Item)> = Vec::new();
        for b in &self.pieces {
            if b.x1 >= view.x && b.x0 <= view.right() && b.y1 >= view.y && b.y0 - b.h <= view.bottom() {
                items.push((b.y1, 0, Item::Piece(b)));
            }
        }
        for t in world.things.values() {
            if t.cell.is_none() || matches!(t.kind, Kind::Bullet(_)) {
                continue;
            }
            let pos = self.pos_of(t);
            let p = to_px(pos);
            if !view.contains(p) {
                continue;
            }
            let key = if t.flags & tf::SORT_FLOOR != 0 { (pos.y.floor() * 32.0) as f32 } else { (pos.y * 32.0).floor() as f32 };
            items.push((key, 1, Item::Thing(t)));
        }
        items.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        for (_, _, it) in &items {
            match it {
                Item::Piece(b) => figures::draw_box(b.x0, b.y0, b.x1, b.y1, b.h, WHITE, rgb(0x888888), 1.0),
                Item::Thing(t) => self.draw_thing(t),
            }
        }
        // Tracers live on the vector scratch layer drawn above the things.
        for t in world.things.values() {
            if let Kind::Bullet(b) = &t.kind
                && b.initialized && t.cell.is_some() {
                    figures::draw_tracer(to_px(t.pos), to_px(b.dest), b.railgun, t.alpha as f32 / 100.0);
                }
        }
        if self.brightness > 0.0 {
            draw_rectangle(origin.x, origin.y, canvas.w, canvas.h, Color::new(1.0, 1.0, 0.95, self.brightness * 0.45));
        }
    }

    fn draw_thing(&self, t: &Thing) {
        let pos = self.pos_of(t);
        let p = to_px(pos);
        let a = (t.alpha as f32 / 100.0).clamp(0.0, 1.0);
        match &t.kind {
            Kind::Creature(c) => {
                let (style, weapon, muzzle) = match c.kind {
                    CreatureKind::Player => {
                        let pd = c.player.as_deref();
                        if pd.is_some_and(|pd| !pd.visible) {
                            return;
                        }
                        let idx = pd.map_or(0, |pd| pd.index.min(1));
                        let w = pd.map(|pd| pd.current);
                        let m = w.filter(|w| weapon_position(pos, t.angle, *w) != pos).map(|w| to_px(weapon_position(pos, t.angle, w)));
                        (self.styles[idx], w, m)
                    }
                    CreatureKind::Zombie => (figures::zombie_style(), None, None),
                    CreatureKind::Devil => (figures::devil_style(), None, None),
                };
                let v = CreatureView {
                    kind: c.kind,
                    x: p.x,
                    y: p.y,
                    angle: t.angle as f32,
                    state: c.state,
                    anim: c.anim.id,
                    frame: c.anim.frame as f32,
                    alpha: a,
                    weapon,
                    muzzle,
                };
                figures::draw_creature(&v, &style);
            }
            Kind::Barrel(_) => figures::draw_barrel(p.x, p.y, a),
            Kind::Wall(w) => figures::draw_fake_wall(p.x, p.y, crate::sim::World::wall_frame(w), a),
            Kind::Trap(m) => figures::draw_trap(p.x, p.y, m.charge, m.anim as f32, m.state == crate::sim::thing::TrapState::Detonate, a),
            Kind::Pickup(_) => {
                if !World::is_hidden(t) {
                    figures::draw_pickup(p.x, p.y, a);
                }
            }
            Kind::Rocket(_) => figures::draw_rocket(p.x, p.y, t.angle as f32),
            Kind::Grenade(_) => {
                let ground = to_px(V3::new(pos.x, pos.y, 0.0));
                figures::draw_grenade(ground.x, ground.y, ground.y - p.y);
            }
            Kind::FireBall(f) => figures::draw_fireball(p.x, p.y, f.damage_multiply, (self.frame % 1000) as f32),
            Kind::Explosion(e) => figures::draw_explosion(p.x, p.y, e.frame as f32, EXPLOSION_FRAMES as f32, (e.range * CELL_PX) as f32 * 0.8),
            Kind::Fx(f) => figures::draw_fx(f.kind, p.x, p.y, t.angle as f32, f.frame as f32),
            Kind::Bullet(_) | Kind::None => {}
        }
    }
}
