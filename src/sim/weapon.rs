//! Weapon definitions (`Thing/Weapon/*`) and per-weapon upgrade application
//! (`CUpgrades.ApplyUpgrade_Weapon`).

use super::upgrades::{ClassState, Flag};

/// `CThing_Weapon.mInfinateAmmo`.
pub const INFINITE_AMMO: i64 = 999_999;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum WeaponKind {
    Pistol,
    Uzi,
    Shotgun,
    Barrel,
    Grenade,
    FakeWall,
    Mine,
    Rocket,
    ChargePack,
    Railgun,
}

/// Static stats as set in each weapon's constructor.
#[derive(Clone, Copy, Debug)]
pub struct WeaponStats {
    pub fire_rate: i32,
    pub ammo: i64,
    pub damage: f64,
    pub auto: bool,
    pub on_release: bool,
    pub range: f64,
}

impl WeaponKind {
    /// `CThing_Creature_Player.InitWeapons` order; key = (index + 1) % 10.
    pub const ALL: [WeaponKind; 10] = [
        WeaponKind::Pistol,
        WeaponKind::Uzi,
        WeaponKind::Shotgun,
        WeaponKind::Barrel,
        WeaponKind::Grenade,
        WeaponKind::FakeWall,
        WeaponKind::Mine,
        WeaponKind::Rocket,
        WeaponKind::ChargePack,
        WeaponKind::Railgun,
    ];

    pub fn index(self) -> usize {
        self as usize
    }

    /// Number key that selects the weapon in single player.
    pub fn key(self) -> usize {
        (self.index() + 1) % 10
    }

    /// `mNameID`, also the animation prefix (`pistolwalk`, ...).
    pub fn id(self) -> &'static str {
        match self {
            WeaponKind::Pistol => "pistol",
            WeaponKind::Uzi => "uzi",
            WeaponKind::Shotgun => "shotgun",
            WeaponKind::Barrel => "barrel",
            WeaponKind::Grenade => "grenade",
            WeaponKind::FakeWall => "fakewall",
            WeaponKind::Mine => "mine",
            WeaponKind::Rocket => "rocket",
            WeaponKind::ChargePack => "chargepack",
            WeaponKind::Railgun => "railgun",
        }
    }

    /// `mName`.
    pub fn name(self) -> &'static str {
        match self {
            WeaponKind::Pistol => "Pistol",
            WeaponKind::Uzi => "UZI",
            WeaponKind::Shotgun => "Shotgun",
            WeaponKind::Barrel => "Barrels",
            WeaponKind::Grenade => "Grenades",
            WeaponKind::FakeWall => "Fake Walls",
            WeaponKind::Mine => "Claymore",
            WeaponKind::Rocket => "Rocket Launcher",
            WeaponKind::ChargePack => "Charge Packs",
            WeaponKind::Railgun => "Railgun",
        }
    }

    /// `mShortName` (HUD).
    pub fn short_name(self) -> &'static str {
        match self {
            WeaponKind::Pistol => "Pistol",
            WeaponKind::Uzi => "UZI",
            WeaponKind::Shotgun => "Shotgun",
            WeaponKind::Barrel => "Barrels",
            WeaponKind::Grenade => "Grenades",
            WeaponKind::FakeWall => "Walls",
            WeaponKind::Mine => "Mines",
            WeaponKind::Rocket => "Rockets",
            WeaponKind::ChargePack => "Charges",
            WeaponKind::Railgun => "Railgun",
        }
    }

    pub fn base(self) -> WeaponStats {
        let s = |fire_rate, ammo, damage, auto, range| WeaponStats { fire_rate, ammo, damage, auto, on_release: false, range };
        match self {
            WeaponKind::Pistol => s(8, INFINITE_AMMO, 26.0, false, 8.0),
            WeaponKind::Uzi => s(4, 100, 35.0, true, 8.0),
            WeaponKind::Shotgun => s(12, 20, 51.0, false, 7.0),
            WeaponKind::Barrel => s(1, 10, 150.0, false, 0.0),
            WeaponKind::Grenade => WeaponStats { on_release: true, ..s(12, 20, 150.0, false, 6.0) },
            WeaponKind::FakeWall => s(1, 5, 100.0, false, 0.0),
            WeaponKind::Mine => s(1, 10, 100.0, false, 0.0),
            WeaponKind::Rocket => s(12, 20, 250.0, false, 0.0),
            WeaponKind::ChargePack => s(1, 10, 150.0, false, 0.0),
            WeaponKind::Railgun => s(5, 15, 100.0, false, 10.0),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Weapon {
    pub kind: WeaponKind,
    pub fire_rate: i32,
    pub fire_rate_count: i32,
    pub ammo: i64,
    pub total_ammo: i64,
    pub damage: f64,
    pub auto: bool,
    pub on_release: bool,
    pub range: f64,
    /// Shotgun spread level (0, 1 = WideShot, 2 = WiderShot).
    pub wide_shot: u8,
    /// Extra-explosion level (0, 1 = BigBang, 2 = BiggerBang).
    pub bigger_bang: u8,
    pub cluster: bool,
    /// Charge pack: next press detonates instead of placing.
    pub detonate: bool,
    /// `mUpgradeObject.mIDCount`: last upgrade id applied to this instance.
    pub seen_upgrade: Option<u32>,
}

impl Weapon {
    pub fn new(kind: WeaponKind) -> Weapon {
        let b = kind.base();
        Weapon {
            kind,
            fire_rate: b.fire_rate,
            fire_rate_count: 0,
            ammo: b.ammo,
            total_ammo: b.ammo,
            damage: b.damage,
            auto: b.auto,
            on_release: b.on_release,
            range: b.range,
            wide_shot: 0,
            bigger_bang: 0,
            cluster: false,
            detonate: false,
            seen_upgrade: None,
        }
    }

    pub fn infinite(&self) -> bool {
        self.total_ammo == INFINITE_AMMO
    }

    /// `WeaponEmpty` (the charge pack override needs world state and is handled by the caller).
    pub fn empty(&self) -> bool {
        self.ammo <= 0
    }

    /// `DecrementAmmo`.
    pub fn decrement_ammo(&mut self) {
        if !self.infinite() {
            self.ammo -= 1;
        }
        self.fire_rate_count = self.fire_rate;
    }

    /// `EmptyWeapon`.
    pub fn empty_out(&mut self) {
        if !self.infinite() {
            self.ammo = 0;
        }
    }

    /// `CUpgrades.ApplyUpgrade_Weapon`. Only runs when the class received a
    /// new upgrade since the last call; flags are re-applied from the base
    /// stats, so an ammo upgrade refills the weapon every time (original quirk).
    pub fn apply_upgrades(&mut self, class: Option<&ClassState>) {
        let Some(c) = class else { return };
        let Some(id) = c.id_count else { return };
        if self.seen_upgrade == Some(id) {
            return;
        }
        self.seen_upgrade = Some(id);
        let b = self.kind.base();
        if c.has(Flag::FatalDamage) {
            self.damage = b.damage * 10.0;
        } else if c.has(Flag::QuadDamage) {
            self.damage = b.damage * 4.0;
        } else if c.has(Flag::DoubleDamage) {
            self.damage = b.damage * 2.0;
        }
        if c.has(Flag::RapidFire) {
            self.fire_rate = super::math::js_round((b.fire_rate as f64 / 4.0).max(2.0)) as i32;
            self.fire_rate_count = 0;
            self.auto = true;
        } else if c.has(Flag::FastFire) {
            self.auto = true;
        }
        if c.has(Flag::BiggerBang) {
            self.bigger_bang = 2;
        } else if c.has(Flag::BigBang) {
            self.bigger_bang = 1;
        }
        if c.has(Flag::ClusterExplode) {
            self.cluster = true;
        }
        if c.has(Flag::WiderShot) {
            self.wide_shot = 2;
        } else if c.has(Flag::WideShot) {
            self.wide_shot = 1;
        }
        if c.has(Flag::InfinateAmmo) {
            self.total_ammo = INFINITE_AMMO;
            self.ammo = INFINITE_AMMO;
        } else if c.has(Flag::QuadAmmo) {
            self.total_ammo = b.ammo * 4;
            self.ammo = b.ammo * 4;
        } else if c.has(Flag::DoubleAmmo) {
            self.total_ammo = b.ammo * 2;
            self.ammo = b.ammo * 2;
        }
        if c.has(Flag::InfinateRange) {
            self.range = 100.0;
        } else if c.has(Flag::LongShot) {
            self.range = b.range * 1.5;
        }
    }

    /// Shotgun pellet angles in degrees relative to the aim, with the
    /// one-tick delay flag of the outer pair.
    pub fn shotgun_pellets(&self) -> Vec<(f64, bool)> {
        let mut out = vec![(0.0, false)];
        let step = 1.25 * (self.wide_shot as f64 + 1.0);
        let pairs = if self.wide_shot == 0 { 1 } else { 2 };
        let mut a = step;
        for i in 0..pairs {
            out.push((-a, i >= 1));
            out.push((a, i >= 1));
            a += step;
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn class(flags: &[Flag], id: u32) -> ClassState {
        let mut c = ClassState::default();
        for &f in flags {
            c.set(f);
        }
        c.id_count = Some(id);
        c
    }

    #[test]
    fn base_table_matches_decompiled_constructors() {
        let p = Weapon::new(WeaponKind::Pistol);
        assert_eq!((p.damage, p.fire_rate, p.ammo, p.auto, p.range), (26.0, 8, INFINITE_AMMO, false, 8.0));
        let u = Weapon::new(WeaponKind::Uzi);
        assert_eq!((u.damage, u.fire_rate, u.ammo, u.auto), (35.0, 4, 100, true));
        let r = Weapon::new(WeaponKind::Rocket);
        assert_eq!((r.damage, r.fire_rate, r.ammo), (250.0, 12, 20));
        assert!(Weapon::new(WeaponKind::Grenade).on_release);
        assert_eq!(WeaponKind::Railgun.key(), 0);
        assert_eq!(WeaponKind::Pistol.key(), 1);
    }

    #[test]
    fn damage_and_fire_rate_upgrades() {
        let mut p = Weapon::new(WeaponKind::Pistol);
        p.apply_upgrades(Some(&class(&[Flag::FastFire, Flag::DoubleDamage], 1)));
        assert_eq!(p.damage, 52.0);
        assert!(p.auto);
        assert_eq!(p.fire_rate, 8);

        let mut u = Weapon::new(WeaponKind::Uzi);
        u.apply_upgrades(Some(&class(&[Flag::RapidFire, Flag::QuadDamage], 2)));
        assert_eq!(u.fire_rate, 2); // round(max(4/4, 2))
        assert_eq!(u.damage, 140.0);

        let mut r = Weapon::new(WeaponKind::Rocket);
        r.apply_upgrades(Some(&class(&[Flag::RapidFire], 3)));
        assert_eq!(r.fire_rate, 3); // round(12/4)
    }

    #[test]
    fn ammo_upgrades_refill_on_every_later_upgrade() {
        let mut u = Weapon::new(WeaponKind::Uzi);
        u.apply_upgrades(Some(&class(&[Flag::DoubleAmmo], 1)));
        assert_eq!((u.ammo, u.total_ammo), (200, 200));
        u.ammo = 3;
        // Same upgrade id: nothing happens.
        u.apply_upgrades(Some(&class(&[Flag::DoubleAmmo], 1)));
        assert_eq!(u.ammo, 3);
        // Any newer upgrade on the class re-applies DoubleAmmo -> refill.
        u.apply_upgrades(Some(&class(&[Flag::DoubleAmmo, Flag::LongShot], 2)));
        assert_eq!(u.ammo, 200);
        assert_eq!(u.range, 12.0);
    }

    #[test]
    fn shotgun_spread_levels() {
        let mut s = Weapon::new(WeaponKind::Shotgun);
        assert_eq!(s.shotgun_pellets(), vec![(0.0, false), (-1.25, false), (1.25, false)]);
        s.wide_shot = 1;
        assert_eq!(s.shotgun_pellets(), vec![(0.0, false), (-2.5, false), (2.5, false), (-5.0, true), (5.0, true)]);
        s.wide_shot = 2;
        assert_eq!(s.shotgun_pellets().len(), 5);
        assert_eq!(s.shotgun_pellets()[4], (7.5, true));
    }
}
