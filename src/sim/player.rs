//! Player control, weapons and pickups (`CThing_Creature_Player`,
//! `CThing_Weapon.Update`, every weapon's `Fire`).

use super::grid::cf;
use super::gun_offsets;
use super::math::{V3, angle_delta, clamp, sprite_direction, wrap_angle};
use super::thing::{AnimId, Bullet, Creature, Fx, FxKind, Grenade, Kind, PlayerData, Rocket, Slot, St, Thing, Trap, TrapState, af, tf};
use super::upgrades::UpClass;
use super::weapon::{Weapon, WeaponKind};
use super::{Mode, MsgColor, Sfx, World};

pub(crate) fn new_player_data(index: usize) -> PlayerData {
    let slots = WeaponKind::ALL.iter().map(|&k| Slot { active: false, weapon: Weapon::new(k) }).collect();
    PlayerData {
        index,
        slots,
        current: WeaponKind::Pistol,
        controls: Default::default(),
        select_keys: false,
        visible: true,
        walking: false,
    }
}

/// Muzzle offset table of a gun pose, `None` for weapons without one.
fn gun_table(k: WeaponKind) -> Option<&'static [[f64; 3]; 16]> {
    match k {
        WeaponKind::Pistol => Some(&gun_offsets::PISTOL),
        WeaponKind::Uzi => Some(&gun_offsets::UZI),
        WeaponKind::Shotgun => Some(&gun_offsets::SHOTGUN),
        WeaponKind::Rocket => Some(&gun_offsets::ROCKET),
        WeaponKind::Railgun => Some(&gun_offsets::RAILGUN),
        _ => None,
    }
}

/// `GetWeaponPosition`. Non-gun weapons use poses without a gun node, so they
/// fall back to the player's own position.
pub fn weapon_position(pos: V3, angle: f64, k: WeaponKind) -> V3 {
    match gun_table(k) {
        Some(tab) => {
            let o = tab[sprite_direction(angle, 16) as usize];
            pos + V3::new(o[0], o[1], o[2])
        }
        None => pos,
    }
}

impl World {
    /// Remainder of the player's `Process_Init`.
    pub(crate) fn player_init(&mut self, t: &mut Thing, c: &mut Creature) {
        self.set_collide_direction(c, t.pos, cf::PLAYER);
        t.affect_flags = af::BULLET | af::EXPLOSION | af::ZOMBIE_ATTACK | af::LINE_OF_SIGHT | af::FIREBALL;
        c.speed = 0.16;
        c.mass = 2.0;
        t.height = 1.5;
        c.life = 200.0;
        c.max_life = 200.0;
        let single = self.upgrades.total_player_count == 1;
        if let Some(pd) = c.player.as_mut() {
            pd.select_keys = single;
            pd.controls.fire.renew();
            pd.slots[WeaponKind::Pistol.index()].active = true;
        }
        self.add_weapon(c, WeaponKind::Pistol);
        self.select_weapon(t, c, WeaponKind::Pistol);
        self.set_state(t, c, St::PlayerControl);
        c.invincible = 200;
    }

    /// Player `Process_Normal`.
    pub(crate) fn player_process_normal(&mut self, t: &mut Thing, c: &mut Creature) {
        self.creature_process_normal(t, c);
        self.set_collide_direction(c, t.pos, cf::PLAYER);
        if c.invincible > 0 {
            c.invincible -= 1;
        }
        if let Some(pd) = c.player.as_mut() {
            pd.visible = !(c.invincible > 0 && c.invincible % 2 == 1) && c.state != St::Respawn;
        }
    }

    /// `State_PlayerControl`.
    pub(crate) fn player_control(&mut self, t: &mut Thing, c: &mut Creature) {
        if c.life > 0.0 && c.life < c.max_life {
            c.life = (c.life + c.max_life / (self.fps * 30.0)).min(c.max_life);
        }
        let Some(pd) = c.player.as_mut() else { return };
        let k = &pd.controls;
        let dx = if k.left.is_down() {
            -1.0
        } else if k.right.is_down() {
            1.0
        } else {
            0.0
        };
        let dy = if k.up.is_down() {
            -1.0
        } else if k.down.is_down() {
            1.0
        } else {
            0.0
        };
        c.delta = V3::new(dx, dy, 0.0) * c.speed;
        if !c.delta.is_zero() {
            t.angle = wrap_angle(dy.atan2(dx));
        }
        self.keep_distance(t, c);
        let mut delta = c.delta;
        let p = self.player_collide(t, &mut delta);
        c.delta = delta;
        let moved = p != t.pos;
        t.pos = p;
        let cell_moved = self.mapwho_move(t);
        let walking = moved || cell_moved;

        let mut chosen: Option<WeaponKind> = None;
        if let Some(pd) = c.player.as_mut() {
            pd.walking = walking;
            if pd.select_keys {
                for kind in WeaponKind::ALL {
                    if pd.controls.select[kind.key()].is_released() {
                        chosen = Some(kind);
                    }
                }
            }
        }
        if c.player.as_mut().is_some_and(|pd| pd.controls.next.is_released()) {
            chosen = self.cycle_weapon(t.uid, c, 1);
        }
        if c.player.as_mut().is_some_and(|pd| pd.controls.prev.is_released()) {
            chosen = self.cycle_weapon(t.uid, c, -1);
        }
        if let Some(kind) = chosen {
            if let Some(pd) = c.player.as_mut() {
                pd.controls.fire.renew();
            }
            self.select_weapon(t, c, kind);
        }
        self.weapon_update(t, c);

        if let Some(pd) = c.player.as_ref() {
            let id = AnimId::for_weapon(pd.current, walking);
            if id != c.anim.id {
                c.anim.set(id);
            } else {
                c.anim.animate(c.speed * 2.0);
            }
        }
    }

    /// `KeepDistance`: the co-op leash of 19 × 13 cells.
    fn keep_distance(&self, t: &Thing, c: &mut Creature) {
        if self.config.mode != Mode::Coop {
            return;
        }
        let Some(o) = self.other_player(t.uid).and_then(|u| self.things.get(&u)) else { return };
        if o.is_dead() {
            return;
        }
        let (op, p) = (o.pos, t.pos);
        let (nx, ny) = ((op.x - (p.x + c.delta.x)).abs(), (op.y - (p.y + c.delta.y)).abs());
        if nx > (op.x - p.x).abs() && nx > 19.0 {
            c.delta.x = 0.0;
        }
        if ny > (op.y - p.y).abs() && ny > 13.0 {
            c.delta.y = 0.0;
        }
    }

    // ----- weapon inventory ---------------------------------------------

    /// Number of live charge packs owned by a player.
    fn charge_packs_of(&self, owner: u32) -> Vec<u32> {
        self.things
            .values()
            .filter(|o| o.parent == Some(owner) && !o.deleted && matches!(&o.kind, Kind::Trap(m) if m.charge))
            .map(|o| o.uid)
            .collect()
    }

    /// `WeaponEmpty`, including the charge-pack override.
    fn weapon_empty(&self, owner: u32, w: &Weapon) -> bool {
        if w.kind == WeaponKind::ChargePack {
            self.charge_packs_of(owner).is_empty() && w.ammo <= 0
        } else {
            w.empty()
        }
    }

    /// `AddWeapon`: a fresh instance with current upgrades applied.
    fn add_weapon(&mut self, c: &mut Creature, k: WeaponKind) {
        let class = self.upgrades.class(UpClass::Weapon(k)).cloned();
        if let Some(pd) = c.player.as_mut() {
            let mut w = Weapon::new(k);
            w.apply_upgrades(class.as_ref());
            pd.slots[k.index()].weapon = w;
        }
    }

    /// `NewWeapon` on a player that is in the collection.
    pub(crate) fn new_weapon(&mut self, uid: u32, k: WeaponKind) {
        let Some(mut t) = self.things.remove(&uid) else { return };
        let mut kind = std::mem::replace(&mut t.kind, Kind::None);
        if let Kind::Creature(c) = &mut kind {
            if let Some(pd) = c.player.as_mut() {
                pd.slots[k.index()].active = true;
            }
            self.add_weapon(c, k);
        }
        t.kind = kind;
        self.things.insert(uid, t);
    }

    /// `ResetWeapons`: empty everything but the pistol.
    pub(crate) fn reset_player_weapons(&mut self, uid: u32) {
        let Some(mut t) = self.things.remove(&uid) else { return };
        let mut kind = std::mem::replace(&mut t.kind, Kind::None);
        if let Kind::Creature(c) = &mut kind {
            if let Some(pd) = c.player.as_mut() {
                for s in pd.slots.iter_mut().filter(|s| s.weapon.kind != WeaponKind::Pistol) {
                    s.weapon.empty_out();
                }
            }
            self.select_weapon(&t, c, WeaponKind::Pistol);
        }
        t.kind = kind;
        self.things.insert(uid, t);
    }

    /// `SelectWeapon`.
    pub(crate) fn select_weapon(&mut self, t: &Thing, c: &mut Creature, k: WeaponKind) {
        let Some(pd) = c.player.as_ref() else { return };
        let slot = &pd.slots[k.index()];
        if !slot.active || self.weapon_empty(t.uid, &slot.weapon) {
            return;
        }
        let changed = pd.current != k;
        let packs = !self.charge_packs_of(t.uid).is_empty();
        if changed && self.config.mode == Mode::Single {
            self.message(format!("{} selected!", k.name()), MsgColor::Info);
        }
        if let Some(pd) = c.player.as_mut() {
            pd.current = k;
            let w = pd.weapon_mut();
            w.fire_rate_count = 0;
            if k == WeaponKind::ChargePack {
                w.detonate = packs && w.ammo <= 0;
            }
        }
    }

    /// `NextWeapon` (`dir = 1`) / `PrevWeapon` (`dir = -1`).
    fn cycle_weapon(&self, uid: u32, c: &Creature, dir: i32) -> Option<WeaponKind> {
        let pd = c.player.as_ref()?;
        let n = WeaponKind::ALL.len() as i32;
        let cur = pd.current.index() as i32;
        (1..n)
            .map(|i| WeaponKind::ALL[(cur + dir * i).rem_euclid(n) as usize])
            .find(|k| pd.slots[k.index()].active && !self.weapon_empty(uid, &pd.slots[k.index()].weapon))
    }

    /// `CThing_Weapon.Update` for the selected weapon.
    fn weapon_update(&mut self, t: &mut Thing, c: &mut Creature) {
        let Some(kind) = c.player.as_ref().map(|p| p.current) else { return };
        let class = self.upgrades.class(UpClass::Weapon(kind)).cloned();
        let empty = {
            let pd = c.player.as_mut().expect("player");
            pd.weapon_mut().apply_upgrades(class.as_ref());
            let w = pd.weapon().clone();
            self.weapon_empty(t.uid, &w)
        };
        if empty {
            self.message(format!("{} is out of ammo!", kind.name()), MsgColor::Critical);
            self.select_weapon(t, c, WeaponKind::Pistol);
            return;
        }
        let tick = self.tick;
        let fps = self.fps;
        let pd = c.player.as_mut().expect("player");
        let w = pd.weapon_mut();
        w.fire_rate_count -= 1;
        if w.fire_rate_count > 0 {
            return;
        }
        w.fire_rate_count = 0;
        let fire = if w.auto {
            pd.controls.fire.is_down().then_some(0.0)
        } else if w.on_release {
            let t_pressed = pd.controls.fire.t_pressed;
            pd.controls.fire.is_released().then(|| (tick.saturating_sub(t_pressed)) as f64 / fps)
        } else {
            pd.controls.fire.is_pressed().then_some(0.0)
        };
        if let Some(hold) = fire {
            self.fire_weapon(t, c, hold);
        }
    }

    /// Every weapon's `Fire`.
    fn fire_weapon(&mut self, t: &mut Thing, c: &mut Creature, hold_seconds: f64) {
        let Some(pd) = c.player.as_mut() else { return };
        let kind = pd.current;
        let muzzle = weapon_position(t.pos, t.angle, kind);
        let angle = t.angle;
        let owner = t.uid;
        let w = pd.weapon_mut();
        let (damage, range, bang, cluster) = (w.damage, w.range, w.bigger_bang, w.cluster);
        match kind {
            WeaponKind::Pistol | WeaponKind::Uzi | WeaponKind::Railgun => {
                w.decrement_ammo();
                self.muzzle_flash(muzzle, angle, kind);
                // The pistol passes a literal range of 8.
                let range = if kind == WeaponKind::Pistol { 8.0 } else { range };
                self.fire_bullet(muzzle, angle, owner, damage, range, false, kind == WeaponKind::Railgun);
                self.sound(match kind {
                    WeaponKind::Pistol => Sfx::PistolFire,
                    WeaponKind::Uzi => Sfx::UziFire,
                    _ => Sfx::RailgunFire,
                });
            }
            WeaponKind::Shotgun => {
                w.decrement_ammo();
                let pellets = w.shotgun_pellets();
                self.muzzle_flash(muzzle, angle, kind);
                self.sound(Sfx::ShotgunFire);
                for (deg, delay) in pellets {
                    self.fire_bullet(muzzle, angle + deg.to_radians(), owner, damage, range, delay, false);
                }
            }
            WeaponKind::Rocket => {
                w.decrement_ammo();
                let kind = Kind::Rocket(Rocket { damage, bang, cluster, delta: V3::ZERO, initialized: false });
                let r = self.new_thing(muzzle, angle, Some(owner), kind);
                self.add_thing(r);
                self.sound(Sfx::RocketFire);
            }
            WeaponKind::Grenade => {
                let power = clamp(hold_seconds, 0.25, 0.75);
                let kind = Kind::Grenade(Grenade { shell: false, damage, bang, cluster, power, life: 60, delta: V3::ZERO, initialized: false });
                let g = self.new_thing(muzzle, angle, Some(owner), kind);
                self.add_thing(g);
                w.decrement_ammo();
            }
            WeaponKind::Barrel | WeaponKind::FakeWall | WeaponKind::Mine => {
                let Some(cell) = self.grid.cell_at(muzzle) else { return };
                if self.grid.child_count(cell) <= 1 {
                    w.decrement_ammo();
                    match kind {
                        WeaponKind::Barrel => {
                            self.add_barrel(muzzle, Some(owner), damage);
                            self.sound(Sfx::BarrelPlace);
                        }
                        WeaponKind::FakeWall => {
                            self.add_wall(muzzle, Some(owner));
                            self.sound(Sfx::BarrelPlace);
                        }
                        _ => {
                            self.add_trap(muzzle, angle, owner, damage, false);
                            self.sound(Sfx::MinePlace);
                        }
                    }
                }
            }
            WeaponKind::ChargePack => {
                if w.detonate {
                    w.detonate = false;
                    for uid in self.charge_packs_of(owner) {
                        if let Some(Kind::Trap(m)) = self.things.get_mut(&uid).map(|o| &mut o.kind) {
                            m.detonate = true;
                        }
                    }
                } else {
                    self.sound(Sfx::MinePlace);
                    let Some(cell) = self.grid.cell_at(muzzle) else { return };
                    if self.grid.child_count(cell) <= 1 {
                        if let Some(pd) = c.player.as_mut() {
                            let w = pd.weapon_mut();
                            w.detonate = true;
                            w.decrement_ammo();
                        }
                        self.add_trap(muzzle, angle, owner, damage, true);
                    }
                }
            }
        }
    }

    fn muzzle_flash(&mut self, p: V3, angle: f64, k: WeaponKind) {
        let kind = Kind::Fx(Fx { kind: FxKind::MuzzleFlash(k), frame: 0.0, delta: V3::ZERO, initialized: false });
        let f = self.new_thing(p, angle, None, kind);
        self.add_thing(f);
    }

    /// `new CThing_Shot_Bullet` / `CThing_Shot_Railgun`.
    #[allow(clippy::too_many_arguments)]
    fn fire_bullet(&mut self, p: V3, angle: f64, owner: u32, damage: f64, range: f64, delay: bool, railgun: bool) {
        let dest = p + angle_delta(angle) * range;
        let drift = V3::new(0.0, (self.rng.below(4) + 2) as f64 / 32.0, (self.rng.below(4) + 2) as f64 / 32.0).rotate_z(angle);
        let kind = Kind::Bullet(Bullet { railgun, damage, dest, life: 2, delta: drift, delay, initialized: false });
        let mut b = self.new_thing(p, angle, Some(owner), kind);
        b.alpha = 75.0;
        self.add_thing(b);
    }

    pub(crate) fn add_trap(&mut self, p: V3, angle: f64, owner: u32, damage: f64, charge: bool) -> u32 {
        let kind = Kind::Trap(Trap {
            charge,
            damage,
            bang: 0,
            cluster: false,
            test_flags: 0,
            state: TrapState::Init,
            counter: 0.0,
            detonate: false,
            anim: 0.0,
        });
        let mut t = self.new_thing(p.cell_centre(), angle, Some(owner), kind);
        t.flags |= tf::SORT_FLOOR;
        self.add_thing(t)
    }

    // ----- pickups -------------------------------------------------------

    /// `RandomPickup`: refill a weighted-random weapon or restore full life.
    pub(crate) fn random_pickup(&mut self, uid: u32) -> bool {
        let Some(mut t) = self.things.remove(&uid) else { return false };
        let mut kind = std::mem::replace(&mut t.kind, Kind::None);
        let mut got = false;
        if let Kind::Creature(c) = &mut kind {
            let mut choices: Vec<(Option<WeaponKind>, f64)> = Vec::new();
            let mut sum = 0.0;
            if let Some(pd) = c.player.as_ref() {
                for s in pd.slots.iter().filter(|s| s.active && s.weapon.kind != WeaponKind::Pistol) {
                    let ch = (1.0 - s.weapon.ammo as f64 / s.weapon.total_ammo as f64) * 0.75 + 0.25;
                    sum += ch;
                    choices.push((Some(s.weapon.kind), sum));
                }
            }
            if c.life < c.max_life {
                sum += (1.0 - c.life / c.max_life) * sum;
                choices.push((None, sum));
            }
            let roll = self.rng.f64() * sum;
            if let Some(&(pick, _)) = choices.iter().find(|(_, idx)| roll < *idx) {
                got = true;
                match pick {
                    None => {
                        self.message("Life up!", MsgColor::Info);
                        c.life = c.max_life;
                    }
                    Some(k) => {
                        self.add_weapon(c, k);
                        self.message(format!("Picked up {}", k.name()), MsgColor::Info);
                    }
                }
            }
        }
        t.kind = kind;
        self.things.insert(uid, t);
        got
    }

    // ----- death and respawn ---------------------------------------------

    /// Player `State_Dead`.
    pub(crate) fn player_dead_state(&mut self, t: &mut Thing, c: &mut Creature) {
        if c.count < self.fps {
            t.alpha = c.count / self.fps * 100.0;
            self.player_dead();
        }
        c.count -= 1.0;
        if c.count < 0.0 {
            self.set_state(t, c, St::Respawn);
            c.count = 25.0;
        }
    }

    /// `State_Respawn`.
    pub(crate) fn player_respawn(&mut self, t: &mut Thing, c: &mut Creature) {
        c.count -= 1.0;
        if c.count >= 0.0 {
            return;
        }
        let other = self.other_player(t.uid);
        let Some(sp) = self.spawn_player_position(other) else { return };
        t.alpha = 100.0;
        t.affect_flags = af::BULLET | af::EXPLOSION | af::ZOMBIE_ATTACK | af::LINE_OF_SIGHT | af::FIREBALL;
        t.flags = tf::COLLIDABLE;
        t.pos = sp.pos;
        self.mapwho_move(t);
        t.angle = sp.angle;
        c.invincible = 25 * if self.config.mode == Mode::DeathMatch { 1 } else { 5 };
        c.anim.set(AnimId::Stand);
        self.set_state(t, c, St::PlayerControl);
        c.life = 200.0;
        c.max_life = 200.0;
        if let Some(pd) = c.player.as_mut() {
            pd.controls.fire.renew();
            for s in pd.slots.iter_mut().filter(|s| s.weapon.kind != WeaponKind::Pistol) {
                s.weapon.empty_out();
            }
        }
        self.select_weapon(t, c, WeaponKind::Pistol);
        self.upgrades.level.player_count += 1;
    }
}
