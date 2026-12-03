//! Levels, combo multiplier and unlocks (`World.CUpgrades`).

use std::collections::BTreeMap;

use super::weapon::WeaponKind;

/// Upgrade flags (`AddUpgrade` property names).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flag {
    FastFire,
    RapidFire,
    DoubleDamage,
    QuadDamage,
    FatalDamage,
    DoubleAmmo,
    QuadAmmo,
    InfinateAmmo,
    LongShot,
    InfinateRange,
    WideShot,
    WiderShot,
    BigBang,
    BiggerBang,
    ClusterExplode,
}

/// Upgrade receivers (`_CLASSID_` keys of the CUpgrades object).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum UpClass {
    Weapon(WeaponKind),
    Barrel,
    Mine,
    ChargePack,
    Zombie,
    Devil,
    Player,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Effect {
    Flag(Flag),
    NewWeapon(WeaponKind),
}

/// One row of the multiplier unlock table.
#[derive(Clone, Copy, Debug)]
pub struct Unlock {
    pub mult: u32,
    pub class: UpClass,
    pub effect: Effect,
    pub name: &'static str,
}

const fn w(k: WeaponKind) -> UpClass {
    UpClass::Weapon(k)
}
const fn f(m: u32, class: UpClass, flag: Flag, name: &'static str) -> Unlock {
    Unlock { mult: m, class, effect: Effect::Flag(flag), name }
}
const fn nw(m: u32, k: WeaponKind, name: &'static str) -> Unlock {
    Unlock { mult: m, class: UpClass::Player, effect: Effect::NewWeapon(k), name }
}

use Flag::*;
use WeaponKind as K;

/// `CUpgrades.InitLists` multiplier table, verbatim.
pub const UNLOCKS: &[Unlock] = &[
    f(3, w(K::Pistol), FastFire, "Pistol+: Fast Fire"),
    nw(5, K::Uzi, "New Weapon: UZI (Key 2)"),
    f(8, w(K::Pistol), DoubleDamage, "Pistol+: Double Damage"),
    nw(10, K::Shotgun, "New Weapon: Shotgun (Key 3)"),
    f(13, w(K::Uzi), RapidFire, "UZI+: Rapid Fire"),
    nw(15, K::Barrel, "New Weapon: Barrel (Key 4)"),
    f(17, w(K::Uzi), DoubleAmmo, "UZI+: Double Ammo"),
    f(18, w(K::Shotgun), FastFire, "Shotgun+: Fast Fire"),
    nw(20, K::Grenade, "New Weapon: Grenade (Key 5)"),
    f(21, w(K::Shotgun), DoubleAmmo, "Shotgun+: Double Ammo"),
    f(23, w(K::Uzi), LongShot, "UZI+: Long Shot"),
    f(26, w(K::Barrel), DoubleAmmo, "Barrel+: Double Ammo"),
    nw(30, K::FakeWall, "New Weapon: Fake walls (Key 6)"),
    f(31, w(K::Shotgun), WideShot, "Shotgun+: Wide Shot"),
    f(32, UpClass::Barrel, BigBang, "Barrel+: Big Bang"),
    f(33, w(K::Grenade), ClusterExplode, "Grenade+: Cluster Explode"),
    f(35, w(K::Shotgun), LongShot, "Shotgun+: Long Shot"),
    f(36, w(K::Barrel), QuadAmmo, "Barrel+: Quad Ammo"),
    f(37, w(K::FakeWall), DoubleAmmo, "Fake Wall+: Double Ammo"),
    f(39, w(K::Uzi), QuadAmmo, "UZI+: Quad Ammo"),
    nw(40, K::Mine, "New Weapon: Claymore (Key 7)"),
    f(41, w(K::Shotgun), QuadAmmo, "Shotgun+: Quad Ammo"),
    f(42, w(K::Grenade), DoubleAmmo, "Grenade+: Double Ammo"),
    f(43, w(K::Shotgun), RapidFire, "Shotgun+: Rapid Fire"),
    f(44, UpClass::Barrel, BiggerBang, "Barrel+: Bigger Bang"),
    f(45, w(K::Grenade), BigBang, "Grenade+: Big Bang"),
    f(47, UpClass::Mine, ClusterExplode, "Claymore+: Cluster Explode"),
    f(48, w(K::Uzi), DoubleDamage, "UZI+: Double Damage"),
    nw(50, K::Rocket, "New Weapon: Rocket (Key 8)"),
    f(51, w(K::Shotgun), WiderShot, "Shotgun+: Wider Shot"),
    f(52, w(K::Grenade), QuadAmmo, "Grenade+: Quad Ammo"),
    f(53, w(K::FakeWall), QuadAmmo, "Fake Wall+: Quad Ammo"),
    f(54, w(K::Mine), DoubleAmmo, "Claymore+: Double Ammo"),
    nw(55, K::ChargePack, "New Weapon: Chargepack (Key 9)"),
    f(56, w(K::Shotgun), DoubleDamage, "Shotgun+: Double Damage"),
    f(57, w(K::Grenade), BiggerBang, "Grenade+: Bigger Bang"),
    f(58, UpClass::Mine, BigBang, "Claymore+: Big Bang"),
    f(59, w(K::Rocket), FastFire, "Rocket+: Fast Fire"),
    f(61, w(K::Uzi), InfinateRange, "UZI+: Infinate Range"),
    f(62, UpClass::Mine, BiggerBang, "Claymore+: Bigger Bang"),
    f(63, UpClass::ChargePack, ClusterExplode, "Charge Pack+: Cluster Explode"),
    f(64, w(K::Mine), QuadAmmo, "Claymore+: Quad Ammo"),
    f(66, w(K::Rocket), DoubleAmmo, "Rocket+: Double Ammo"),
    f(68, w(K::ChargePack), DoubleAmmo, "Charge Pack+: Double Ammo"),
    nw(70, K::Railgun, "New Weapon: Railgun (Key 0)"),
    f(72, w(K::Rocket), BigBang, "Rocket+: Big Bang"),
    f(74, UpClass::ChargePack, BigBang, "Charge Pack+: Big Bang"),
    f(76, w(K::ChargePack), QuadAmmo, "Charge Pack+: Quad Ammo"),
    f(78, w(K::Railgun), FastFire, "Railgun+: Fast Fire"),
    f(80, w(K::Railgun), DoubleAmmo, "Railgun+: Double Ammo"),
    f(85, w(K::Rocket), QuadAmmo, "Rocket+: Quad Ammo"),
    f(90, w(K::Uzi), QuadDamage, "UZI+: Quad Damage"),
    f(95, UpClass::ChargePack, BiggerBang, "Charge Pack+: Bigger Bang"),
    f(100, w(K::Railgun), RapidFire, "Railgun+: Rapid Fire"),
    f(105, w(K::Rocket), BiggerBang, "Rocket+: Bigger Bang"),
    f(110, w(K::Railgun), QuadAmmo, "Railgun+: Quad Ammo"),
    f(120, w(K::Rocket), RapidFire, "Rocket+: Rapid Fire"),
    f(125, w(K::Railgun), LongShot, "Railgun+: Long Shot"),
];

/// Upgrade state of one receiver class.
#[derive(Clone, Debug, Default)]
pub struct ClassState {
    flags: u32,
    /// `SpeedUp` for creature classes.
    pub speed_up: Option<f64>,
    /// `IDCount`: id of the most recent upgrade (None until the first one).
    pub id_count: Option<u32>,
}

impl ClassState {
    pub fn has(&self, f: Flag) -> bool {
        self.flags & (1 << f as u32) != 0
    }

    pub fn set(&mut self, f: Flag) {
        self.flags |= 1 << f as u32;
    }

    /// `ApplyUpgrade_Object`: (bigger_bang level, cluster).
    pub fn object_bang(&self) -> (u8, bool) {
        let bang = if self.has(BiggerBang) {
            2
        } else if self.has(BigBang) {
            1
        } else {
            0
        };
        (bang, self.has(ClusterExplode))
    }
}

/// One level's parameters (`AddToLevel` rows).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LevelRow {
    pub zombie_spawn_rate: i32,
    pub zombie_count: i32,
    pub zombie_total: i32,
    pub zombie_speed_up: f64,
    pub devil: Option<DevilRow>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DevilRow {
    pub spawn_rate: i32,
    pub count: i32,
    pub total: i32,
    pub speed_up: f64,
}

/// `InitLists` level loop (built while `CMain.mFPS == 25`). The devil counts
/// are accumulated in f64 and floored exactly like the original.
pub fn level_table(devils: bool) -> Vec<LevelRow> {
    let fps = 25.0f64;
    let mut spawn = 1.0 * fps;
    let mut count = 10.0f64;
    let mut total = 10.0f64;
    let mut d_spawn = 10.0 * fps;
    let mut d_count = 0.0f64;
    let mut d_total = 0.0f64;
    let mut rows = Vec::with_capacity(100);
    for l in 1..=100 {
        let lf = l as f64;
        let speed = (1.0 + lf / 100.0 * 10.0).min(5.0);
        let devil = devils.then(|| DevilRow {
            spawn_rate: d_spawn.floor() as i32,
            count: d_count.floor() as i32,
            total: d_total.floor() as i32,
            speed_up: speed,
        });
        rows.push(LevelRow {
            zombie_spawn_rate: spawn.floor() as i32,
            zombie_count: count.floor() as i32,
            zombie_total: total.floor() as i32,
            zombie_speed_up: speed,
            devil,
        });
        spawn = (spawn - 1.0).max(1.0);
        count = (count + 5.0).min(60.0);
        total += 5.0;
        if devils {
            d_count = (if l != 1 { d_count + 0.3 } else { 1.0 }).min(5.0);
            d_total = if l != 1 { d_total + 0.25 } else { 1.0 };
            d_spawn = (d_spawn - 1.0).max(fps);
        }
    }
    rows
}

/// `CUpgrades.GetTicks`: combo timer length for multiplier/streak index `i`.
pub fn get_ticks(i: u32, fps: f64) -> f64 {
    let i = 100.0 - (i.min(100) as f64 - 1.0);
    i.powf(2.5) / 100_000.000_000_000_03 * (fps * 3.0 - 3.0) + 3.0
}

/// Side effects the world must carry out after an upgrade call.
#[derive(Clone, Debug, PartialEq)]
pub enum UpgradeEvent {
    NewWeapon(WeaponKind),
    Message(String),
    LevelMessage(String),
}

/// The mutable "Level" object.
#[derive(Clone, Debug, Default)]
pub struct LevelState {
    pub zombie_spawn_rate: i32,
    pub zombie_count: i32,
    pub zombie_total: i32,
    pub devil_spawn_rate: i32,
    pub devil_count: i32,
    pub devil_total: i32,
    pub alive_zombies: i32,
    pub alive_devils: i32,
    pub spawn_count_zombie: i32,
    pub spawn_count_devil: i32,
    pub player_count: i32,
}

#[derive(Clone, Debug)]
pub struct Upgrades {
    pub classes: BTreeMap<UpClass, ClassState>,
    id_counter: u32,
    pub levels: Vec<LevelRow>,
    pub level_index: u32,
    pub level: LevelState,
    pub multiplier: u32,
    pub multiplier_tick: f64,
    pub multiplier_tick_total: f64,
    pub multi_kill: u32,
    pub multi_kill_tick: f64,
    pub multi_kill_tick_total: f64,
    /// `mActive` of each `UNLOCKS` row.
    pub unlocked: Vec<bool>,
    pub total_player_count: u32,
    /// HUD messages are suppressed while replaying difficulty (`mSilentMessages`).
    pub silent: bool,
    pub tick: u64,
}

impl Upgrades {
    /// `new CUpgrades` + `InitLists`: sets level 1, multiplier 1, streak 0.
    pub fn new(devils: bool, fps: f64) -> (Upgrades, Vec<UpgradeEvent>) {
        let mut u = Upgrades {
            classes: BTreeMap::new(),
            id_counter: 0,
            levels: level_table(devils),
            level_index: 0,
            level: LevelState::default(),
            multiplier: 1,
            multiplier_tick: 0.0,
            multiplier_tick_total: 0.0,
            multi_kill: 0,
            multi_kill_tick: 0.0,
            multi_kill_tick_total: 0.0,
            unlocked: vec![false; UNLOCKS.len()],
            total_player_count: 0,
            silent: false,
            tick: 0,
        };
        let mut ev = u.set_level(1);
        ev.extend(u.set_multiplier(0, fps));
        u.set_multi_kill(0, fps);
        (u, ev)
    }

    pub fn class(&self, c: UpClass) -> Option<&ClassState> {
        self.classes.get(&c)
    }

    /// `AddUpgrade` for class effects.
    fn add_upgrade(&mut self, name: Option<&str>, class: UpClass, effect: Effect, ev: &mut Vec<UpgradeEvent>) {
        let id = self.id_counter;
        self.id_counter += 1;
        let c = self.classes.entry(class).or_default();
        c.id_count = Some(id);
        match effect {
            Effect::Flag(fl) => c.set(fl),
            Effect::NewWeapon(k) => ev.push(UpgradeEvent::NewWeapon(k)),
        }
        if let Some(n) = name
            && !self.silent {
                ev.push(UpgradeEvent::Message(n.to_string()));
            }
    }

    fn add_speed_up(&mut self, class: UpClass, v: f64) {
        let id = self.id_counter;
        self.id_counter += 1;
        let c = self.classes.entry(class).or_default();
        c.id_count = Some(id);
        c.speed_up = Some(v);
    }

    /// `set mLevel`.
    pub fn set_level(&mut self, a: u32) -> Vec<UpgradeEvent> {
        self.level_index = a;
        let row = self.levels[(a.min(100) - 1) as usize];
        self.level.zombie_spawn_rate = row.zombie_spawn_rate;
        self.level.zombie_count = row.zombie_count;
        self.level.zombie_total = row.zombie_total;
        self.add_speed_up(UpClass::Zombie, row.zombie_speed_up);
        if let Some(d) = row.devil {
            self.level.devil_spawn_rate = d.spawn_rate;
            self.level.devil_count = d.count;
            self.level.devil_total = d.total;
            self.add_speed_up(UpClass::Devil, d.speed_up);
        }
        self.level.alive_zombies = 0;
        self.level.alive_devils = 0;
        self.level.spawn_count_zombie = self.level.zombie_spawn_rate;
        self.level.spawn_count_devil = self.level.devil_spawn_rate;
        let label = if a <= 100 { a.to_string() } else { format!("{a} (FOREVER)") };
        if self.silent {
            Vec::new()
        } else {
            vec![UpgradeEvent::LevelMessage(format!("-+-+-+- LEVEL {label} -+-+-+-"))]
        }
    }

    /// `set mMultiplier`.
    pub fn set_multiplier(&mut self, a: i64, fps: f64) -> Vec<UpgradeEvent> {
        self.multiplier = a.clamp(1, 999) as u32;
        self.multiplier_tick = get_ticks(self.multiplier, fps);
        self.multiplier_tick_total = self.multiplier_tick;
        let mut ev = Vec::new();
        if a > 1 {
            for (i, u) in UNLOCKS.iter().enumerate() {
                if u.mult == self.multiplier && !self.unlocked[i] {
                    self.unlocked[i] = true;
                    self.add_upgrade(Some(u.name), u.class, u.effect, &mut ev);
                }
            }
        }
        ev
    }

    /// `set mMultipleKill`.
    pub fn set_multi_kill(&mut self, a: i64, fps: f64) {
        self.multi_kill = a.max(0) as u32;
        if self.multi_kill > 0 {
            self.multi_kill_tick = get_ticks(self.multi_kill, fps) / 6.0;
        } else {
            self.multi_kill_tick = 100_000.0;
        }
        self.multi_kill_tick_total = self.multi_kill_tick;
    }

    /// `LogKills(1)`: one more kill in the streak and on the multiplier.
    pub fn log_kill(&mut self, fps: f64) -> Vec<UpgradeEvent> {
        self.set_multi_kill(self.multi_kill as i64 + 1, fps);
        self.set_multiplier(self.multiplier as i64 + 1, fps)
    }

    /// `set mZombieCount` when a zombie dies.
    pub fn zombie_died(&mut self, fps: f64) -> Vec<UpgradeEvent> {
        self.level.zombie_total -= 1;
        if self.level.zombie_total < self.level.zombie_count {
            self.level.zombie_count = self.level.zombie_total;
        }
        self.level.alive_zombies -= 1;
        self.log_kill(fps)
    }

    /// `set mDevilCount` when a devil dies.
    pub fn devil_died(&mut self, fps: f64) -> Vec<UpgradeEvent> {
        self.level.devil_total -= 1;
        if self.level.devil_total < self.level.devil_count {
            self.level.devil_count = self.level.devil_total;
        }
        self.level.alive_devils -= 1;
        self.log_kill(fps)
    }

    /// Combo timers (tail of `CUpgrades.Process`).
    pub fn tick_combo(&mut self, fps: f64) -> Vec<UpgradeEvent> {
        let t = self.multi_kill_tick;
        self.multi_kill_tick -= 1.0;
        if t < 0.0 {
            self.set_multi_kill(0, fps);
        }
        let t = self.multiplier_tick;
        self.multiplier_tick -= 1.0;
        if t < 0.0 {
            return self.set_multiplier(self.multiplier as i64 - 1, fps);
        }
        Vec::new()
    }

    /// `SetDifficulty`: replays level-ups and multiplier increments silently.
    pub fn set_difficulty(&mut self, difficulty: u32, deathmatch: bool, fps: f64) -> Vec<UpgradeEvent> {
        let (levels, mults) = if deathmatch {
            (1, 200)
        } else {
            match difficulty {
                1 => (10, 10),
                2 => (20, 30),
                3 => (35, 50),
                _ => (1, 1),
            }
        };
        self.silent = true;
        let mut ev = Vec::new();
        for _ in 1..levels {
            ev.extend(self.set_level(self.level_index + 1));
        }
        for _ in 1..mults {
            ev.extend(self.set_multiplier(self.multiplier as i64 + 1, fps));
        }
        self.silent = false;
        ev
    }

    /// Multiplier timer as a 0..1 fraction (`mMultiplierTickRatio`).
    pub fn multiplier_ratio(&self) -> f64 {
        if self.multiplier != 1 && self.multiplier_tick_total > 0.0 {
            (self.multiplier_tick / self.multiplier_tick_total).max(0.0)
        } else {
            0.0
        }
    }

    /// Names of every unlocked upgrade, in table order (pause screen).
    pub fn unlocked_names(&self) -> Vec<&'static str> {
        UNLOCKS.iter().zip(&self.unlocked).filter(|(_, a)| **a).map(|(u, _)| u.name).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn get_ticks_curve() {
        assert!((get_ticks(1, 25.0) - 75.0).abs() < 1e-9);
        assert!((get_ticks(50, 25.0) - 16.374).abs() < 1e-2);
        assert!((get_ticks(100, 25.0) - 3.00072).abs() < 1e-4);
        assert_eq!(get_ticks(500, 25.0), get_ticks(100, 25.0));
    }

    #[test]
    fn level_table_zombies() {
        let t = level_table(true);
        assert_eq!(t.len(), 100);
        assert_eq!((t[0].zombie_spawn_rate, t[0].zombie_count, t[0].zombie_total), (25, 10, 10));
        assert_eq!((t[1].zombie_spawn_rate, t[1].zombie_count, t[1].zombie_total), (24, 15, 15));
        assert_eq!(t[24].zombie_spawn_rate, 1);
        assert_eq!(t[20].zombie_count, 60);
        assert_eq!(t[99].zombie_total, 505);
        assert!((t[0].zombie_speed_up - 1.1).abs() < 1e-12);
        assert_eq!(t[60].zombie_speed_up, 5.0);
    }

    #[test]
    fn level_table_devils_use_float_accumulation() {
        let t = level_table(true);
        let counts: Vec<i32> = t.iter().take(16).map(|r| r.devil.unwrap().count).collect();
        // 0, 1, 1.3, 1.6, 1.9, 2.2, 2.5, 2.8, 3.1, 3.4, 3.7, 3.9999999999999996 -> 3 (!), ...
        assert_eq!(&counts[..12], &[0, 1, 1, 1, 1, 2, 2, 2, 3, 3, 3, 3]);
        assert_eq!(t[20].devil.unwrap().count, 5);
        let totals: Vec<i32> = t.iter().take(7).map(|r| r.devil.unwrap().total).collect();
        assert_eq!(totals, vec![0, 1, 1, 1, 1, 2, 2]);
        assert_eq!(t[0].devil.unwrap().spawn_rate, 250);
        assert_eq!(t[99].devil.unwrap().spawn_rate, 151);
        assert!(level_table(false)[5].devil.is_none());
    }

    #[test]
    fn kills_raise_multiplier_and_unlock_weapons() {
        let (mut u, _) = Upgrades::new(true, 25.0);
        assert_eq!(u.multiplier, 1);
        let mut events = Vec::new();
        for _ in 0..4 {
            events.extend(u.log_kill(25.0));
        }
        assert_eq!(u.multiplier, 5);
        assert!(events.contains(&UpgradeEvent::NewWeapon(WeaponKind::Uzi)));
        assert!(u.class(UpClass::Weapon(WeaponKind::Pistol)).unwrap().has(Flag::FastFire));
        assert!(events.contains(&UpgradeEvent::Message("New Weapon: UZI (Key 2)".into())));
    }

    #[test]
    fn multiplier_decays_one_step_per_timer() {
        let (mut u, _) = Upgrades::new(true, 25.0);
        for _ in 0..9 {
            u.log_kill(25.0);
        }
        assert_eq!(u.multiplier, 10);
        let t10 = get_ticks(10, 25.0);
        // The decrement happens on the tick where the counter is already below 0.
        let mut ticks = 0;
        while u.multiplier == 10 {
            u.tick_combo(25.0);
            ticks += 1;
        }
        assert_eq!(ticks, t10.ceil() as i32 + 1);
        assert_eq!(u.multiplier, 9);
        // Unlocks are permanent: decaying past 5 keeps the UZI.
        for _ in 0..2000 {
            u.tick_combo(25.0);
        }
        assert_eq!(u.multiplier, 1);
        assert!(u.unlocked[1]);
    }

    #[test]
    fn zombie_deaths_shrink_level_quota() {
        let (mut u, _) = Upgrades::new(true, 25.0);
        u.level.alive_zombies = 3;
        u.zombie_died(25.0);
        assert_eq!((u.level.zombie_total, u.level.zombie_count, u.level.alive_zombies), (9, 9, 2));
    }

    #[test]
    fn difficulty_replays_levels_and_multiplier() {
        let (mut u, _) = Upgrades::new(true, 25.0);
        let ev = u.set_difficulty(2, false, 25.0);
        assert_eq!(u.level_index, 20);
        assert_eq!(u.multiplier, 30);
        assert!(ev.iter().all(|e| !matches!(e, UpgradeEvent::Message(_) | UpgradeEvent::LevelMessage(_))));
        assert!(ev.contains(&UpgradeEvent::NewWeapon(WeaponKind::FakeWall)));
        let (mut dm, _) = Upgrades::new(false, 25.0);
        dm.set_difficulty(0, true, 25.0);
        assert!(dm.unlocked.iter().all(|&a| a));
    }
}
