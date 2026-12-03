//! Entities (`Thing/CThing`) and the damage records that pass between them
//! (`Thing/Affect`).

use super::grid::CellId;
use super::input::Controls;
use super::math::V3;
use super::weapon::{Weapon, WeaponKind};

/// `CThing.mFlag_*`.
pub mod tf {
    pub const COLLIDABLE: u32 = 1;
    pub const SORT_FLOOR: u32 = 16;
    pub const DEAD: u32 = 32;
}

/// `CThing_Affect.mAffect_*`.
pub mod af {
    pub const BULLET: u32 = 1;
    pub const EXPLOSION: u32 = 4;
    pub const ZOMBIE_ATTACK: u32 = 64;
    pub const LINE_OF_SIGHT: u32 = 128;
    pub const DEVIL_ATTACK: u32 = 256;
    pub const FIREBALL: u32 = 512;
}

/// One pending damage event (`CThing_Affect` and subclasses).
#[derive(Clone, Debug)]
pub struct Affect {
    pub kind: u32,
    pub damage: f64,
    /// `mAffector.mID`: things with this id are never affected.
    pub affector_id: u32,
    pub affector_pos: V3,
    pub affector_angle: f64,
    /// Explosion radius (`CThing_Affect_Explosion.mRange`).
    pub range: f64,
}

impl Affect {
    /// `AffectThing`: damage dealt to a thing at `target`.
    pub fn damage_at(&self, target: V3) -> f64 {
        if self.kind != af::EXPLOSION {
            return self.damage;
        }
        let d = target.dist2d(self.affector_pos);
        if d > self.range {
            return 0.0;
        }
        let r = d / self.range;
        if r <= 0.5 {
            self.damage
        } else if r <= 0.75 {
            self.damage * 0.75
        } else {
            self.damage * 0.5
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CreatureKind {
    Player,
    Zombie,
    Devil,
}

/// Creature state machine states (`State_*`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum St {
    None,
    EnterMap,
    GotoPlayer,
    CellToCell,
    Turn,
    Sleep,
    Wait,
    Attack,
    BulletHit,
    ExplosionHit,
    ZombieHit,
    Dying,
    Dead,
    Respawn,
    PlayerControl,
    RemoveObject,
}

/// Animation sets; frame counts come from `decompiled/models/xsi_info.json`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AnimId {
    Stand,
    Walk,
    Attack,
    Hit1,
    Hit2,
    Dying,
    Dead,
    GunStand(WeaponKind),
    GunWalk(WeaponKind),
}

impl AnimId {
    pub fn frames(self) -> f64 {
        match self {
            AnimId::Stand | AnimId::Dead | AnimId::GunStand(_) => 1.0,
            AnimId::Walk | AnimId::Dying | AnimId::GunWalk(_) => 5.0,
            AnimId::Attack => 4.0,
            AnimId::Hit1 | AnimId::Hit2 => 2.0,
        }
    }

    /// Weapon-specific pose; non-gun weapons mimic the plain stand/walk.
    pub fn for_weapon(k: WeaponKind, walking: bool) -> AnimId {
        let gun = matches!(k, WeaponKind::Pistol | WeaponKind::Uzi | WeaponKind::Shotgun | WeaponKind::Rocket | WeaponKind::Railgun);
        match (gun, walking) {
            (true, true) => AnimId::GunWalk(k),
            (true, false) => AnimId::GunStand(k),
            (false, true) => AnimId::Walk,
            (false, false) => AnimId::Stand,
        }
    }
}

/// `CDrawPrimitive_XSI_Animation` playback state.
#[derive(Clone, Copy, Debug)]
pub struct Anim {
    pub id: AnimId,
    pub frame: f64,
}

impl Anim {
    pub fn new(id: AnimId) -> Anim {
        Anim { id, frame: 0.0 }
    }

    /// `SetAnimation`: only restarts when the animation actually changes.
    pub fn set(&mut self, id: AnimId) {
        if self.id != id {
            self.id = id;
            self.frame = 0.0;
        }
    }

    /// `Animate`: returns true on the tick the animation wraps.
    pub fn animate(&mut self, speed: f64) -> bool {
        let n = self.id.frames();
        let old = self.frame;
        let new = self.frame + speed;
        self.frame = new % n;
        new >= n && new > old
    }

    /// `Animate_RetObj`: (anim_end, new_frame, frame_index).
    pub fn animate_ret(&mut self, speed: f64) -> (bool, bool, i32) {
        let n = self.id.frames();
        let old = self.frame;
        let new = self.frame + speed;
        self.frame = new % n;
        (new >= n && new > old, old.floor() != new.floor(), self.frame.floor() as i32)
    }

    /// `QAnimate`.
    pub fn qanimate(&mut self, speed: f64) {
        self.frame = (self.frame + speed) % self.id.frames();
    }
}

/// One weapon slot of a player (`mWeapons[...]`).
#[derive(Clone, Debug)]
pub struct Slot {
    pub active: bool,
    pub weapon: Weapon,
}

#[derive(Clone, Debug)]
pub struct PlayerData {
    pub index: usize,
    pub slots: Vec<Slot>,
    pub current: WeaponKind,
    pub controls: Controls,
    pub select_keys: bool,
    pub visible: bool,
    pub walking: bool,
}

impl PlayerData {
    pub fn weapon(&self) -> &Weapon {
        &self.slots[self.current.index()].weapon
    }

    pub fn weapon_mut(&mut self) -> &mut Weapon {
        &mut self.slots[self.current.index()].weapon
    }
}

/// Player, zombie and devil (`Thing/Creature/*`).
#[derive(Clone, Debug)]
pub struct Creature {
    pub kind: CreatureKind,
    pub initialized: bool,
    pub life: f64,
    pub max_life: f64,
    pub speed: f64,
    pub mass: f64,
    pub state: St,
    pub return_state: St,
    pub base_state: St,
    pub count: f64,
    pub delta: V3,
    pub target_angle: f64,
    pub angle_delta: f64,
    /// `mNewCell` and the flag stamped on it.
    pub reserved: Option<CellId>,
    pub reserved_flags: u32,
    pub anim: Anim,
    pub anim_speed: f64,
    pub return_angle: f64,
    pub target_player: Option<u32>,
    pub target_pos: V3,
    pub target_direction: i32,
    pub direction_cell: (i32, i32),
    pub score: i64,
    pub damage: f64,
    pub invincible: i32,
    // Devil only.
    pub fire_rate: f64,
    pub fire_rate_count: f64,
    pub attack_range: f64,
    pub attack_damage: f64,
    pub can_attack: bool,
    pub attack_angle: f64,
    pub damage_multiply: bool,
    pub sound_variant: u8,
    pub player: Option<Box<PlayerData>>,
}

impl Creature {
    pub fn new(kind: CreatureKind) -> Creature {
        Creature {
            kind,
            initialized: false,
            life: 100.0,
            max_life: 100.0,
            speed: 0.0,
            mass: 1.0,
            state: St::None,
            return_state: St::None,
            base_state: St::None,
            count: 0.0,
            delta: V3::ZERO,
            target_angle: 0.0,
            angle_delta: 0.0,
            reserved: None,
            reserved_flags: 0,
            anim: Anim::new(AnimId::Stand),
            anim_speed: 0.0,
            return_angle: 0.0,
            target_player: None,
            target_pos: V3::ZERO,
            target_direction: 0,
            direction_cell: (0, 0),
            score: 0,
            damage: 0.0,
            invincible: 0,
            fire_rate: 0.0,
            fire_rate_count: 0.0,
            attack_range: 0.0,
            attack_damage: 0.0,
            can_attack: false,
            attack_angle: 0.0,
            damage_multiply: false,
            sound_variant: 0,
            player: None,
        }
    }

    pub fn is_dying(&self) -> bool {
        matches!(self.state, St::Dying | St::Dead | St::Respawn)
    }
}

/// Processing phase shared by the static objects.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ObjState {
    Init,
    PlayerOnCell,
    GrowRadius,
    Normal,
    Sleep,
    FadeOut,
}

#[derive(Clone, Debug)]
pub struct Barrel {
    pub damage: f64,
    pub bang: u8,
    pub cluster: bool,
    pub state: ObjState,
}

#[derive(Clone, Debug)]
pub struct Wall {
    pub life: f64,
    pub max_life: f64,
    pub state: ObjState,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrapState {
    Init,
    WaitClear,
    Armed,
    Detonate,
}

/// Claymore (`CThing_Object_Mine`) and charge pack (`CThing_Object_ChargePack`).
#[derive(Clone, Debug)]
pub struct Trap {
    pub charge: bool,
    pub damage: f64,
    pub bang: u8,
    pub cluster: bool,
    pub test_flags: u32,
    pub state: TrapState,
    pub counter: f64,
    pub detonate: bool,
    pub anim: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PickupState {
    Init,
    Normal,
    Hidden,
    TimedInit,
    Timed,
}

#[derive(Clone, Debug)]
pub struct Pickup {
    pub state: PickupState,
    pub reappear: f64,
    pub delete_counter: f64,
    pub delete_on_pickup: bool,
}

/// Hitscan tracer (`CThing_Shot_Bullet`, `CThing_Shot_Railgun`).
#[derive(Clone, Debug)]
pub struct Bullet {
    pub railgun: bool,
    pub damage: f64,
    pub dest: V3,
    pub life: i32,
    pub delta: V3,
    pub delay: bool,
    pub initialized: bool,
}

#[derive(Clone, Debug)]
pub struct Rocket {
    pub damage: f64,
    pub bang: u8,
    pub cluster: bool,
    pub delta: V3,
    pub initialized: bool,
}

/// Grenade or cluster shell (`CThing_Shot_Grenade`, `CThing_Shot_ClusterShell`).
#[derive(Clone, Debug)]
pub struct Grenade {
    pub shell: bool,
    pub damage: f64,
    pub bang: u8,
    pub cluster: bool,
    pub power: f64,
    pub life: i32,
    pub delta: V3,
    pub initialized: bool,
}

#[derive(Clone, Debug)]
pub struct FireBall {
    pub damage: f64,
    pub damage_multiply: bool,
    pub delta: V3,
    pub initialized: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExplosionState {
    Init,
    Delay,
    Anim,
}

#[derive(Clone, Debug)]
pub struct Explosion {
    pub damage: f64,
    pub range: f64,
    pub delay: i32,
    pub bang: u8,
    pub cluster: bool,
    pub state: ExplosionState,
    pub frame: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FxKind {
    MuzzleFlash(WeaponKind),
    BulletHit,
    RocketSmoke,
    SmokeCloud,
}

/// Purely visual effects (`Thing/Effect/*`).
#[derive(Clone, Debug)]
pub struct Fx {
    pub kind: FxKind,
    pub frame: f64,
    pub delta: V3,
    pub initialized: bool,
}

#[derive(Clone, Debug)]
pub enum Kind {
    /// Placeholder while a thing's kind is borrowed during processing.
    None,
    Creature(Box<Creature>),
    Barrel(Barrel),
    Wall(Wall),
    Trap(Trap),
    Pickup(Pickup),
    Bullet(Bullet),
    Rocket(Rocket),
    Grenade(Grenade),
    FireBall(FireBall),
    Explosion(Explosion),
    Fx(Fx),
}

/// Base entity (`CThing`).
#[derive(Clone, Debug)]
pub struct Thing {
    /// `mUniqueID`: allocation order, also the processing order.
    pub uid: u32,
    /// `mID`: inherited from the parent; affects skip things sharing it.
    pub id: u32,
    pub parent: Option<u32>,
    pub pos: V3,
    pub angle: f64,
    pub radius: f64,
    pub height: f64,
    pub flags: u32,
    pub affect_flags: u32,
    pub affectors: Vec<Affect>,
    /// Mapwho cell.
    pub cell: Option<CellId>,
    /// `Object` flag owner for barrels/walls (`mCurrentCell`).
    pub object_cell: Option<CellId>,
    pub deleted: bool,
    pub alpha: f64,
    /// Class counted in `mThingCounters` (zombie/devil), fixed when added.
    /// Stored separately because `kind` is swapped out while the thing is
    /// being processed, and a corpse deletes itself during processing.
    pub tally: Option<CreatureKind>,
    pub kind: Kind,
}

impl Thing {
    pub fn creature(&self) -> Option<&Creature> {
        match &self.kind {
            Kind::Creature(c) => Some(c),
            _ => None,
        }
    }

    pub fn creature_mut(&mut self) -> Option<&mut Creature> {
        match &mut self.kind {
            Kind::Creature(c) => Some(c),
            _ => None,
        }
    }

    pub fn player(&self) -> Option<&PlayerData> {
        self.creature().and_then(|c| c.player.as_deref())
    }

    pub fn is_player(&self) -> bool {
        self.player().is_some()
    }

    pub fn is_dead(&self) -> bool {
        self.flags & tf::DEAD != 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn explosion_falloff_steps() {
        let a = Affect {
            kind: af::EXPLOSION,
            damage: 100.0,
            affector_id: 0,
            affector_pos: V3::ZERO,
            affector_angle: 0.0,
            range: 2.0,
        };
        assert_eq!(a.damage_at(V3::new(1.0, 0.0, 0.0)), 100.0);
        assert_eq!(a.damage_at(V3::new(1.5, 0.0, 0.0)), 75.0);
        assert_eq!(a.damage_at(V3::new(1.9, 0.0, 0.0)), 50.0);
        assert_eq!(a.damage_at(V3::new(2.1, 0.0, 0.0)), 0.0);
    }

    #[test]
    fn animate_reports_wrap() {
        let mut a = Anim::new(AnimId::Attack);
        let mut ticks = 0;
        while !a.animate(0.2475) {
            ticks += 1;
        }
        assert_eq!(ticks, 16); // ends on the 17th call at zombie level-1 speed
    }
}
