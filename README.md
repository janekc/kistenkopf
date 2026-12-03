# Boxhead: 2Play Rooms in Rust

A memory-safe rewrite of the Flash game *Boxhead: 2Play Rooms*, reverse-engineered from the
original SWF. It runs natively and in the browser (WebAssembly) on
[macroquad](https://github.com/not-fl3/macroquad).

Every gameplay number comes from the decompiled ActionScript, not from guesswork. [`SPEC.md`](SPEC.md) documents
the mechanics with references to the original classes, and `tools/re/` reproduces the
extraction.

## Build and run

```sh
cargo run --release                                   # native
cargo test                                            # simulation tests
cargo build --target wasm32-unknown-unknown --release # web build only
./web/build.sh && python3 -m http.server -d web/dist 8080   # play at http://localhost:8080
```

**Optional original sound effects.** Run `tools/convert_sfx.sh` (needs `ffmpeg`). It converts the
samples extracted from the SWF into `assets/sfx/*.ogg`. `web/build.sh` copies them into the web
bundle. Without them, the game synthesises every effect procedurally at start-up.

## Controls

| | Single player | Player 1 (2-player) | Player 2 (2-player) |
|---|---|---|---|
| Move | arrows or WASD | arrows | W A S D |
| Fire | Space, `/` or M | `/` or M | Space |
| Next / previous weapon | `.` or E / `,` or Q | `.` / `,` | E / Q |
| Select weapon | 1 – 9, 0 | — | — |
| Pause | P (Esc in pause: back to menu) | P | P |

## Layout

| Path | Contents |
|---|---|
| `src/sim/` | Headless, deterministic, fixed-timestep simulation with no rendering dependencies: map grid and flow-field navigation, collision, creatures, weapons, shots, objects, waves, combo and upgrades. |
| `src/maps/` | Typed loader for the 18 room layouts (`assets/maps/*.json`, embedded at compile time). |
| `src/render/` | Procedural 2.5D renderer: extruded scenery, Boxhead-style characters, effects, a persistent decal floor, HUD and split screen. |
| `src/input/` | Keyboard bindings for one or two local players. |
| `src/audio/` | Sound playback with the original samples or a procedural synthesiser, plus zombie ambience. |
| `src/app.rs` | Menu, game loop (25 Hz × game speed) and debrief. |
| `web/` | `index.html`, `mq_js_bundle.js` (from macroquad 0.4.16) and `build.sh`. |
| `tools/re/` | Reverse-engineering scripts: de-obfuscation helper, room and model-data extraction. |
| `assets/maps/` | Extracted room data. |
| `decompiled/`, `assets/original/` | The original SWF and its decompiled sources, sounds and model data. These are third-party copyrighted material and git-ignored. |

## Development notes

**Tests.** `cargo test` runs 47 tests: unit tests in `src/sim/*`, `src/maps/` and `src/audio/synth.rs`, plus the behavioural tests in `src/sim/tests.rs`. They cover:
* weapon stats, damage/fire-rate/ammo upgrades and the shotgun spread;
* combo multiplier growth, decay and permanent unlocks, plus the level and devil tables;
* clearing level 1 in room 1 starts level 2, and the live-zombie counter returns to zero;
* kill scoring, explosion falloff, and barrel chain reactions with a range limit;
* the flow field, and a zombie routing around a wall to attack the player;
* wall collision, un-normalised diagonals, grenade power and fuse, and barrel placement;
* deterministic replay, every room in every mode, and the deathmatch start state;
* room data parsing and the synthesised WAV output.

**Scripted screenshots (native only).** `BOXHEAD_AUTOPLAY` skips the menu, plays a scripted run and saves a PNG, for example:

```sh
BOXHEAD_AUTOPLAY="room=0;mode=coop;frames=600;fire=1;god=1;multiplier=60;next=7;shot=out.png" cargo run --release
```

Keys: `room` (0–17), `mode` (`single`/`coop`/`dm`), `difficulty` (0–3), `frames`, `fire`, `god` (players invulnerable), `multiplier` (start combo, unlocks upgrades), `next` (taps of next-weapon), `shot` (PNG path).

**Web build specifics.**
* `.cargo/config.toml` passes `--allow-undefined` to the wasm linker: quad-snd's audio functions are JS imports from `mq_js_bundle.js`, which current `rust-lld` otherwise rejects.
* `web/index.html` declares a global `register_plugin` before the bundle, because the stock bundle's quad-net plugin assigns it under `"use strict"`.
* Sounds load in a background coroutine, so the menu shows immediately even while the browser decodes audio.

## Deliberate deviations from the original

Details are in SPEC §12.

1. **Visuals are procedural.**
   * Characters, scenery and effects are drawn from primitives in the original palette, instead of the pre-rendered XSI vector models and timeline art.
   * Occlusion uses one y-sorted list instead of separate floor/cover bitmaps; the result looks the same.
2. **The simulation is deterministic.**
   * A seeded PRNG replaces `Math.random`.
   * Entities update in creation order, where AS2 `for…in` order was not reproducible anyway.
   * The flow-field BFS completes every tick instead of being time-sliced on a 3 ms wall-clock budget.
   * Grenade wind-up is measured in ticks.
3. **Bullet rays only hit ahead of the muzzle.** The original tested against an infinite line.
4. **The fixed timestep allows up to 4 catch-up ticks per frame.** The original allowed 1, so it slowed down on frame drops.
   Frames between two ticks are drawn with **interpolated positions and camera** (one tick of latency), so motion is smooth on modern displays. The simulation itself stays at 25 Hz.
5. **All 18 rooms are unlocked**, including the ones that required hosting on Crazy Monkey Games.
6. **Front-end extras are dropped:** intro movie, high-score submission, tracking and context menu. The menus are minimal.
7. **Unreachable content is not implemented:** Devastator, Smart Bomb, D-Laser and homing missiles.
8. **Small approximations:**
   * The muzzle offset always uses the weapon's stand-pose table, even while walking.
   * Zombie ambience counts zombies near a player (about ±10.5 × 8 cells) rather than those drawn, and assumes 2-second samples.
   * A zero-distance push-out between two things is skipped instead of producing NaN.
   * The HUD layout approximates the original clips.
   * The debrief appears 1.5 s after the game ends, and the menu starts on room 1 (the original defaulted to room 9).
9. **Controls** keep the original 2-player layout, adding M as an extra player-1 fire key, and accept both key sets in single player.

The original's oddities are reproduced on purpose, for example:
* tilt factor `-sin(45 rad)`;
* un-normalised diagonal movement;
* ammo refills whenever a weapon receives another upgrade;
* float-accumulated devil counts.
