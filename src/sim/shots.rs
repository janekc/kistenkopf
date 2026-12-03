//! Projectiles (`Thing/Shot/*`).

use super::grid::Rect;
use super::math::{CELL_PX, V3, angle_delta};
use super::thing::{Affect, Bullet, Explosion, ExplosionState, FireBall, Fx, FxKind, Grenade, Kind, Rocket, Thing, af};
use super::{Sfx, World};

/// `CThing_Shot_FireBall.mCollideRadius`, also the devil line-of-sight radius.
pub const FIREBALL_COLLIDE_RADIUS: f64 = 0.1;
/// Bullet ray half-width.
const BULLET_RADIUS: f64 = 0.04;

/// `CThing_Effect_Explosion` range for a damage value.
pub fn explosion_range(damage: f64) -> f64 {
    2.0 + (damage - 100.0).max(0.0) * 0.005
}

impl World {
    /// Spawn a `CThing_Effect_Explosion`.
    pub(crate) fn add_explosion(&mut self, p: V3, angle: f64, parent: Option<u32>, damage: f64, bang: u8, cluster: bool, delay: i32) -> u32 {
        let kind = Kind::Explosion(Explosion {
            damage,
            range: explosion_range(damage),
            delay,
            bang,
            cluster,
            state: ExplosionState::Init,
            frame: 0.0,
        });
        let mut t = self.new_thing(p, angle, parent, kind);
        t.id = t.uid; // MakeIDUnique: the owner is not exempt.
        self.add_thing(t)
    }

    fn bullet_affect(t: &Thing, damage: f64) -> Affect {
        Affect { kind: af::BULLET, damage, affector_id: t.id, affector_pos: t.pos, affector_angle: t.angle, range: 0.0 }
    }

    /// `CThing_Shot_Bullet` / `CThing_Shot_Railgun`.
    pub(crate) fn process_bullet(&mut self, t: &mut Thing, b: &mut Bullet) {
        if b.delay {
            b.delay = false;
            return;
        }
        if !b.initialized {
            b.initialized = true;
            self.mapwho_move(t);
            if b.railgun {
                if let Some(h) = self.collide_line(t.id, t.pos, b.dest, BULLET_RADIUS, af::BULLET, true) {
                    b.dest.x = h.poi.0;
                    b.dest.y = h.poi.1;
                }
                let a = Self::bullet_affect(t, b.damage);
                self.affect_line(t.id, t.pos, b.dest, BULLET_RADIUS, &a);
            } else if let Some(h) = self.collide_line(t.id, t.pos, b.dest, BULLET_RADIUS, af::BULLET, false) {
                b.dest.x = h.poi.0;
                b.dest.y = h.poi.1;
                if let Some(uid) = h.thing {
                    let a = Self::bullet_affect(t, b.damage);
                    self.affect(uid, &a);
                }
                if self.rng.below(3) == 0 {
                    self.add_fx(b.dest, 0.0, FxKind::BulletHit, V3::ZERO);
                }
                let v = self.rng.below(3) as u8;
                self.sound(Sfx::HitWall(v));
            }
        }
        b.delta = b.delta * 0.75;
        b.dest += b.delta * 0.5;
        t.pos += b.delta;
        b.life -= 1;
        if b.life == 0 {
            self.delete(t);
        }
    }

    /// `CThing_Shot_Rocket`.
    pub(crate) fn process_rocket(&mut self, t: &mut Thing, r: &mut Rocket) {
        if !r.initialized {
            r.initialized = true;
            r.delta = angle_delta(t.angle) * 0.5;
            self.mapwho_move(t);
            t.radius = 0.25;
        }
        if self.rng.below(2) == 1 {
            let back = angle_delta(t.angle) * -0.5;
            self.add_fx(t.pos, t.angle, FxKind::RocketSmoke, back);
        }
        r.delta = r.delta * 1.1;
        let next = t.pos + r.delta;
        if self.collide_line(t.id, t.pos, next, BULLET_RADIUS, af::BULLET, false).is_some() {
            self.delete(t);
            self.add_explosion(t.pos, t.angle, t.parent, r.damage, r.bang, r.cluster, 0);
            return;
        }
        t.pos = next;
        self.mapwho_move(t);
    }

    /// `CThing_Shot_Grenade` and `CThing_Shot_ClusterShell`.
    pub(crate) fn process_grenade(&mut self, t: &mut Thing, g: &mut Grenade) {
        if !g.initialized {
            g.initialized = true;
            t.pos.z = 40.0 / CELL_PX;
            g.delta = angle_delta(t.angle);
            g.delta.z = 0.5;
            g.delta = g.delta * g.power;
            t.radius = 0.1;
        }
        let mut bounced = false;
        g.delta.z -= 0.06;
        if t.pos.z + g.delta.z < 0.0 {
            g.delta.z = g.delta.z.abs();
            if g.delta.z <= 0.06 {
                g.delta.z = 0.0;
            }
            g.delta = g.delta * 0.5;
            t.pos.z = 0.0;
            bounced = true;
        }
        let mut delta = g.delta;
        if self.bounce_collide(t, &mut delta) {
            bounced = true;
            delta.x *= 0.25;
            delta.y *= 0.25;
        }
        g.delta = delta;
        if bounced && g.delta.length() > 0.06 {
            self.sound(Sfx::GrenadeBounce);
        }
        t.pos += g.delta;
        self.mapwho_move(t);
        g.life -= 1;
        if g.life == 0 {
            let parent = t.parent;
            let (bang, cluster) = if g.shell { (0, false) } else { (g.bang, g.cluster) };
            self.add_explosion(t.pos, t.angle, parent, g.damage, bang, cluster, 0);
            self.delete(t);
        }
    }

    /// Cluster shell thrown by an explosion with `ClusterExplode`.
    pub(crate) fn add_cluster_shell(&mut self, p: V3, angle: f64, parent: Option<u32>, damage: f64) {
        let life = 16 + self.rng.below(8);
        let mut delta = angle_delta(angle) * (0.05 + self.rng.f64() * 0.05);
        delta.z = 0.5;
        let kind = Kind::Grenade(Grenade { shell: true, damage, bang: 0, cluster: false, power: 1.0, life, delta, initialized: true });
        let mut s = self.new_thing(p, angle, parent, kind);
        s.radius = 0.1;
        self.add_thing(s);
    }

    /// `CThing_Shot_FireBall`.
    pub(crate) fn process_fireball(&mut self, t: &mut Thing, f: &mut FireBall) {
        if !f.initialized {
            f.initialized = true;
            self.mapwho_move(t);
            t.radius = if f.damage_multiply { 1.0 } else { 0.25 };
        }
        f.delta = f.delta * 1.02;
        if self.generic_collide(t, f.delta) {
            let a = if f.damage_multiply {
                Affect { kind: af::DEVIL_ATTACK, damage: 10_000.0, affector_id: t.id, affector_pos: t.pos, affector_angle: t.angle, range: 0.0 }
            } else {
                Affect { kind: af::FIREBALL, damage: f.damage, affector_id: t.id, affector_pos: t.pos, affector_angle: t.angle, range: 0.0 }
            };
            self.affect_area(Rect::around(t.pos, t.radius), &a);
            self.delete(t);
            return;
        }
        t.pos += f.delta;
        self.mapwho_move(t);
    }

    pub(crate) fn add_fx(&mut self, p: V3, angle: f64, kind: FxKind, delta: V3) {
        let f = self.new_thing(p, angle, None, Kind::Fx(Fx { kind, frame: 0.0, delta, initialized: false }));
        self.add_thing(f);
    }

    /// Visual effects: register in the mapwho, animate, delete at the end.
    pub(crate) fn process_fx(&mut self, t: &mut Thing, f: &mut Fx) {
        if !f.initialized {
            f.initialized = true;
            self.mapwho_move(t);
            if matches!(f.kind, FxKind::MuzzleFlash(_)) {
                self.delete(t);
                return;
            }
        }
        let frames = match f.kind {
            FxKind::MuzzleFlash(_) => 1.0,
            FxKind::BulletHit => 13.0,
            FxKind::RocketSmoke => 6.0,
            FxKind::SmokeCloud => 15.0,
        };
        if f.kind == FxKind::RocketSmoke {
            f.delta = f.delta * 1.2;
            t.pos += f.delta;
            self.mapwho_move(t);
        }
        f.frame += 1.0;
        if f.frame >= frames {
            self.delete(t);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::explosion_range;

    #[test]
    fn explosion_ranges_follow_damage() {
        assert_eq!(explosion_range(100.0), 2.0);
        assert_eq!(explosion_range(150.0), 2.25);
        assert_eq!(explosion_range(250.0), 2.75);
        assert_eq!(explosion_range(50.0), 2.0);
    }
}
