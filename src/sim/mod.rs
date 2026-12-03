//! Headless, deterministic Boxhead 2Play simulation.
//!
//! Nothing in this module depends on rendering, audio or windowing. The
//! front-end drives it with [`World::step`] once per fixed tick and reads the
//! public state plus the drained [`Event`] queue.

pub mod collide;
pub mod creature;
pub mod gun_offsets;
pub mod grid;
pub mod input;
pub mod math;
pub mod nav;
pub mod objects;
pub mod player;
pub mod rng;
pub mod shots;
pub mod thing;
pub mod upgrades;
pub mod weapon;

#[cfg(test)]
mod tests;

use std::collections::BTreeMap;

use crate::maps::MapData;
use grid::{CellId, Grid, cf};
use input::RawKeys;
use math::{V3, wrap_angle};
use rng::Rng;
use thing::{Affect, Barrel, Creature, CreatureKind, Kind, ObjState, Pickup, PickupState, Thing, Wall};
use upgrades::{UpgradeEvent, Upgrades};

/// Base simulation rate (`CMain.mFPS` at normal speed).
pub const BASE_TICK_RATE: f64 = 25.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Single,
    Coop,
    DeathMatch,
}

/// Game options (`CScreen_SelectWorld` / `CSaveData`).
#[derive(Clone, Debug)]
pub struct Config {
    pub mode: Mode,
    /// 0 Beginner, 1 Intermediate, 2 Expert, 3 Nightmare.
    pub difficulty: u32,
    /// 0.5, 1 or 2.
    pub game_speed: f64,
    pub devils: bool,
    pub collisions: bool,
    pub damage: bool,
    /// Deathmatch kill target index into `[5, 10, 20, 50]`.
    pub game_amount: usize,
    pub seed: u64,
}

impl Default for Config {
    fn default() -> Config {
        Config {
            mode: Mode::Single,
            difficulty: 0,
            game_speed: 1.0,
            devils: true,
            collisions: true,
            damage: true,
            game_amount: 1,
            seed: 0x0B0C_5EAD,
        }
    }
}

/// `CWorld.mNumberOfGameKills`.
pub const DEATHMATCH_KILLS: [u32; 4] = [5, 10, 20, 50];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    PlayerDead,
    PlayerWins(usize),
}

/// Sound effects (names follow the original sample linkage ids).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Sfx {
    PistolFire,
    UziFire,
    ShotgunFire,
    RocketFire,
    RailgunFire,
    GrenadeBounce,
    HitWall(u8),
    Explosion,
    BarrelPlace,
    MinePlace,
    MineDetonate,
    Pickup,
    /// `Creature_Zombie_Hit_N` (which plays the zombie ambience samples).
    ZombieHurt(u8),
    ZombieAmbience(u8),
    PlayerScream,
    HitFloor,
    LevelUp,
    Click,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MsgColor {
    Info,
    Upgrade,
    Critical,
}

/// Things the front-end should react to; drained every frame.
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    Sound(Sfx),
    /// Permanent floor decals (cell coordinates).
    Blood { x: f64, y: f64, variant: u8 },
    Scorch { x: f64, y: f64, variant: u8 },
    /// Screen shake `(0, 30)` px and a brightness flash.
    Explosion { x: f64, y: f64 },
    Message { text: String, color: MsgColor },
    /// Floating `+N` score at a world position.
    Score { x: f64, y: f64, amount: i64 },
}

#[derive(Clone, Copy, Debug)]
pub struct SpawnPoint {
    pub pos: V3,
    pub cell: CellId,
    /// First open orthogonal neighbour (`mNextCell`).
    pub next: CellId,
    pub angle: f64,
}

pub struct World {
    pub config: Config,
    pub map_name: String,
    pub grid: Grid,
    pub things: BTreeMap<u32, Thing>,
    next_uid: u32,
    pending_delete: Vec<u32>,
    /// `mPlayerThings`, indexed by player index.
    pub players: Vec<u32>,
    pub zombie_count: i32,
    pub devil_count: i32,
    pub rng: Rng,
    pub tick: u64,
    /// `CMain.mFPS` during play: `25 × game speed`.
    pub fps: f64,
    pub upgrades: Upgrades,
    pub score: i64,
    pub kills: u32,
    /// Deaths per player (`mPlayerN_Deaths`).
    pub deaths: [u32; 2],
    pub outcome: Option<Outcome>,
    pub events: Vec<Event>,
    pub spawn_zombie: Vec<SpawnPoint>,
    pub spawn_devil: Vec<SpawnPoint>,
    pub spawn_player: Vec<SpawnPoint>,
    pub spawn_player_start: Option<SpawnPoint>,
    pub(crate) full_scans: u32,
}

impl World {
    /// Build a world exactly like `CWorld.Init` → `InitThings` → `InitCleanUp`.
    pub fn new(config: Config, map: &MapData) -> World {
        let fps = BASE_TICK_RATE * config.game_speed;
        let (upgrades, _) = Upgrades::new(config.devils, BASE_TICK_RATE);
        let [w, h] = map.size_cells;
        let mut world = World {
            rng: Rng::new(config.seed),
            config,
            map_name: map.name.clone(),
            grid: Grid::new(w, h),
            things: BTreeMap::new(),
            next_uid: 0,
            pending_delete: Vec::new(),
            players: Vec::new(),
            zombie_count: 0,
            devil_count: 0,
            tick: 0,
            fps,
            upgrades,
            score: 0,
            kills: 0,
            deaths: [0; 2],
            outcome: None,
            events: Vec::new(),
            spawn_zombie: Vec::new(),
            spawn_devil: Vec::new(),
            spawn_player: Vec::new(),
            spawn_player_start: None,
            full_scans: 0,
        };
        for &[x0, y0, x1, y1] in &map.solids {
            world.grid.mark_area(x0, y0, x1, y1, cf::SOLID);
        }
        let v = |c: [f64; 2]| V3::new(c[0], c[1], 0.0);
        for &b in &map.barrels {
            world.add_barrel(v(b), None, 100.0);
        }
        for &wl in &map.walls {
            world.add_wall(v(wl), None);
        }
        for &p in &map.zombie_spawns {
            if let Some(s) = world.spawn_point(v(p), 0.0) {
                world.spawn_zombie.push(s);
            }
        }
        for &p in &map.devil_spawns {
            if let Some(s) = world.spawn_point(v(p), 0.0) {
                world.spawn_devil.push(s);
            }
        }
        for (i, s) in map.player1_spawns.iter().chain(&map.player2_spawns).enumerate() {
            if let Some(sp) = world.spawn_point(v(s.cell), wrap_angle(s.angle)) {
                if i == 0 {
                    world.spawn_player_start = Some(sp);
                }
                world.spawn_player.push(sp);
            }
        }
        for &p in &map.pickups {
            world.add_pickup(v(p), false);
        }
        // Spawn_ValidateAll: drop enemy spawns without an orthogonal exit.
        world.spawn_zombie.retain(|s| s.next != usize::MAX);
        world.spawn_devil.retain(|s| s.next != usize::MAX);

        // Spawn_Player_0 / Spawn_Player_Other(1).
        let start = world.spawn_player_start.or_else(|| world.spawn_valid(&world.spawn_player.clone(), cf::NO_SPAWN));
        world.spawn_player_thing(0, start);
        if world.config.mode != Mode::Single {
            let other = world.spawn_player_position(world.players.first().copied());
            world.spawn_player_thing(1, other);
        }
        // InitCleanUp: one Process, then difficulty, then the DM weapon reset.
        world.step(&[RawKeys::default(); 2]);
        let dm = world.config.mode == Mode::DeathMatch;
        let ev = world.upgrades.set_difficulty(world.config.difficulty, dm, world.fps);
        world.handle_upgrade_events(ev);
        if dm {
            for uid in world.players.clone() {
                world.reset_player_weapons(uid);
            }
        }
        world.events.clear();
        world
    }

    fn spawn_point(&self, p: V3, angle: f64) -> Option<SpawnPoint> {
        let cell = self.grid.cell_at(p)?;
        let (x, y) = self.grid.xy(cell);
        // ValidMoveDirection: first orthogonal neighbour that is not static.
        let next = [0, 2, 4, 6]
            .iter()
            .map(|&d| self.grid.adj(x, y, d))
            .find(|&(ax, ay)| self.grid.flags(ax, ay) & cf::STATIC_IMPASSABLE == 0)
            .and_then(|(ax, ay)| self.grid.idx(ax, ay))
            .unwrap_or(usize::MAX);
        Some(SpawnPoint { pos: p.cell_centre(), cell, next, angle })
    }

    /// Advance the simulation by one tick (`CWorld.Process`).
    pub fn step(&mut self, input: &[RawKeys; 2]) {
        if self.outcome.is_some() {
            return;
        }
        self.tick += 1;
        for uid in self.players.clone() {
            if let Some(p) = self.things.get_mut(&uid).and_then(|t| t.creature_mut()).and_then(|c| c.player.as_deref_mut()) {
                let i = p.index.min(1);
                p.controls.feed(&input[i], self.tick);
            }
        }
        self.process_things();
        self.process_upgrades();
    }

    /// `CThing_Collection.Process`.
    fn process_things(&mut self) {
        for uid in std::mem::take(&mut self.pending_delete) {
            if let Some(t) = self.things.remove(&uid) {
                self.dispose(&t);
            }
        }
        let ids: Vec<u32> = self.things.keys().copied().collect();
        for uid in ids {
            let Some(mut t) = self.things.remove(&uid) else { continue };
            if !t.deleted {
                let mut kind = std::mem::replace(&mut t.kind, Kind::None);
                self.process_kind(&mut t, &mut kind);
                t.kind = kind;
            }
            self.things.insert(uid, t);
        }
        // Flow field seeded from every player's cell.
        let seeds: Vec<CellId> = self.players.iter().filter_map(|u| self.things.get(u)).filter_map(|t| t.cell).collect();
        self.grid.nav_update(&seeds);
        self.full_scans = 0;
    }

    fn process_kind(&mut self, t: &mut Thing, kind: &mut Kind) {
        match kind {
            Kind::None => {}
            Kind::Creature(c) => self.process_creature(t, c),
            Kind::Barrel(b) => self.process_barrel(t, b),
            Kind::Wall(w) => self.process_wall(t, w),
            Kind::Trap(m) => self.process_trap(t, m),
            Kind::Pickup(p) => self.process_pickup(t, p),
            Kind::Bullet(b) => self.process_bullet(t, b),
            Kind::Rocket(r) => self.process_rocket(t, r),
            Kind::Grenade(g) => self.process_grenade(t, g),
            Kind::FireBall(f) => self.process_fireball(t, f),
            Kind::Explosion(e) => self.process_explosion(t, e),
            Kind::Fx(f) => self.process_fx(t, f),
        }
    }

    /// `CThing.Dispose` and subclass clean-up, run when a deleted thing is removed.
    fn dispose(&mut self, t: &Thing) {
        if let Some(c) = t.cell {
            self.grid.mapwho_remove(c, t.uid);
        }
        if let Some(c) = t.object_cell {
            self.grid.clear_flags(c, cf::OBJECT);
        }
        if let Some(c) = t.creature().and_then(|c| c.reserved) {
            self.grid.clear_flags(c, t.creature().map_or(0, |c| c.reserved_flags));
        }
        self.players.retain(|&p| p != t.uid);
    }

    // ----- thing management ---------------------------------------------

    pub(crate) fn alloc_uid(&mut self) -> u32 {
        self.next_uid += 1;
        self.next_uid
    }

    /// `CThing_Collection.AddThing`.
    pub(crate) fn add_thing(&mut self, mut t: Thing) -> u32 {
        if t.uid == 0 {
            t.uid = self.alloc_uid();
        }
        if t.id == 0 {
            t.id = t.uid;
        }
        if let Some(c) = t.creature() {
            match c.kind {
                CreatureKind::Zombie => self.zombie_count += 1,
                CreatureKind::Devil => self.devil_count += 1,
                CreatureKind::Player => {}
            }
        }
        let uid = t.uid;
        self.things.insert(uid, t);
        uid
    }

    /// A fresh thing with `mID` inherited from `parent` (or unique).
    pub(crate) fn new_thing(&mut self, pos: V3, angle: f64, parent: Option<u32>, kind: Kind) -> Thing {
        let uid = self.alloc_uid();
        let id = parent.and_then(|p| self.thing_id(p)).unwrap_or(uid);
        Thing {
            uid,
            id,
            parent,
            pos,
            angle: wrap_angle(angle),
            radius: 0.0,
            height: 0.0,
            flags: 0,
            affect_flags: 0,
            affectors: Vec::new(),
            cell: None,
            object_cell: None,
            deleted: false,
            alpha: 100.0,
            kind,
        }
    }

    /// `mID` of a thing that may currently be checked out for processing.
    fn thing_id(&self, uid: u32) -> Option<u32> {
        // Players and devils keep id == uid, so the uid is a safe fallback.
        Some(self.things.get(&uid).map_or(uid, |t| t.id))
    }

    /// `CThing.Delete`: removal is deferred to the start of the next tick.
    pub(crate) fn delete(&mut self, t: &mut Thing) {
        if t.deleted {
            return;
        }
        t.deleted = true;
        if let Some(c) = t.creature() {
            match c.kind {
                CreatureKind::Zombie => self.zombie_count -= 1,
                CreatureKind::Devil => self.devil_count -= 1,
                CreatureKind::Player => {}
            }
        }
        self.pending_delete.push(t.uid);
    }

    pub(crate) fn mapwho_move(&mut self, t: &mut Thing) -> bool {
        self.grid.mapwho_move(&mut t.cell, t.pos, t.uid)
    }

    /// Queue an affect on a thing (`CThing.Affect`). Walls wake up when hit.
    pub(crate) fn affect(&mut self, uid: u32, a: &Affect) {
        if let Some(o) = self.things.get_mut(&uid) {
            o.affectors.push(a.clone());
            // `CThing_Object_Wall.Affect` switches straight to `Process_Normal`,
            // even while the wall is still waiting for the player to step off.
            if let Kind::Wall(w) = &mut o.kind
                && matches!(w.state, ObjState::Sleep | ObjState::PlayerOnCell | ObjState::GrowRadius) {
                    w.state = ObjState::Normal;
                }
        }
    }

    /// `CMap_Cell.Affect`: everything in a cell that reacts to the affect.
    pub(crate) fn affect_cell(&mut self, c: CellId, a: &Affect) {
        for uid in self.grid.objects[c].clone() {
            let ok = self.things.get(&uid).is_some_and(|o| o.affect_flags & a.kind != 0 && o.id != a.affector_id);
            if ok {
                self.affect(uid, a);
            }
        }
    }

    pub(crate) fn emit(&mut self, e: Event) {
        self.events.push(e);
    }

    pub(crate) fn sound(&mut self, s: Sfx) {
        self.events.push(Event::Sound(s));
    }

    pub(crate) fn message(&mut self, text: impl Into<String>, color: MsgColor) {
        self.events.push(Event::Message { text: text.into(), color });
    }

    /// `CMap_Decal.Draw_BloodSplat`.
    pub(crate) fn blood(&mut self, p: V3) {
        let x = p.x + (self.rng.f64() * 0.5 - 0.25);
        let y = p.y + (self.rng.f64() * 0.5 - 0.25);
        let variant = self.rng.below(3) as u8;
        self.emit(Event::Blood { x, y, variant });
    }

    /// `CMap_Decal.Draw_ScorchMark`.
    pub(crate) fn scorch(&mut self, p: V3) {
        let variant = self.rng.below(3) as u8;
        self.emit(Event::Scorch { x: p.x, y: p.y, variant });
    }

    // ----- players --------------------------------------------------------

    pub fn player(&self, index: usize) -> Option<&Thing> {
        self.players.iter().filter_map(|u| self.things.get(u)).find(|t| t.player().is_some_and(|p| p.index == index))
    }

    /// `GetClosestPlayer`.
    pub(crate) fn closest_player(&self, p: V3) -> Option<u32> {
        if self.players.len() == 1 {
            return self.players.first().copied();
        }
        let mut best: Option<(f64, u32)> = None;
        for &uid in &self.players {
            if let Some(t) = self.things.get(&uid)
                && !t.is_dead() {
                    let d = p.dist2d_sqr(t.pos);
                    if best.is_none_or(|(bd, _)| d < bd) {
                        best = Some((d, uid));
                    }
                }
        }
        best.map(|b| b.1).or_else(|| self.players.first().copied())
    }

    /// `GetOtherPlayer`.
    pub(crate) fn other_player(&self, uid: u32) -> Option<u32> {
        self.players.iter().copied().find(|&p| p != uid)
    }

    fn spawn_player_thing(&mut self, index: usize, sp: Option<SpawnPoint>) {
        let Some(sp) = sp else { return };
        self.upgrades.total_player_count += 1;
        self.upgrades.level.player_count += 1;
        let mut c = Creature::new(CreatureKind::Player);
        c.player = Some(Box::new(player::new_player_data(index)));
        let t = self.new_thing(sp.pos, sp.angle, None, Kind::Creature(Box::new(c)));
        let uid = self.add_thing(t);
        self.players.push(uid);
    }

    /// `Spawn_Player_PositionObject`: Co-op spawns close to, DM far from `other`.
    pub(crate) fn spawn_player_position(&mut self, other: Option<u32>) -> Option<SpawnPoint> {
        let p = other.and_then(|u| self.things.get(&u)).map(|t| t.pos)?;
        let list = self.spawn_player.clone();
        let n = list.len() as i32;
        let mut i = self.rng.below(n);
        let close = self.config.mode == Mode::Coop;
        let mut best: Option<(f64, SpawnPoint)> = None;
        for _ in 0..n {
            let s = list[i as usize];
            if self.grid.collide[s.cell] & (cf::NO_SPAWN | cf::PLAYER) == 0 {
                let d = s.pos.dist_sqr(p);
                let in_scope = (p.x - s.pos.x).abs() <= 19.0 && (p.y - s.pos.y).abs() <= 13.0;
                let better = match best {
                    None => if close { d >= 4.0 } else { d >= 0.0 },
                    Some((bd, _)) => if close { d < bd && d >= 4.0 } else { d >= bd },
                };
                if better && in_scope {
                    best = Some((d, s));
                }
            }
            i = (i + 1) % n;
        }
        best.map(|b| b.1)
    }

    /// `Spawn_ValidPosition` / `_NonStrict`.
    fn spawn_valid(&mut self, list: &[SpawnPoint], mask: u32) -> Option<SpawnPoint> {
        let n = list.len() as i32;
        let mut i = self.rng.below(n);
        for _ in 0..n {
            let s = list[i as usize];
            let next = if s.next == usize::MAX { 0 } else { self.grid.collide[s.next] };
            if (self.grid.collide[s.cell] | next) & mask == 0 {
                return Some(s);
            }
            i = (i + 1) % n;
        }
        None
    }

    // ----- waves (CUpgrades.Process) --------------------------------------

    fn process_upgrades(&mut self) {
        if self.config.mode == Mode::DeathMatch {
            return;
        }
        self.upgrades.tick += 1;
        let none_alive = self.zombie_count == 0 && self.devil_count == 0;
        let lv = &self.upgrades.level;
        let devil_quota = if self.config.devils { lv.devil_count } else { 0 };
        if lv.zombie_count <= 0 && devil_quota <= 0 && none_alive {
            let ev = self.upgrades.set_level(self.upgrades.level_index + 1);
            self.handle_upgrade_events(ev);
            self.sound(Sfx::LevelUp);
        } else {
            let lv = &self.upgrades.level;
            if lv.alive_zombies < lv.zombie_count.min(60) {
                let c = self.upgrades.level.spawn_count_zombie;
                self.upgrades.level.spawn_count_zombie -= 1;
                if c <= 0 && self.spawn_enemy(CreatureKind::Zombie) {
                    self.upgrades.level.spawn_count_zombie = self.upgrades.level.zombie_spawn_rate;
                }
            }
            let lv = &self.upgrades.level;
            if self.config.devils && lv.alive_devils < lv.devil_count {
                let step = if lv.zombie_count != 0 { 1 } else { 10 };
                self.upgrades.level.spawn_count_devil -= step;
                if self.upgrades.level.spawn_count_devil <= 0 && self.spawn_enemy(CreatureKind::Devil) {
                    self.upgrades.level.spawn_count_devil = self.upgrades.level.devil_spawn_rate;
                }
            }
        }
        let ev = self.upgrades.tick_combo(self.fps);
        self.handle_upgrade_events(ev);
    }

    /// `Spawn_Zombie` / `Spawn_Devil`.
    fn spawn_enemy(&mut self, kind: CreatureKind) -> bool {
        let (list, mask) = match kind {
            CreatureKind::Zombie => (self.spawn_zombie.clone(), cf::NO_SPAWN),
            _ => (self.spawn_devil.clone(), cf::CREATURE),
        };
        let Some(s) = self.spawn_valid(&list, mask) else { return false };
        match kind {
            CreatureKind::Zombie => self.upgrades.level.alive_zombies += 1,
            _ => self.upgrades.level.alive_devils += 1,
        }
        let t = self.new_thing(s.pos, 0.0, None, Kind::Creature(Box::new(Creature::new(kind))));
        self.add_thing(t);
        true
    }

    pub(crate) fn handle_upgrade_events(&mut self, ev: Vec<UpgradeEvent>) {
        for e in ev {
            match e {
                UpgradeEvent::NewWeapon(k) => {
                    for uid in self.players.clone() {
                        self.new_weapon(uid, k);
                    }
                }
                UpgradeEvent::Message(s) => self.message(s, MsgColor::Upgrade),
                UpgradeEvent::LevelMessage(s) => self.message(s, MsgColor::Info),
            }
        }
    }

    // ----- deaths ----------------------------------------------------------

    /// `CWorld.LogKill`.
    pub(crate) fn log_kill(&mut self, t: &Thing, c: &Creature) {
        let ev = match c.kind {
            CreatureKind::Zombie => {
                let ev = self.upgrades.zombie_died(self.fps);
                if self.upgrades.multi_kill.is_multiple_of(5) {
                    self.create_pickup(t.pos);
                }
                ev
            }
            CreatureKind::Devil => {
                let ev = self.upgrades.devil_died(self.fps);
                self.create_pickup(t.pos);
                ev
            }
            CreatureKind::Player => {
                self.upgrades.level.player_count -= 1;
                let i = c.player.as_ref().map_or(0, |p| p.index.min(1));
                self.deaths[i] += 1;
                if self.config.mode == Mode::DeathMatch {
                    self.create_pickup(t.pos);
                }
                return;
            }
        };
        self.handle_upgrade_events(ev);
        self.kills += 1;
        let amount = c.score * self.upgrades.multiplier as i64;
        self.score += amount;
        self.emit(Event::Score { x: t.pos.x, y: t.pos.y, amount });
    }

    /// `CWorld._CreatePickup`: a crate that vanishes after 10 s.
    fn create_pickup(&mut self, p: V3) {
        if self.grid.flags_at(p) & cf::STATIC_IMPASSABLE == 0 {
            let delete_counter = self.fps * 10.0;
            let uid = self.add_pickup(p, true);
            if let Some(Kind::Pickup(pk)) = self.things.get_mut(&uid).map(|t| &mut t.kind) {
                pk.delete_counter = delete_counter;
                pk.state = PickupState::TimedInit;
            }
        }
    }

    /// `CWorld.PlayerDead`.
    pub(crate) fn player_dead(&mut self) {
        if self.config.mode == Mode::DeathMatch {
            let target = DEATHMATCH_KILLS[self.config.game_amount.min(3)];
            if self.deaths[0] == target {
                self.outcome = Some(Outcome::PlayerWins(1));
            }
            if self.deaths[1] == target {
                self.outcome = Some(Outcome::PlayerWins(0));
            }
        } else if self.upgrades.level.player_count <= 0 {
            self.outcome = Some(Outcome::PlayerDead);
        }
    }

    // ----- object constructors -------------------------------------------

    pub(crate) fn add_barrel(&mut self, p: V3, parent: Option<u32>, damage: f64) -> u32 {
        let kind = Kind::Barrel(Barrel { damage, bang: 0, cluster: false, state: ObjState::Init });
        let mut t = self.new_thing(p.cell_centre(), 0.0, parent, kind);
        t.id = t.uid; // MakeIDUnique
        self.add_thing(t)
    }

    pub(crate) fn add_wall(&mut self, p: V3, parent: Option<u32>) -> u32 {
        let kind = Kind::Wall(Wall { life: 1000.0, max_life: 1000.0, state: ObjState::Init });
        let mut t = self.new_thing(p.cell_centre(), 0.0, parent, kind);
        t.id = t.uid;
        t.affect_flags = thing::af::BULLET | thing::af::EXPLOSION | thing::af::ZOMBIE_ATTACK | thing::af::DEVIL_ATTACK | thing::af::FIREBALL;
        self.add_thing(t)
    }

    pub(crate) fn add_pickup(&mut self, p: V3, delete_on_pickup: bool) -> u32 {
        let kind = Kind::Pickup(Pickup { state: PickupState::Init, reappear: 0.0, delete_counter: 0.0, delete_on_pickup });
        let t = self.new_thing(p.cell_centre(), 0.0, None, kind);
        self.add_thing(t)
    }

    /// Number of alive (not dying) zombies and devils, for HUD/tests.
    pub fn enemies_alive(&self) -> usize {
        self.things
            .values()
            .filter(|t| t.creature().is_some_and(|c| c.kind != CreatureKind::Player && !c.is_dying()))
            .count()
    }
}
