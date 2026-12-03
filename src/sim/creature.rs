//! Creature state machine (`CThing_Creature`, `_Zombie`, `_Devil`).

use std::f64::consts::PI;

use super::grid::cf;
use super::math::{CELL_PX, V3, angle_delta, angle_difference, angle_of_direction, direction_delta, direction_of, turn_sign, wrap_angle};
use super::thing::{Affect, AnimId, Creature, CreatureKind, FireBall, Kind, St, Thing, af, tf};
use super::upgrades::UpClass;
use super::{Mode, Sfx, World};

/// `mAnimationSpeed` scaled animation rate for walking/dying.
const ANIM_RATE: f64 = 0.34;

impl World {
    pub(crate) fn process_creature(&mut self, t: &mut Thing, c: &mut Creature) {
        if !c.initialized {
            self.creature_init(t, c);
            return;
        }
        match c.kind {
            CreatureKind::Player => self.player_process_normal(t, c),
            CreatureKind::Zombie => self.creature_process_normal(t, c),
            CreatureKind::Devil => {
                self.creature_process_normal(t, c);
                c.fire_rate_count -= 1.0;
            }
        }
    }

    /// `CThing_Creature.Process_Normal`.
    pub(crate) fn creature_process_normal(&mut self, t: &mut Thing, c: &mut Creature) {
        if !t.affectors.is_empty() {
            self.process_affects(t, c);
        }
        self.run_state(t, c);
    }

    /// `Process_Init` of the base class and each subclass.
    fn creature_init(&mut self, t: &mut Thing, c: &mut Creature) {
        c.initialized = true;
        t.flags = tf::COLLIDABLE;
        t.radius = 0.45;
        t.height = 1.5;
        t.pos = t.pos.cell_centre();
        self.mapwho_move(t);
        c.life = 100.0;
        c.max_life = 100.0;
        c.sound_variant = self.rng.below(4) as u8;
        match c.kind {
            CreatureKind::Player => self.player_init(t, c),
            CreatureKind::Zombie => {
                c.speed = 0.02;
                self.set_state(t, c, St::EnterMap);
                c.score = 100;
                c.damage = 50.0;
                c.speed *= self.upgrades.class(UpClass::Zombie).and_then(|u| u.speed_up).unwrap_or(1.0);
            }
            CreatureKind::Devil => {
                c.speed = 0.04;
                t.radius = 0.42;
                c.life = 1000.0;
                c.max_life = 1000.0;
                c.attack_range = 5.0;
                c.attack_damage = 50.0;
                c.mass = 5.0;
                c.fire_rate = 0.0;
                c.score = 1000;
                t.height = 1.8;
                c.fire_rate_count = 5.0;
                c.speed *= self.upgrades.class(UpClass::Devil).and_then(|u| u.speed_up).unwrap_or(1.0);
                self.set_state(t, c, St::EnterMap);
            }
        }
    }

    /// `SetState`: remember the previous state and run `<state>_Init`.
    pub(crate) fn set_state(&mut self, t: &mut Thing, c: &mut Creature, s: St) {
        c.return_state = c.state;
        c.state = s;
        c.count = 0.0;
        match s {
            St::EnterMap => self.enter_map_init(t, c),
            St::GotoPlayer => {
                c.base_state = St::GotoPlayer;
                c.anim.set(AnimId::Walk);
            }
            St::CellToCell => self.cell_to_cell_init(t, c),
            St::Turn => {
                c.angle_delta = c.speed * 10.0 * turn_sign(t.angle, c.target_angle);
                c.count = if c.angle_delta == 0.0 { 0.0 } else { (angle_difference(t.angle, c.target_angle) / c.angle_delta).abs() };
                c.anim.set(AnimId::Stand);
            }
            St::Sleep => c.anim.set(AnimId::Stand),
            St::Wait => {
                c.count = self.fps;
                c.anim.set(AnimId::Stand);
            }
            St::Attack => c.anim.set(AnimId::Attack),
            St::BulletHit | St::ExplosionHit | St::ZombieHit => self.hit_init(t, c),
            St::Dying => self.dying_init(t, c),
            St::Dead => self.dead_init(t, c),
            St::PlayerControl => {
                c.base_state = St::PlayerControl;
                self.player_control(t, c);
            }
            St::RemoveObject => c.anim.set(AnimId::Stand),
            St::Respawn | St::None => {}
        }
    }

    fn run_state(&mut self, t: &mut Thing, c: &mut Creature) {
        match c.state {
            St::EnterMap => self.enter_map(t, c),
            St::GotoPlayer => match c.kind {
                CreatureKind::Zombie => self.zombie_goto_player(t, c),
                CreatureKind::Devil => self.devil_goto_player(t, c),
                CreatureKind::Player => {}
            },
            St::CellToCell => self.cell_to_cell(t, c),
            St::Turn => {
                c.count -= 1.0;
                if c.count <= 0.0 {
                    t.angle = c.target_angle;
                    let b = c.base_state;
                    self.set_state(t, c, b);
                } else {
                    t.angle = wrap_angle(t.angle + c.angle_delta);
                }
            }
            St::Sleep => {
                c.count -= 1.0;
                if c.count <= 0.0 {
                    let r = c.return_state;
                    self.set_state(t, c, r);
                }
            }
            St::Wait => {
                c.count -= 1.0;
                if c.count <= 0.0 {
                    let b = c.base_state;
                    self.set_state(t, c, b);
                }
            }
            St::Attack => match c.kind {
                CreatureKind::Zombie => self.zombie_attack(t, c),
                CreatureKind::Devil => self.devil_attack(t, c),
                CreatureKind::Player => {}
            },
            St::BulletHit | St::ExplosionHit | St::ZombieHit => self.hit_state(t, c),
            St::Dying => {
                self.blood(t.pos);
                if c.anim.animate(ANIM_RATE) {
                    self.sound(Sfx::HitFloor);
                    self.set_state(t, c, St::Dead);
                }
            }
            St::Dead => {
                if c.kind == CreatureKind::Player {
                    self.player_dead_state(t, c);
                } else {
                    t.alpha = if c.count < self.fps { c.count / self.fps * 100.0 } else { 100.0 };
                    c.count -= 1.0;
                    if c.count < 0.0 {
                        self.delete(t);
                    }
                }
            }
            St::Respawn => self.player_respawn(t, c),
            St::PlayerControl => self.player_control(t, c),
            St::RemoveObject => self.devil_remove_object(t, c),
            St::None => {}
        }
    }

    // ----- movement ------------------------------------------------------

    /// `SetCollideDirection`: move this creature's cell reservation.
    pub(crate) fn set_collide_direction(&mut self, c: &mut Creature, p: V3, flags: u32) {
        if let Some(old) = c.reserved {
            self.grid.clear_flags(old, flags);
        }
        c.reserved_flags = flags;
        c.reserved = self.grid.cell_at(p);
        if let Some(n) = c.reserved {
            self.grid.collide[n] |= flags;
        }
    }

    /// `ClearCollideCell`.
    pub(crate) fn clear_collide_cell(&mut self, c: &mut Creature) {
        if let Some(old) = c.reserved.take() {
            self.grid.clear_flags(old, c.reserved_flags);
        }
    }

    fn enter_map_init(&mut self, t: &mut Thing, c: &mut Creature) {
        self.set_collide_direction(c, t.pos, cf::CREATURE);
        t.flags &= !tf::COLLIDABLE;
        c.base_state = St::EnterMap;
        let (x, y) = (t.pos.x.floor() as i32, t.pos.y.floor() as i32);
        for d in [0, 2, 4, 6] {
            let (ax, ay) = self.grid.adj(x, y, d);
            if self.grid.idx(ax, ay).is_some() && self.grid.flags(ax, ay) & cf::STATIC_IMPASSABLE == 0 {
                t.angle = angle_of_direction(d);
                c.direction_cell = (ax, ay);
                return;
            }
        }
    }

    fn enter_map(&mut self, t: &mut Thing, c: &mut Creature) {
        let (dx, dy) = c.direction_cell;
        if self.grid.flags(dx, dy) & cf::CREATURE != 0 {
            self.set_state(t, c, St::Wait);
            return;
        }
        t.affect_flags = af::BULLET | af::EXPLOSION | af::FIREBALL;
        if c.kind == CreatureKind::Devil {
            t.affect_flags |= af::LINE_OF_SIGHT;
        }
        t.flags |= tf::COLLIDABLE;
        c.base_state = St::GotoPlayer;
        let next = if c.kind == CreatureKind::Devil { St::RemoveObject } else { St::CellToCell };
        self.set_state(t, c, next);
    }

    fn cell_to_cell_init(&mut self, t: &mut Thing, c: &mut Creature) {
        let d = direction_delta(direction_of(t.angle));
        self.set_collide_direction(c, t.pos + d, cf::CREATURE);
        c.count = if d.x != 0.0 && d.y != 0.0 { std::f64::consts::SQRT_2 / c.speed } else { 1.0 / c.speed };
        c.delta = (d + (t.pos.cell_centre() - t.pos)) * (1.0 / c.count);
        c.anim.set(AnimId::Walk);
        c.anim_speed = ANIM_RATE;
    }

    fn cell_to_cell(&mut self, t: &mut Thing, c: &mut Creature) {
        c.count -= 1.0;
        if c.count <= 0.0 {
            t.pos = t.pos.cell_centre();
            self.mapwho_move(t);
            let b = c.base_state;
            self.set_state(t, c, b);
            return;
        }
        c.anim.qanimate(c.anim_speed);
        t.pos.x += c.delta.x;
        t.pos.y += c.delta.y;
        self.mapwho_move(t);
    }

    /// `SetState_WithDirection`.
    fn set_state_with_direction(&mut self, t: &mut Thing, c: &mut Creature, s: St, cur: i32, target: i32) {
        if target == cur {
            self.set_state(t, c, s);
        } else {
            c.target_angle = angle_of_direction(target);
            self.set_state(t, c, St::Turn);
        }
    }

    /// `SetState_WithDirection_Wait`: after a turn, pause instead of turning again.
    fn set_state_with_direction_wait(&mut self, t: &mut Thing, c: &mut Creature, s: St, cur: i32, target: i32) {
        if target == cur {
            self.set_state(t, c, s);
        } else if c.return_state == St::Turn {
            self.set_state(t, c, St::Sleep);
            c.count = self.fps / 3.0;
        } else {
            c.target_angle = angle_of_direction(target);
            self.set_state(t, c, St::Turn);
        }
    }

    // ----- zombie --------------------------------------------------------

    /// `Brain`: aim at the closest player's cell centre.
    fn brain_target(&mut self, t: &Thing, c: &mut Creature) -> bool {
        c.target_player = self.closest_player(t.pos);
        match c.target_player.and_then(|u| self.things.get(&u)) {
            Some(p) => {
                c.target_pos = p.pos;
                true
            }
            None => false,
        }
    }

    /// Target direction towards the target player's cell centre.
    fn target_direction(&self, t: &Thing, c: &mut Creature) -> i32 {
        let tp = c.target_pos;
        c.target_angle = wrap_angle((tp.y.floor() + 0.5 - t.pos.y).atan2(tp.x.floor() + 0.5 - t.pos.x));
        direction_of(c.target_angle)
    }

    fn zombie_goto_player(&mut self, t: &mut Thing, c: &mut Creature) {
        if !self.brain_target(t, c) {
            self.set_state(t, c, St::Wait);
            return;
        }
        let cur = direction_of(t.angle);
        let (x, y) = (t.pos.x.floor() as i32, t.pos.y.floor() as i32);
        let target = self.target_direction(t, c);
        c.target_direction = target;
        if self.grid.flags_in_direction(x, y, target) & cf::PLAYER != 0 {
            self.set_state_with_direction(t, c, St::Attack, cur, target);
            return;
        }
        let mut scans = self.full_scans;
        let d = self.grid.nav_direction(x, y, cur, target, cf::NON_MOVABLE, false, &mut scans, &mut self.rng);
        self.full_scans = scans;
        if d == -1 {
            self.set_state(t, c, St::Wait);
            return;
        }
        c.target_direction = d;
        self.set_state_with_direction_wait(t, c, St::CellToCell, cur, d);
    }

    fn zombie_attack(&mut self, t: &mut Thing, c: &mut Creature) {
        if c.anim.animate((0.3 * (c.speed * 25.0 * 1.5)).min(1.0)) {
            let (x, y) = self.grid.adj(t.pos.x.floor() as i32, t.pos.y.floor() as i32, direction_of(t.angle));
            if let Some(cell) = self.grid.idx(x, y) {
                let a = Affect {
                    kind: af::ZOMBIE_ATTACK,
                    damage: c.damage,
                    affector_id: t.id,
                    affector_pos: t.pos,
                    affector_angle: t.angle,
                    range: 0.0,
                };
                self.affect_cell(cell, &a);
            }
            let r = c.return_state;
            self.set_state(t, c, St::Sleep);
            c.count = 10.0;
            c.return_state = r;
        }
    }

    // ----- devil ---------------------------------------------------------

    /// Devil `Brain`: may switch to the fireball attack.
    fn devil_brain(&mut self, t: &mut Thing, c: &mut Creature) -> bool {
        if !self.brain_target(t, c) {
            return false;
        }
        if self.devil_attack_decision(t, c) {
            c.damage_multiply = false;
            c.attack_angle = t.pos.angle_to(c.target_pos);
            self.set_state(t, c, St::Attack);
            return true;
        }
        c.can_attack = true;
        false
    }

    fn devil_attack_decision(&mut self, t: &Thing, c: &Creature) -> bool {
        if !c.can_attack || c.fire_rate_count > 0.0 {
            return false;
        }
        let Some(target) = c.target_player.and_then(|u| self.things.get(&u)) else { return false };
        if target.creature().is_none_or(|tc| tc.life <= 0.0) {
            return false;
        }
        let tp = target.pos;
        if direction_of(t.pos.angle_to(tp)) != direction_of(t.angle) {
            return false;
        }
        if t.pos.dist_sqr(tp) > c.attack_range * c.attack_range {
            return false;
        }
        let hit = self.collide_line(t.id, t.pos, tp, super::shots::FIREBALL_COLLIDE_RADIUS, af::LINE_OF_SIGHT, false);
        matches!(hit, Some(h) if h.thing.and_then(|u| self.things.get(&u)).is_some_and(|o| o.is_player()))
    }

    fn devil_goto_player(&mut self, t: &mut Thing, c: &mut Creature) {
        if self.devil_brain(t, c) {
            return;
        }
        if c.target_player.is_none() {
            self.set_state(t, c, St::Wait);
            return;
        }
        let cur = direction_of(t.angle);
        let (x, y) = (t.pos.x.floor() as i32, t.pos.y.floor() as i32);
        let target = self.target_direction(t, c);
        if self.grid.flags_in_direction(x, y, target) & cf::OBJECT != 0 {
            c.attack_angle = angle_of_direction(cur);
            c.damage_multiply = true;
            self.set_state_with_direction(t, c, St::Attack, cur, target);
            return;
        }
        let mut scans = self.full_scans;
        let d = self.grid.nav_direction(x, y, cur, target, cf::NON_MOVABLE, true, &mut scans, &mut self.rng);
        self.full_scans = scans;
        if d == -1 {
            self.set_state(t, c, St::Wait);
            return;
        }
        c.target_direction = d;
        self.set_state_with_direction_wait(t, c, St::CellToCell, cur, d);
    }

    fn devil_attack(&mut self, t: &mut Thing, c: &mut Creature) {
        let (end, new_frame, frame) = c.anim.animate_ret((0.2 * (c.speed * 25.0 * 1.5)).min(1.0));
        if new_frame && frame == 3 {
            // The devil model has no hand nodes, so the original always takes
            // this fallback position.
            let mut p = t.pos + angle_delta(c.attack_angle).normalize(t.radius + t.radius / 2.0);
            p.z = 0.84;
            let kind = Kind::FireBall(FireBall {
                damage: c.attack_damage,
                damage_multiply: c.damage_multiply,
                delta: angle_delta(c.attack_angle) * 0.15,
                initialized: false,
            });
            let f = self.new_thing(p, c.attack_angle, Some(t.uid), kind);
            self.add_thing(f);
            c.fire_rate_count = c.fire_rate;
        }
        if end {
            let r = c.return_state;
            self.set_state(t, c, r);
        }
    }

    fn devil_remove_object(&mut self, t: &mut Thing, c: &mut Creature) {
        let (x, y) = self.grid.adj(t.pos.x.floor() as i32, t.pos.y.floor() as i32, direction_of(t.angle));
        if self.grid.flags(x, y) & cf::OBJECT != 0 {
            if let Some(cell) = self.grid.idx(x, y) {
                let a = Affect {
                    kind: af::DEVIL_ATTACK,
                    damage: 100_000.0,
                    affector_id: t.id,
                    affector_pos: t.pos,
                    affector_angle: t.angle,
                    range: 0.0,
                };
                self.affect_cell(cell, &a);
            }
        } else {
            self.set_state(t, c, St::GotoPlayer);
        }
    }

    // ----- damage --------------------------------------------------------

    /// `CThing_Creature.ProcessAffects`.
    pub(crate) fn process_affects(&mut self, t: &mut Thing, c: &mut Creature) {
        c.return_angle = t.angle;
        let affectors = std::mem::take(&mut t.affectors);
        if c.invincible > 0 {
            return;
        }
        let is_player = c.kind == CreatureKind::Player;
        let damage_active = self.config.mode == Mode::DeathMatch || self.config.damage;
        for a in affectors {
            let away = |amount: f64| {
                let mut d = (t.pos - a.affector_pos).normalize(amount);
                d.z = 0.0;
                d
            };
            match a.kind {
                af::BULLET | af::FIREBALL => {
                    if a.kind == af::BULLET && is_player && !damage_active {
                        continue;
                    }
                    let d = a.damage_at(t.pos);
                    c.life -= d;
                    c.delta = away((d / 5.0 * 2.0 / CELL_PX).max(0.3) / c.mass);
                    t.angle = wrap_angle(c.delta.angle_z() + PI);
                    self.set_state(t, c, St::BulletHit);
                }
                af::EXPLOSION => {
                    if is_player && !damage_active {
                        continue;
                    }
                    let d = a.damage_at(t.pos);
                    c.life -= d;
                    c.delta = away((d / 5.0 * 2.0 / CELL_PX / c.mass).min(0.3));
                    t.angle = wrap_angle(c.delta.angle_z() + PI);
                    self.set_state(t, c, St::ExplosionHit);
                }
                af::ZOMBIE_ATTACK => {
                    let d = a.damage_at(t.pos);
                    c.life -= d;
                    c.delta = away((d / 5.0 / CELL_PX / c.mass).max(0.3));
                    t.angle = wrap_angle(c.delta.angle_z() + PI);
                    self.set_state(t, c, St::ZombieHit);
                }
                _ => {}
            }
        }
    }

    /// `State_BulletHit_Init`.
    fn hit_init(&mut self, t: &mut Thing, c: &mut Creature) {
        c.count = 0.0;
        let mut l = c.delta.length();
        while l >= 0.01 {
            c.count += 1.0;
            l *= 0.65;
        }
        self.blood(t.pos);
        self.clear_collide_cell(c);
        c.anim.set(if self.rng.below(2) == 0 { AnimId::Hit1 } else { AnimId::Hit2 });
        c.anim.frame = 0.0;
        if c.kind != CreatureKind::Player {
            self.sound(Sfx::ZombieHurt(c.sound_variant));
        }
        if self.grid.flags_at(t.pos) & cf::STATIC_IMPASSABLE != 0 {
            c.delta = V3::ZERO;
        }
    }

    /// `State_BulletHit` (also explosion and zombie hits).
    fn hit_state(&mut self, t: &mut Thing, c: &mut Creature) {
        let mut delta = c.delta;
        let p = self.creature_collide(t, &mut delta);
        c.delta = delta;
        if p.is_nan() {
            t.flags |= tf::DEAD;
            self.set_state(t, c, St::Dying);
            return;
        }
        t.pos = p;
        self.mapwho_move(t);
        c.delta = c.delta * 0.65;
        if c.state != St::ExplosionHit {
            self.blood(t.pos);
        }
        if c.life <= 0.0 {
            t.affect_flags = 0;
            t.flags |= tf::DEAD;
        }
        c.count -= 1.0;
        if c.count < 0.0 {
            if self.check_for_dead(t, c) {
                return;
            }
            t.angle = c.return_angle;
            self.set_state(t, c, St::Sleep);
            c.count = 3.0;
            c.return_state = c.base_state;
        }
    }

    fn check_for_dead(&mut self, t: &mut Thing, c: &mut Creature) -> bool {
        if c.life <= 0.0 || t.flags & tf::DEAD != 0 {
            self.set_state(t, c, St::Dying);
            true
        } else {
            false
        }
    }

    fn dying_init(&mut self, t: &mut Thing, c: &mut Creature) {
        self.sound(if c.kind == CreatureKind::Player { Sfx::PlayerScream } else { Sfx::ZombieHurt((c.sound_variant + 1) % 4) });
        self.clear_collide_cell(c);
        t.flags &= !tf::COLLIDABLE;
        t.affect_flags = 0;
        c.anim.set(AnimId::Dying);
        c.anim.frame = 0.0;
        c.count = 0.0;
        let snapshot = t.clone();
        self.log_kill(&snapshot, c);
    }

    fn dead_init(&mut self, t: &mut Thing, c: &mut Creature) {
        c.count = self.fps * if c.kind == CreatureKind::Player { 4.0 } else { 2.0 };
        t.flags |= tf::SORT_FLOOR;
        self.clear_collide_cell(c);
        c.anim.set(AnimId::Dead);
        self.blood(t.pos);
    }
}
