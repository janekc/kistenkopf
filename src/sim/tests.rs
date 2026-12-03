//! Behavioural tests of the simulation against the reverse-engineered spec.

use super::input::{RawKey, RawKeys};
use super::math::V3;
use super::thing::{Affect, Creature, CreatureKind, Kind, St, af, tf};
use super::weapon::WeaponKind;
use super::*;
use crate::maps::{self, MapData, PlayerSpawn};

/// Open walled arena with the player 1 start at `p1` (cell indices).
fn arena(w: i32, h: i32, p1: (i32, i32)) -> MapData {
    MapData {
        name: "TEST".into(),
        size_px: [w as f64 * 32.0, h as f64 * 32.0],
        size_cells: [w, h],
        solids: Vec::new(),
        pieces: Vec::new(),
        player1_spawns: vec![PlayerSpawn { cell: [p1.0 as f64 + 0.5, p1.1 as f64 + 0.5], angle: 0.0 }],
        player2_spawns: Vec::new(),
        zombie_spawns: Vec::new(),
        devil_spawns: Vec::new(),
        barrels: Vec::new(),
        walls: Vec::new(),
        pickups: Vec::new(),
    }
}

fn config() -> Config {
    Config { devils: false, ..Config::default() }
}

fn idle() -> [RawKeys; 2] {
    [RawKeys::default(); 2]
}

fn run(w: &mut World, ticks: usize) {
    for _ in 0..ticks {
        w.step(&idle());
    }
}

fn fire_tap() -> [RawKeys; 2] {
    let mut k = RawKeys::default();
    k.fire = RawKey::tap();
    [k, RawKeys::default()]
}

fn player_uid(w: &World) -> u32 {
    w.players[0]
}

fn creature(w: &World, uid: u32) -> &Creature {
    w.things[&uid].creature().expect("creature")
}

fn player_mut(w: &mut World) -> &mut Creature {
    let uid = player_uid(w);
    w.things.get_mut(&uid).unwrap().creature_mut().unwrap()
}

/// Add a zombie at a cell, run its init, and pin it in place (sleeping)
/// with its affect flags enabled so it can be shot.
fn pinned_zombie(w: &mut World, x: i32, y: i32) -> u32 {
    let t = w.new_thing(V3::new(x as f64 + 0.5, y as f64 + 0.5, 0.0), 0.0, None, Kind::Creature(Box::new(Creature::new(CreatureKind::Zombie))));
    let uid = w.add_thing(t);
    run(w, 1);
    let t = w.things.get_mut(&uid).unwrap();
    t.affect_flags = af::BULLET | af::EXPLOSION | af::FIREBALL;
    t.flags |= tf::COLLIDABLE;
    let c = t.creature_mut().unwrap();
    c.state = St::Sleep;
    c.base_state = St::Sleep;
    c.return_state = St::Sleep;
    c.count = 1e9;
    uid
}

#[test]
fn pistol_hits_for_26_and_knocks_back() {
    let mut w = World::new(config(), &arena(20, 12, (3, 5)));
    let z = pinned_zombie(&mut w, 7, 5);
    let x0 = w.things[&z].pos.x;
    w.step(&fire_tap());
    run(&mut w, 3);
    let c = creature(&w, z);
    assert_eq!(c.life, 74.0);
    assert!(w.things[&z].pos.x > x0, "knocked back away from the shooter");
    assert!(w.events.contains(&Event::Sound(Sfx::PistolFire)));
}

#[test]
fn double_damage_upgrade_applies_to_pistol() {
    let mut w = World::new(config(), &arena(20, 12, (3, 5)));
    for _ in 0..7 {
        let ev = w.upgrades.log_kill(w.fps);
        w.handle_upgrade_events(ev);
    }
    assert_eq!(w.upgrades.multiplier, 8);
    let pd = creature(&w, player_uid(&w)).player.as_ref().unwrap();
    assert!(pd.slots[WeaponKind::Uzi.index()].active, "UZI unlocked at x5");
    let z = pinned_zombie(&mut w, 7, 5);
    // FastFire (x3) made the pistol automatic: it fires while held.
    let mut k = RawKeys::default();
    k.fire = RawKey::held(true);
    w.step(&[k, RawKeys::default()]);
    run(&mut w, 3);
    assert_eq!(creature(&w, z).life, 48.0);
}

#[test]
fn kill_scores_with_multiplier_and_raises_combo() {
    let mut w = World::new(config(), &arena(20, 12, (3, 5)));
    let z = pinned_zombie(&mut w, 7, 5);
    w.things.get_mut(&z).unwrap().creature_mut().unwrap().life = 20.0;
    w.step(&fire_tap());
    run(&mut w, 40);
    assert_eq!(w.kills, 1);
    assert_eq!(w.upgrades.multiplier, 2);
    assert_eq!(w.score, 200, "100 points x multiplier 2");
    // The corpse disappears after its dead time (2 s) and the combo decays.
    run(&mut w, 200);
    assert!(!w.things.contains_key(&z));
    assert_eq!(w.zombie_count, 0, "the live-zombie counter must drop when the corpse is removed");
    assert_eq!(w.upgrades.multiplier, 1);
}

#[test]
fn clearing_level_one_starts_level_two() {
    let mut w = World::new(config(), &maps::room(0));
    let mut level_up_tick = None;
    for tick in 0..6000 {
        player_mut(&mut w).invincible = 1_000;
        // Kill every zombie as soon as it can be hit.
        let targets: Vec<(u32, V3)> = w
            .things
            .values()
            .filter(|t| t.affect_flags & af::BULLET != 0 && t.creature().is_some_and(|c| c.kind == CreatureKind::Zombie))
            .map(|t| (t.uid, t.pos))
            .collect();
        for (uid, pos) in targets {
            let a = Affect { kind: af::BULLET, damage: 1000.0, affector_id: 0, affector_pos: pos + V3::new(1.0, 0.0, 0.0), affector_angle: 0.0, range: 0.0 };
            w.affect(uid, &a);
        }
        w.step(&idle());
        if w.upgrades.level_index == 2 {
            level_up_tick = Some(tick);
            break;
        }
    }
    assert!(level_up_tick.is_some(), "level 2 never started: kills={} zombie_count={} quota={:?}", w.kills, w.zombie_count, w.upgrades.level);
    assert_eq!(w.kills, 10, "level 1 has exactly 10 zombies");
    assert_eq!(w.zombie_count, 0);
    // Level 2 spawns a new wave.
    run(&mut w, 200);
    assert!(w.zombie_count > 0, "level 2 spawns zombies again");
}

#[test]
fn barrel_chain_reaction_propagates_within_range_only() {
    let mut w = World::new(config(), &arena(30, 12, (2, 2)));
    let near: Vec<u32> = [5, 7, 9, 11].iter().map(|&x| w.add_barrel(V3::new(x as f64 + 0.5, 6.5, 0.0), None, 100.0)).collect();
    let far = w.add_barrel(V3::new(22.5, 6.5, 0.0), None, 100.0);
    run(&mut w, 2);
    let a = Affect { kind: af::EXPLOSION, damage: 100.0, affector_id: 0, affector_pos: V3::new(5.5, 6.5, 0.0), affector_angle: 0.0, range: 2.0 };
    w.affect(near[0], &a);
    let mut gone_at = Vec::new();
    for tick in 0..40 {
        w.step(&idle());
        for (i, b) in near.iter().enumerate() {
            let alive = w.things.get(b).is_some_and(|t| !t.deleted);
            if !alive && gone_at.len() == i {
                gone_at.push(tick);
            }
        }
    }
    assert_eq!(gone_at.len(), 4, "all chained barrels exploded");
    assert!(gone_at.windows(2).all(|p| p[1] > p[0]), "one link per tick or slower: {gone_at:?}");
    assert!(w.things.get(&far).is_some_and(|t| !t.deleted), "barrel out of range survives");
    assert_eq!(w.events.iter().filter(|e| matches!(e, Event::Explosion { .. })).count(), 4);
}

#[test]
fn explosion_damage_falls_off_with_distance() {
    let mut w = World::new(config(), &arena(30, 12, (2, 2)));
    let z_near = pinned_zombie(&mut w, 10, 5);
    let z_mid = pinned_zombie(&mut w, 11, 7); // distance ~1.58 of 2.25
    w.add_explosion(V3::new(10.5, 5.5, 0.0), 0.0, None, 150.0, 0, false, 0);
    run(&mut w, 3);
    assert_eq!(creature(&w, z_near).life, 100.0 - 150.0);
    assert_eq!(creature(&w, z_mid).life, 100.0 - 75.0);
}

#[test]
fn zombie_paths_around_a_wall_and_attacks() {
    let mut map = arena(24, 16, (18, 7));
    map.solids.push([12, 2, 13, 14]); // wall with gaps at the top and bottom rows
    let mut w = World::new(config(), &map);
    player_mut(&mut w).invincible = 0;
    let t = w.new_thing(V3::new(5.5, 7.5, 0.0), 0.0, None, Kind::Creature(Box::new(Creature::new(CreatureKind::Zombie))));
    let z = w.add_thing(t);
    let mut hit = false;
    for _ in 0..4000 {
        w.step(&idle());
        player_mut(&mut w).invincible = 0;
        let c = creature(&w, player_uid(&w));
        if c.state == St::ZombieHit || c.life < 200.0 {
            hit = true;
            break;
        }
    }
    assert!(hit, "zombie never reached the player; it ended at {:?}", w.things[&z].pos);
    let zp = w.things[&z].pos;
    let pp = w.things[&player_uid(&w)].pos;
    assert!(zp.dist2d(pp) < 2.0, "attacker is adjacent");
}

#[test]
fn player_cannot_walk_through_solid_cells() {
    let mut map = arena(20, 12, (5, 5));
    map.solids.push([8, 1, 9, 11]);
    let mut w = World::new(config(), &map);
    let mut k = RawKeys::default();
    k.right = RawKey::held(true);
    for _ in 0..100 {
        w.step(&[k, RawKeys::default()]);
    }
    let p = w.things[&player_uid(&w)].pos;
    assert!(p.x < 8.0 - 0.45 * 0.85 + 1e-9, "player at {p:?} entered the wall");
    assert!(p.x > 7.0, "player walked up to the wall");
}

#[test]
fn diagonal_movement_is_not_normalised() {
    let mut w = World::new(config(), &arena(30, 30, (5, 5)));
    let mut k = RawKeys::default();
    k.right = RawKey::held(true);
    k.down = RawKey::held(true);
    let p0 = w.things[&player_uid(&w)].pos;
    for _ in 0..10 {
        w.step(&[k, RawKeys::default()]);
    }
    let p1 = w.things[&player_uid(&w)].pos;
    assert!((p1.x - p0.x - 1.6).abs() < 1e-9 && (p1.y - p0.y - 1.6).abs() < 1e-9);
}

#[test]
fn grenade_power_follows_hold_time_and_explodes_after_fuse() {
    let mut w = World::new(config(), &arena(40, 12, (3, 5)));
    let ev = w.upgrades.set_multiplier(20, w.fps);
    w.handle_upgrade_events(ev);
    let uid = player_uid(&w);
    {
        let pd = w.things.get_mut(&uid).unwrap().creature_mut().unwrap().player.as_mut().unwrap();
        pd.current = WeaponKind::Grenade;
    }
    let mut k = RawKeys::default();
    k.fire = RawKey::held(true);
    for _ in 0..25 {
        w.step(&[k, RawKeys::default()]);
    }
    k.fire = RawKey::held(false);
    w.step(&[k, RawKeys::default()]);
    let g = w.things.values().find(|t| matches!(t.kind, Kind::Grenade(_))).map(|t| t.uid).expect("grenade thrown");
    if let Kind::Grenade(gr) = &w.things[&g].kind {
        assert_eq!(gr.power, 0.75, "1 s hold is clamped to 0.75");
    }
    run(&mut w, 62);
    assert!(!w.things.contains_key(&g) || w.things[&g].deleted);
    assert!(w.events.iter().any(|e| matches!(e, Event::Explosion { .. })));
    let gx = w.things.values().find(|t| matches!(t.kind, Kind::Explosion(_))).map(|t| t.pos.x).unwrap_or(0.0);
    assert!(gx > 6.0, "grenade travelled: exploded at x={gx}");
}

#[test]
fn level_one_spawns_and_clears() {
    let map = maps::room(0);
    let mut w = World::new(config(), &map);
    player_mut(&mut w).invincible = 1_000_000;
    run(&mut w, 30 * 25);
    assert!(w.zombie_count > 0, "level 1 spawns zombies");
    assert!(w.zombie_count <= 10);
}

#[test]
fn deterministic_replay() {
    let script = |w: &mut World| {
        for i in 0..1500u32 {
            let mut k = RawKeys::default();
            k.right = RawKey::held(i % 200 < 60);
            k.left = RawKey::held((100..160).contains(&(i % 200)));
            k.up = RawKey::held(i % 300 < 40);
            k.fire = RawKey { down: i % 7 < 3, pressed_edge: i % 7 == 0, released_edge: i % 7 == 3 };
            w.step(&[k, RawKeys::default()]);
        }
    };
    let digest = |w: &World| {
        let mut s = format!("{}|{}|{}|", w.score, w.kills, w.upgrades.multiplier);
        for t in w.things.values() {
            s.push_str(&format!("{}:{:.6},{:.6};", t.uid, t.pos.x, t.pos.y));
        }
        s
    };
    let cfg = Config { seed: 42, ..Config::default() };
    let mut a = World::new(cfg.clone(), &maps::room(0));
    let mut b = World::new(cfg, &maps::room(0));
    script(&mut a);
    script(&mut b);
    assert_eq!(digest(&a), digest(&b));
}

#[test]
fn every_room_runs_in_every_mode() {
    for room in 0..maps::ROOM_COUNT {
        for mode in [Mode::Single, Mode::Coop, Mode::DeathMatch] {
            let cfg = Config { mode, difficulty: 3, seed: room as u64, ..Config::default() };
            let mut w = World::new(cfg, &maps::room(room));
            let expected_players = if mode == Mode::Single { 1 } else { 2 };
            assert_eq!(w.players.len(), expected_players, "room {room} {mode:?}");
            for i in 0..300u32 {
                let mut k = RawKeys::default();
                k.left = RawKey::held(i % 90 < 30);
                k.down = RawKey::held(i % 60 < 20);
                k.fire = RawKey::held(i % 4 < 2);
                w.step(&[k, k]);
            }
            for t in w.things.values() {
                assert!(!t.pos.is_nan(), "NaN position in room {room} {mode:?}: {:?}", t.kind);
            }
        }
    }
}

#[test]
fn deathmatch_starts_with_everything_unlocked_but_empty() {
    let cfg = Config { mode: Mode::DeathMatch, ..Config::default() };
    let w = World::new(cfg, &maps::room(0));
    assert_eq!(w.upgrades.multiplier, 200);
    for &uid in &w.players {
        let pd = creature(&w, uid).player.as_ref().unwrap();
        assert!(pd.slots.iter().all(|s| s.active));
        assert!(pd.slots.iter().filter(|s| s.weapon.kind != WeaponKind::Pistol).all(|s| s.weapon.ammo == 0));
        assert_eq!(pd.current, WeaponKind::Pistol);
    }
}

#[test]
fn placed_barrel_waits_for_the_player_to_leave() {
    let mut w = World::new(config(), &arena(20, 12, (5, 5)));
    let ev = w.upgrades.set_multiplier(15, w.fps);
    w.handle_upgrade_events(ev);
    let uid = player_uid(&w);
    w.things.get_mut(&uid).unwrap().creature_mut().unwrap().player.as_mut().unwrap().current = WeaponKind::Barrel;
    w.step(&fire_tap());
    run(&mut w, 2);
    let b = w.things.values().find(|t| matches!(t.kind, Kind::Barrel(_))).map(|t| t.uid).expect("barrel placed");
    assert_eq!(w.things[&b].pos, V3::new(5.5, 5.5, 0.0), "placed on the player's own cell");
    assert_eq!(w.things[&b].flags & tf::COLLIDABLE, 0, "not solid while the player stands on it");
    let mut k = RawKeys::default();
    k.left = RawKey::held(true);
    for _ in 0..30 {
        w.step(&[k, RawKeys::default()]);
    }
    assert!(w.things[&b].flags & tf::COLLIDABLE != 0);
    assert!((w.things[&b].radius - 0.42).abs() < 0.06);
}
