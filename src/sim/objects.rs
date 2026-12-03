//! Static objects and explosions (`Thing/Object/*`, `CThing_Effect_Explosion`).

use super::grid::{Rect, cf};
use super::math::{TAU, V3, angle_delta};
use super::thing::{Affect, Barrel, Explosion, ExplosionState, FxKind, Kind, ObjState, Pickup, PickupState, Thing, Trap, TrapState, Wall, af, tf};
use super::upgrades::UpClass;
use super::{Event, Mode, Sfx, World};

/// Frames of `Effect.Explosion`, played at 2.5 frames per tick.
pub const EXPLOSION_FRAMES: f64 = 18.0;
/// Frames of `Object.Wall` (damage states).
pub const WALL_FRAMES: f64 = 10.0;

impl World {
    /// `CThing_Effect_Explosion`: spawn extras, then wait `mDelay`, then
    /// damage everything in range and play the animation.
    pub(crate) fn process_explosion(&mut self, t: &mut Thing, e: &mut Explosion) {
        if e.state == ExplosionState::Init {
            if e.cluster {
                let step = TAU / 4.0;
                let mut a = 0.0;
                while a < TAU {
                    let ang = a + self.rng.f64() * (step / 2.0) - step / 4.0;
                    self.add_cluster_shell(t.pos, ang, t.parent, e.damage);
                    a += step;
                }
            }
            if e.bang > 0 {
                let step = TAU / (e.bang as f64 * 1.5);
                let mut a = 0.0;
                while a < TAU {
                    let ang = a + self.rng.f64() * (step / 4.0) - step / 8.0;
                    let delay = 2 + self.rng.below(4);
                    self.add_explosion(t.pos + angle_delta(ang), ang, t.parent, e.damage, 0, false, delay);
                    a += step;
                }
            }
            e.state = ExplosionState::Delay;
        }
        if e.state == ExplosionState::Delay {
            e.delay -= 1;
            if e.delay >= 0 {
                return;
            }
            self.emit(Event::Explosion { x: t.pos.x, y: t.pos.y });
            let a = Affect { kind: af::EXPLOSION, damage: e.damage, affector_id: t.id, affector_pos: t.pos, affector_angle: t.angle, range: e.range };
            self.affect_area(Rect::around(t.pos, e.range), &a);
            self.scorch(t.pos);
            self.sound(Sfx::Explosion);
            self.mapwho_move(t);
            e.state = ExplosionState::Anim;
        }
        e.frame += 2.5;
        if e.frame >= EXPLOSION_FRAMES {
            self.delete(t);
        }
    }

    /// Shared `Process_Init` of barrels and walls: claim the cell as `Object`.
    fn object_init(&mut self, t: &mut Thing) -> ObjState {
        t.height = 1.0;
        self.mapwho_move(t);
        t.object_cell = self.grid.cell_at(t.pos);
        if let Some(c) = t.object_cell {
            self.grid.collide[c] |= cf::OBJECT;
        }
        let player_on = t.object_cell.is_some_and(|c| self.grid.collide[c] & cf::PLAYER != 0);
        if player_on { ObjState::PlayerOnCell } else { ObjState::Normal }
    }

    fn player_on_object_cell(&self, t: &Thing) -> bool {
        t.object_cell.is_some_and(|c| self.grid.collide[c] & cf::PLAYER != 0)
    }

    /// `CThing.GrowRadius`.
    fn grow_radius(t: &mut Thing, r: f64) -> bool {
        if t.radius < r {
            t.radius += 0.05;
            true
        } else {
            false
        }
    }

    /// `CThing_Object_Barrel`.
    pub(crate) fn process_barrel(&mut self, t: &mut Thing, b: &mut Barrel) {
        if b.state == ObjState::Init {
            t.affect_flags = af::BULLET | af::EXPLOSION | af::DEVIL_ATTACK | af::FIREBALL;
            b.state = self.object_init(t);
            if b.state == ObjState::Normal {
                t.radius = 0.42;
                t.flags |= tf::COLLIDABLE;
            }
        }
        if b.state == ObjState::PlayerOnCell {
            if self.player_on_object_cell(t) {
                return;
            }
            t.flags |= tf::COLLIDABLE;
            b.state = ObjState::GrowRadius;
        }
        if b.state == ObjState::GrowRadius {
            if Self::grow_radius(t, 0.42) {
                return;
            }
            t.radius = 0.42;
            t.flags |= tf::COLLIDABLE;
            b.state = ObjState::Normal;
        }
        if b.state == ObjState::Normal && !t.affectors.is_empty() {
            let hit = t.affectors.iter().any(|a| matches!(a.kind, af::DEVIL_ATTACK | af::BULLET | af::FIREBALL | af::EXPLOSION));
            t.affectors.clear();
            if hit {
                let (bang, cluster) = self.upgrades.class(UpClass::Barrel).map_or((0, false), |c| c.object_bang());
                self.delete(t);
                self.add_explosion(t.pos, t.angle, t.parent, b.damage, bang.max(b.bang), cluster || b.cluster, 0);
            }
        }
    }

    /// `CThing_Object_Wall` (fake wall and map walls).
    pub(crate) fn process_wall(&mut self, t: &mut Thing, w: &mut Wall) {
        if w.state == ObjState::Init {
            w.state = self.object_init(t);
            if w.state == ObjState::Normal {
                t.radius = 0.42;
                t.flags |= tf::COLLIDABLE;
                w.state = ObjState::Sleep;
            }
        }
        match w.state {
            ObjState::PlayerOnCell => {
                if self.player_on_object_cell(t) {
                    return;
                }
                t.flags |= tf::COLLIDABLE;
                w.state = ObjState::GrowRadius;
                self.process_wall(t, w);
            }
            ObjState::GrowRadius => {
                if !Self::grow_radius(t, 0.48) {
                    w.state = ObjState::Normal;
                    self.process_wall(t, w);
                }
            }
            ObjState::Normal => {
                for a in std::mem::take(&mut t.affectors) {
                    if !matches!(a.kind, af::BULLET | af::FIREBALL | af::EXPLOSION | af::ZOMBIE_ATTACK | af::DEVIL_ATTACK) {
                        continue;
                    }
                    w.life -= a.damage_at(t.pos);
                    if w.life <= 0.0 {
                        t.affect_flags = 0;
                        t.flags |= tf::COLLIDABLE;
                        w.state = ObjState::FadeOut;
                        self.wall_fade(t);
                        self.add_fx(t.pos, 0.0, FxKind::SmokeCloud, V3::ZERO);
                        self.scorch(t.pos);
                        return;
                    }
                }
                w.state = ObjState::Sleep;
            }
            ObjState::FadeOut => self.wall_fade(t),
            ObjState::Sleep | ObjState::Init => {}
        }
    }

    fn wall_fade(&mut self, t: &mut Thing) {
        t.alpha -= 20.0;
        if t.alpha < 10.0 {
            self.delete(t);
        }
    }

    /// `CThing_Object_Mine` / `CThing_Object_ChargePack`.
    pub(crate) fn process_trap(&mut self, t: &mut Thing, m: &mut Trap) {
        if m.state == TrapState::Init {
            self.mapwho_move(t);
            let dm = self.config.mode == Mode::DeathMatch;
            m.test_flags = cf::CREATURE | if dm { cf::PLAYER } else { 0 };
            m.state = if dm && !m.charge { TrapState::WaitClear } else { TrapState::Armed };
        }
        let cell_flags = self.grid.flags_at(t.pos);
        match m.state {
            TrapState::WaitClear => {
                if cell_flags & m.test_flags == 0 {
                    m.state = TrapState::Armed;
                }
            }
            TrapState::Armed => {
                m.anim += 1.0 / self.fps;
                let trigger = if m.charge { m.detonate } else { cell_flags & m.test_flags != 0 };
                if trigger {
                    m.counter = if m.charge { self.fps / 10.0 } else { self.fps * 2.0 };
                    self.sound(Sfx::MineDetonate);
                    m.state = TrapState::Detonate;
                    self.trap_detonate(t, m);
                }
            }
            TrapState::Detonate => self.trap_detonate(t, m),
            TrapState::Init => {}
        }
    }

    fn trap_detonate(&mut self, t: &mut Thing, m: &mut Trap) {
        m.anim += 1.0;
        m.counter -= 1.0;
        if m.counter < 0.0 {
            let class = if m.charge { UpClass::ChargePack } else { UpClass::Mine };
            let (bang, cluster) = self.upgrades.class(class).map_or((0, false), |c| c.object_bang());
            self.add_explosion(t.pos, t.angle, t.parent, m.damage, bang, cluster, 0);
            self.delete(t);
        }
    }

    /// `CThing_Object_Pickup`.
    pub(crate) fn process_pickup(&mut self, t: &mut Thing, p: &mut Pickup) {
        match p.state {
            PickupState::Init => {
                self.mapwho_move(t);
                p.state = PickupState::Normal;
                self.process_pickup(t, p);
            }
            PickupState::Normal => {
                if self.grid.flags_at(t.pos) & cf::PLAYER != 0 {
                    self.picked_up(t, p);
                }
            }
            PickupState::Hidden => {
                p.reappear -= 1.0;
                if p.reappear < 0.0 {
                    p.state = PickupState::Init;
                }
            }
            PickupState::TimedInit => {
                self.mapwho_move(t);
                p.state = PickupState::Timed;
            }
            PickupState::Timed => {
                p.delete_counter -= 1.0;
                if p.delete_counter < 0.0 {
                    self.delete(t);
                    return;
                }
                if p.delete_counter < self.fps {
                    t.alpha = p.delete_counter / self.fps * 100.0;
                }
                if self.grid.flags_at(t.pos) & cf::PLAYER != 0 {
                    self.picked_up(t, p);
                }
            }
        }
    }

    /// `PickedUp`.
    fn picked_up(&mut self, t: &mut Thing, p: &mut Pickup) {
        let player = t.cell.and_then(|c| self.grid.objects[c].iter().copied().find(|u| self.things.get(u).is_some_and(|o| o.is_player())));
        if let Some(uid) = player {
            if self.things.get(&uid).is_some_and(|o| o.is_dead()) {
                return;
            }
            self.random_pickup(uid);
        }
        self.sound(Sfx::Pickup);
        if p.delete_on_pickup {
            self.delete(t);
            return;
        }
        if let Some(c) = t.cell.take() {
            self.grid.mapwho_remove(c, t.uid);
        }
        p.reappear = self.fps * if self.config.mode == Mode::DeathMatch { 10.0 } else { 30.0 };
        p.state = PickupState::Hidden;
    }

    /// Wall damage frame for rendering (`GotoToFrame`).
    pub fn wall_frame(w: &Wall) -> usize {
        ((1.0 - w.life / w.max_life) * WALL_FRAMES).floor().clamp(0.0, WALL_FRAMES - 1.0) as usize
    }

    /// Whether a thing is currently hidden (a crate waiting to respawn).
    pub fn is_hidden(t: &Thing) -> bool {
        matches!(&t.kind, Kind::Pickup(p) if p.state == PickupState::Hidden)
    }
}
