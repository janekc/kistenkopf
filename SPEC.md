# Boxhead: 2Play Rooms — Reverse-Engineering Spec

Everything below was read out of the decompiled ActionScript 2 in `decompiled/scripts/`
(class files are cited as `Class.method`). Where a value is **derived** rather than
literally present, the derivation is shown. Items marked **[quirk]** are behaviours of
the shipped code that look accidental but are reproduced as-is unless listed in §12.

---

## 0. Provenance

| Item | Value |
|---|---|
| Source | `https://files.twoplayergames.org/files/games/o1/Boxhead_2Play.swf` → `assets/original/boxhead.swf` |
| SHA-256 | `34ff145d96891ddea20278700c8b1fb6fd6273ca0e71b73d8bdf0df183fdbece` |
| Format | `CWS` (zlib), SWF v8, **ActionScript 2** |
| Stage | 640 × 480 px, **50 FPS** display rate, 63 root frames |
| Obfuscation | Control-flow flattening (`eval("\x01")` state machines), decoy `ConstantPool`s, jumps out of tag bounds into hidden `UnknownTag(255)` payloads |
| De-obfuscation | JPEXS FFDec 26.6.0 with `autoDeobfuscate=1`. It only finishes once the 4.6 MB model-data `DoAction` in sprite 755 is removed first (`tools/re/strip_big_doaction.py`). |
| Outputs | `decompiled/scripts/` (183 clean AS2 classes and frame scripts), `decompiled/sounds/` (32 sounds), `decompiled/texts/`, `decompiled/models/xsi_model_data.as` (character vector data) and `xsi_info.json` (frame counts, muzzle offsets) |
| Maps | `tools/re/rooms.py` → `assets/maps/room_single_00NN.json` (18 rooms) and `pieces.json` |

---

## 1. Units, Time, Projection, Rendering

### 1.1 Units
* **World unit = 1 cell = 32 px** (`CMap_Cell.mCellSize = 32`). All positions, speeds and radii below are in cells. Speeds are in cells/tick.
* Room size = `_Size` clip bounds / 32, rounded (`CMap` ctor). Room cells along the border are forced to `EdgeOfMap | Solid` (`CMap.InitCells`).

### 1.2 Time
* Display: 50 FPS. Simulation: `CMain.ProcessFrames(mFPS)` runs fixed ticks at **`mFPS = 25 × GameSpeed`** ticks/s, capped at **1 tick per display frame** (`mFrameCap = 1`).
* `GameSpeed` option: Slow = 0 → treated as **0.5**, Normal = **1** (default), Fast = 2 (`CMain.State_InitWorld`). That gives 12.5 / **25** / 50 ticks/s.
* Durations come in two kinds:
  * **Real-time durations** are written in terms of `CMain.mFPS` (e.g. "2 s" = `2 × mFPS` ticks) and scale with game speed. In this spec they appear as **`N s`**.
  * **Fixed tick counts** are literal numbers and appear as **`N t`**.
  * The level/wave tables are built while `mFPS = 25` (world init happens before `State_InitWorld`), so they are fixed tick counts.
* Simulation order per tick (`CWorld.Process`): pause toggle (`P`) → `CThing_Collection.Process` → `CUpgrades.Process` (waves and combo decay) → `CHud.Process`.
* `CThing_Collection.Process` runs these steps in order:
  1. Dispose the things deleted on the previous tick.
  2. Call `Process()` on every thing.
  3. Advance the navigation flow field (§6).
* Deletion is deferred by one tick. A thing added mid-iteration is first processed on the next tick.

### 1.3 Projection ("2.5D")
* The floor is a **top-down orthographic plan**: `screen = (x·32, y·32)` in room pixels (`CThing_Position.ConvertCellToScreen`).
* Height `z` (cells, up = positive) shifts objects up the screen: `screen_y = (y + z·PFactor)·32`.
  * `PFactor = −sin(mTilt)` with `mTilt = 45` from the model data, evaluated in **radians** **[quirk]** (`CDrawPrimitive_XSI_DI.LoadAnimation`).
  * So **`PFactor = −0.850904`**: 1 cell of height = 27.23 px up.
* Characters are pre-rendered vector models (Softimage XSI export):
  * a camera elevation of 45°, global scale 0.35 (`CDrawPrimitive_XSI.mGlobalScale`);
  * 16 facing directions for stand poses and 8 for the rest;
  * the facing is picked through a 256-step angle lookup.
* **Static scenery** (`Piece.*`) is box extrusion art (palette from the SWF fills):
  * **Top face** `#FFFFFF`: the footprint rectangle translated up by its height.
  * **South face** `#888888`: fills the gap between the top face and the footprint's south edge.
  * **Drop shadow**: `#000000` at alpha 64/255, cast towards the west.
  * **Floor**: flat `#EBDCC7`.
  * Per-piece footprint, art bounds and cover bounds (px, local to the piece origin) are in `assets/maps/pieces.json`. Visual height in px = `solid_top − art_top`:

| Piece | Footprint (cells) | Height px | Piece | Footprint | Height px |
|---|---|---|---|---|---|
| WallPost | 2×2 | 49.25 | Cube1 | 2×2 | 26.6 |
| Wall1 | 6×2 | 30.65 | Column | 2×2 | 42.6 |
| Wall2 | 2×4 | 53.1 | Column2 | 2×2 | 106.6 |
| Slab | 4×3 | 39.85 | FallenColumn1 | 2×3 | 31.45 |
| Slab_Large | 8×6 | 39.85 | | | |

### 1.4 Draw order and occlusion (`CWorld.Draw_PlayerPlane`, `CMap.Draw`)
1. Blit the **floor bitmap**: the room plan, all `Piece` art, and every decal so far.
2. Draw all things in the visible cell range (padded by 0.5 / +1 row).
   * Things are bucketed by integer screen-y `⌊mY·32⌋` and drawn in ascending order.
   * Things with `mFlag_SortFloor` use `⌊mY⌋·32`, so they draw first in their row. These are mines, charge packs and corpses.
3. Blit the **cover bitmap**: the `_Cover` sub-clip of every piece, i.e. the upper part of the box that must hide characters standing *north* of it.
4. Brightness flash, then HUD.

### 1.5 Decals (`CMap_Decal`)
Decals are stamped **permanently into the floor bitmap** and never fade. A mask (`bmDecalMask`, the inverted alpha of all `Piece` art) stops them painting over scenery.
* **Blood splat** (`Effect.BloodSplat`, scale 1×0.6, one of 3 frames): random offset ±0.25 cells. It is stamped:
  * when a creature is hit;
  * on every knock-back tick of a bullet or zombie hit;
  * on every tick of the dying animation;
  * on entering the dead state.
* **Scorch mark** (`Effect.ScorchMark`): stamped at each explosion centre and where a fake wall is destroyed.

### 1.6 Camera (`CWorld.Process_Tracking`)
* **Single/Co-op:**
  * The target is the average position of the living players (`TrackThing`).
  * The camera chases it at ≤ 0.16 cells per draw. If the gap `d` exceeds 0.16, the step is `0.16·((d−0.16)/5 + 1)`.
  * The 640×480 view rectangle is clamped so that one cell of border stays off-screen.
* **Deathmatch:**
  * Split screen: two 480×480 views of the players, each scaled ×(320/480) and placed side by side with a vertical offset of 80 px.
  * By default (`mViewSide_DeathMatch = 1`) player 1, who uses the arrow keys, gets the **right** half. The "switch sides" option swaps the halves.
* **Shake:** each explosion adds `(0, 30)` px if `|shake| < 32`. Every draw sets `shake = −shake·0.5`, and it snaps to 0 below 0.1.
* **Flash:** each explosion sets `brightness = 1`, which decays by 0.2 per draw through a brightness colour matrix.

---

## 2. Game Modes and Options

| | Single | Co-op | Deathmatch |
|---|---|---|---|
| Players | 1 | 2, shared camera | 2, split screen |
| Waves / levels | yes | yes | **no** (`CUpgrades.Process` returns early) |
| Start multiplier | from difficulty | from difficulty | **200** (every upgrade unlocked) |
| Start weapons | pistol | pistol | all unlocked but **emptied** (`ResetWeapons`), pistol only |
| Respawn | none: death ends the game | after death, near the other player | after death, far from the other player |
| Player damage from players | `DamageActive` option (default on) | `DamageActive` option | always on |
| Mines also trigger on players | no | no | yes |
| Pickup crate respawn | 30 s | 30 s | 10 s |
| End condition | the player dies | both players dead at once (`mPlayerCount ≤ 0`) | one player has died `[5,10,20,50][GameAmount]` times (default 10) |

* **Rooms:** all 18 rooms (`ROOM_Single_0001…0018`) are offered in every mode. Some are flagged "exclusive" (locked unless hosted on CMG): Single 14–18, Co-op and DM 5–18.
* **Options** (`CScreen_SelectWorld`, defaults from `CSaveData`):
  * Difficulty: Beginner / Intermediate / Expert / Nightmare (default Beginner).
  * GameSpeed: Slow / **Normal** / Fast.
  * Devils On/Off (default On).
  * Collisions On/Off: player-vs-thing push-out (default On).
  * Damage On/Off (default On). Off makes **players** ignore all Bullet and Explosion affects, their own included. Zombie and fireball hits still apply. Forced On in DM.
  * GameAmount: DM kill target index (default 1, i.e. 10 kills).
  * Character per player: SWAT / Bond / GI-Joe / Bambo (P1 default Bambo, P2 default SWAT). This is cosmetic only.
* **Difficulty** (`CUpgrades.SetDifficulty`) replays level-ups and multiplier increments silently, so the matching upgrades are already unlocked:

| Difficulty | Start level | Start multiplier |
|---|---|---|
| Beginner | 1 | 1 |
| Intermediate | 10 | 10 |
| Expert | 20 | 30 |
| Nightmare | 35 | 50 |

---

## 3. Entities

All entities are `CThing`s held in one collection and indexed in a per-cell "mapwho" (`CMap_Mapwho`).
* **ID rules:**
  * `mID` is inherited from the parent, so a bullet carries its shooter's ID.
  * Objects call `MakeIDUnique` (barrel, wall, explosion).
  * An affect never hits a thing with the same `mID` as its affector.
* **Cell collision flags** (`CMap_Cell`):

| Flag | Value |
|---|---|
| Solid | 1 |
| Ledge | 2 |
| Shot | 4 |
| Path | 8 |
| Road | 16 |
| Creature | 32 |
| Player | 64 |
| Object | 128 |
| EdgeOfMap | 256 |

* **Masks built from the flags:**
  * `StaticImpassable` = Solid\|Ledge
  * `NonMovable` = Static\|Creature\|Object\|Player
  * `NoSpawn` = Creature\|Object
  * `Navigation` = Static\|Object
* **Affect types** (`CThing_Affect`):

| Affect | Value |
|---|---|
| Bullet | 1 |
| Explosion | 4 |
| ZombieAttack | 64 |
| PlayerLineOfSight | 128 |
| DevilAttack | 256 |
| FireBall | 512 |

### 3.1 Player (`CThing_Creature_Player`)

**Core stats**

| Stat | Value |
|---|---|
| Life | **200** (max 200) |
| Radius | 0.45 |
| Mass | 2 |
| Height | 1.5 |
| Speed | **0.16** cells/tick per axis |
| Regeneration | +`200 / (30 s)` per tick while `0 < life < max`, i.e. full in 30 s |
| Spawn invulnerability | **200 t**, sprite blinks on odd ticks |
| Respawn invulnerability | 125 t (Co-op), 25 t (DM) |
| Takes damage from | Bullet, Explosion, ZombieAttack, FireBall; also flags PlayerLineOfSight (devils target it) |

**Movement**
* **8-way input:** `delta = (−1/0/+1, −1/0/+1) × 0.16`. Diagonals are **not normalised** **[quirk]**: 0.226 cells/tick.
* Facing follows the last non-zero move delta, so the player always shoots in its facing direction.
* **Collision** (`CMap_Collide.PlayerCollide`) is applied up to 3 times:
  1. Circle push-out against collidable things (if Collisions is on): the new position is pushed out of every overlapping circle (`r + r_other`).
  2. Axis-separated slide against `StaticImpassable` cells. The player is treated as an axis-aligned square of half-size `0.85·r`: try the full step, then x only, then y only.
* **Co-op leash** (`KeepDistance`): a move component is zeroed if it would take the player more than 19 cells horizontally or 13 vertically from the living partner.
* Every tick the player stamps `Player` on its current cell (and clears the previous one).

**Death and respawn**
* Dying animation, then dead for **4 s** (alpha fade in the last second; `CWorld.PlayerDead` is checked during that second).
* Then **25 t** before respawn (Co-op/DM only) at a spawn point:
  * Co-op uses `Spawn_ValidPosition_Close`: nearest to the partner with distance² ≥ 4, within the 19×13 scope, cell not `NoSpawn|Player`.
  * DM uses `_Far`: farthest such point.
* On respawn: life back to 200, all weapons emptied except the pistol, pistol selected.

**Weapon handling**
* Weapons are held in a fixed list of 10. Key `n` selects slot `n` (key 0 = slot 10, the railgun).
* Selection, next/prev and the Space alt-fire only exist for the *first* spawned player (`mTotalPlayerCount == 1`), i.e. single player.
* Next/prev cycles to the next unlocked weapon with ammo.
* An empty weapon auto-switches to the pistol with a red "X is out of ammo!" message.
* The muzzle position comes from the model's `GunPosition_Right` per facing (`decompiled/models/xsi_info.json`). For facing east it is about `(+0.86, +0.28, +0.99)` cells from the player centre.

### 3.2 Zombie (`CThing_Creature_Zombie`)

| Stat | Value |
|---|---|
| Life | 100 |
| Radius | 0.45 |
| Mass | 1 |
| Height | 1.5 |
| Base speed | **0.02** cells/tick × `SpeedUp(level) = min(1 + level/10, 5)`, fixed at spawn |
| Melee damage | **50** |
| Score | 100 |
| Vulnerable to | Bullet, Explosion, FireBall |

* **Movement is cell-to-cell** (`State_CellToCell`):
  * It first reserves the destination cell (sets `Creature` there and clears the old one).
  * The step takes `1/speed` ticks (`√2/speed` diagonally), lerping to the cell centre.
* **Turning** (`State_Turn`) happens in place at `speed·10` rad/tick before any move to a new direction.
* **Attack:** when the cell(s) toward the closest player carry the `Player` flag (`NavReal_dir`, which for a diagonal also checks both orthogonal neighbours):
  1. Turn to face the player.
  2. Play the 4-frame attack animation at `min(0.3·speed·25·1.5, 1)` frames/tick. At level 1 that is 0.2475, so about 17 ticks.
  3. At the animation's end, apply `ZombieAttack(50)` to every affectable thing in the adjacent cell in its facing direction: players and fake walls. Barrels lack that affect flag.
  4. Sleep **10 t**.

### 3.3 Devil (`CThing_Creature_Devil`)

| Stat | Value |
|---|---|
| Life | **1000** |
| Radius / scale | 0.42 |
| Mass | 5 |
| Height | 1.8 |
| Base speed | **0.04** × `SpeedUp(level)` (same table as zombies) |
| Score | 1000 |
| Fireball damage | **50** |
| Attack range | **5 cells** |
| Initial cooldown | 5 t, then `mFireRate = 0` |

* **Attack decision**, checked each time it reaches a cell centre (`Brain`). All of these must hold:
  * the cooldown is ≤ 0;
  * the target is alive;
  * the target is in the devil's current 8-way facing direction;
  * distance ≤ 5;
  * a line-of-sight ray (radius 0.1, `PlayerLineOfSight` flags) hits the target first.
* **Attack:**
  * 4-frame animation at `min(0.2·speed·25·1.5, 1)` frames/tick.
  * The fireball spawns on frame 3 at the midpoint of both hands (fallback: `pos + facing·0.63`, z = 0.84).
* **Fireball** (`CThing_Shot_FireBall`):
  * Speed 0.15 × 1.02 per tick, radius 0.25.
  * It explodes on any circle or wall contact (`GenericCollide`) and applies `FireBall(50)` to everything in a 0.5×0.5 box.
* **Obstacle clearing:**
  * If an `Object` (barrel, fake wall) blocks the path toward the player, it fires a "damage-multiply" fireball: radius 1, `DevilAttack(10000)`.
  * On entering the map it clears blocking objects with `DevilAttack(100000)` (`State_RemoveObject`).
* Devils use the same navigation as zombies but with `tForceIt = true` (no 5-scan budget).

### 3.4 Placeable / map objects

| Object | Life | Radius | Hit by | On death |
|---|---|---|---|---|
| **Barrel** (`CThing_Object_Barrel`) | 1 | 0.42 (grows from 0 at +0.05/t if placed on the player's cell) | Bullet, Explosion, DevilAttack, FireBall | Explosion with the barrel's damage: map barrels **100**, placed barrels **150**. Applies BigBang/Cluster upgrades. |
| **Fake wall** (`CThing_Object_Wall`) | **1000** | 0.42 (grows to 0.48 if placed on the player) | Bullet, Explosion, ZombieAttack, DevilAttack, FireBall | Damage frame = `⌊(1 − life/1000)·frames⌋`. On death: fade 20 alpha/tick, smoke cloud, scorch. |
| **Claymore** (`CThing_Object_Mine`) | — | floor item | — | Triggers when its cell gets `Creature` (DM: also `Player`, after the cell first clears). Detonates **2 s** later with an explosion of 100. |
| **Charge pack** (`CThing_Object_ChargePack`) | — | floor item | — | Remote: the next fire press detonates **all** the owner's packs. Explodes about 3 t later (`counter = 0.1 s`). Damage **150**. |
| **Pickup crate** (`CThing_Object_Pickup`) | — | — | — | Taken when a living player is on its cell (§8.4). |

* Barrels and fake walls set `Object` on their cell. Zombies treat it as impassable when navigating.
* Placeables (and thrown grenades) originate at `GetWeaponPosition()`. The "stand"/"walk" poses that these weapons mimic have no `GunPosition_Right` node, so it falls back to the **player's own position**:
  * the object lands in the player's own cell, snapped to its centre;
  * placement needs that cell to have `mChildCount ≤ 1` (only the player in it), otherwise nothing is placed and no ammo is used;
  * the barrel/wall then waits for the player to leave the cell and grows its radius (§3.4).
* **Turrets do not exist** in this game. No turret class, symbol or upgrade is present in the SWF.

---

## 4. Weapons (`Thing/Weapon/*`, `CThing_Weapon.Update`)

### 4.1 Firing rules
* `mFireRate` is a cooldown in **ticks**, counted down only while the weapon is selected.
* **Auto** weapons fire while the key is held.
* **Semi-auto** weapons fire on press. The press is latched, so a press during cooldown fires when the cooldown ends.
* **Grenades** fire on **release**.
* Ammo `999999` = infinite.

| # | Weapon | Unlock (multiplier) | Damage | Cooldown (t) | Ammo | Fire mode | Range / behaviour | Explosion radius |
|---|---|---|---|---|---|---|---|---|
| 1 | **Pistol** | start | **26** | 8 | ∞ | semi | hitscan, range 8 | — |
| 2 | **UZI** | ×5 | **35** | 4 | 100 | auto | hitscan, range 8 | — |
| 3 | **Shotgun** | ×10 | **51** per pellet | 12 | 20 | semi | 3 pellets: 0°, ±1.25°; range 7 | — |
| 4 | **Barrel** | ×15 | 150 (as explosion) | 1 | 10 | semi | places a barrel | 2.25 |
| 5 | **Grenade** | ×20 | **150** | 12 | 20 | on release | ballistic, 60 t fuse | 2.25 |
| 6 | **Fake wall** | ×30 | — (life 1000) | 1 | 5 | semi | places a wall | — |
| 7 | **Claymore** | ×40 | **100** | 1 | 10 | semi | places a mine | 2.0 |
| 8 | **Rocket launcher** | ×50 | **250** | 12 | 20 | semi | projectile | 2.75 |
| 9 | **Charge pack** | ×55 | **150** | 1 | 10 | semi | place, then press again to detonate | 2.25 |
| 0 | **Railgun** | ×70 | **100** | 5 | 15 | semi | piercing line, range 10 | — |

### 4.2 Projectile and hit details
* **Hitscan bullet** (`CThing_Shot_Bullet`, `CMap_Collide.Collide_Line`):
  * A segment from the muzzle to `muzzle + range·dir` is sampled in 1-cell steps. At each sample, every not-yet-visited cell under a 0.08-wide box is tested.
  * A solid cell is tested by intersecting the line with its entry edges. A thing is tested by `dist(centre, line)² < r²`. The test uses the *infinite* line **[quirk]**.
  * The hit closest to the muzzle wins. The tracer is shortened to it and `Bullet(dmg)` is applied to that one thing.
  * A spark (1 in 3) and a wall-hit sound are added. The tracer lasts 2 t.
* **Shotgun spread:**
  * Centre pellet, plus pairs at `±k·s` for `k = 1..(WideShot ? 2 : 1)`, where `s = 1.25°·(WideShot+1)`.
  * WideShot = 1 (step 2.5°) and WiderShot = 2 (step 3.75°) give 5 pellets.
  * The second pair is delayed 1 tick.
* **Railgun** (`CThing_Shot_Railgun`): the line runs to the first *wall* only, then `Affect_Line` applies `Bullet(100)` to **every** thing within 0.04 of it, so it pierces.
* **Rocket** (`CThing_Shot_Rocket`):
  * Speed 0.5 cells/tick, multiplied by 1.1 each tick.
  * Each tick, the movement segment is ray-tested (radius 0.04, Bullet flags). On the first hit, it explodes.
  * Leaves rocket smoke on 50% of ticks.
* **Grenade** (`CThing_Shot_Grenade`):
  * `power = clamp(hold_seconds, 0.25, 0.75)`, measured from key press to release in wall-clock ms.
  * Spawns at z = 1.25 with `v = (cos θ, sin θ, 0.5)·power`.
  * Gravity −0.06/tick. On floor contact: `vz = |vz|` (0 if ≤ 0.06) and `v *= 0.5`.
  * On circle or wall contact: reflect, then xy ×0.25.
  * A bounce plays a sound if `|v| > 0.06`. Explodes after 60 t.
  * Its radius is 0.1, and it collides with things whose top is above it.

### 4.3 Upgrades (`CUpgrades.InitLists` / `ApplyUpgrade_Weapon` / `ApplyUpgrade_Object`)
Reaching combo multiplier **N** for the first time unlocks every entry listed at N. Unlocks are permanent for the session.

| Mult. | Upgrade | Mult. | Upgrade | Mult. | Upgrade |
|---|---|---|---|---|---|
| 3 | Pistol FastFire | 33 | Grenade ClusterExplode | 56 | Shotgun DoubleDamage |
| 5 | **UZI** | 35 | Shotgun LongShot | 57 | Grenade BiggerBang |
| 8 | Pistol DoubleDamage | 36 | Barrel QuadAmmo | 58 | Claymore BigBang |
| 10 | **Shotgun** | 37 | FakeWall DoubleAmmo | 59 | Rocket FastFire |
| 13 | UZI RapidFire | 39 | UZI QuadAmmo | 61 | UZI InfinateRange |
| 15 | **Barrel** | 40 | **Claymore** | 62 | Claymore BiggerBang |
| 17 | UZI DoubleAmmo | 41 | Shotgun QuadAmmo | 63 | ChargePack ClusterExplode |
| 18 | Shotgun FastFire | 42 | Grenade DoubleAmmo | 64 | Claymore QuadAmmo |
| 20 | **Grenade** | 43 | Shotgun RapidFire | 66 | Rocket DoubleAmmo |
| 21 | Shotgun DoubleAmmo | 44 | Barrel BiggerBang | 68 | ChargePack DoubleAmmo |
| 23 | UZI LongShot | 45 | Grenade BigBang | **70** | **Railgun** |
| 26 | Barrel DoubleAmmo | 47 | Claymore ClusterExplode | 72 | Rocket BigBang |
| **30** | **Fake wall** | 48 | UZI DoubleDamage | 74 | ChargePack BigBang |
| 31 | Shotgun WideShot | **50** | **Rocket** | 76 | ChargePack QuadAmmo |
| 32 | Barrel BigBang | 51 | Shotgun WiderShot | 78 | Railgun FastFire |
| | | 52 | Grenade QuadAmmo | 80 | Railgun DoubleAmmo |
| | | 53 | FakeWall QuadAmmo | 85 | Rocket QuadAmmo |
| | | 54 | Claymore DoubleAmmo | 90 | UZI QuadDamage |
| | | **55** | **Charge pack** | 95 | ChargePack BiggerBang |
| | | | | 100 | Railgun RapidFire |
| | | | | 105 | Rocket BiggerBang |
| | | | | 110 | Railgun QuadAmmo |
| | | | | 120 | Rocket RapidFire |
| | | | | 125 | Railgun LongShot |

**Effects of each flag.** Weapons re-apply their flags each tick if anything changed. Objects apply theirs at detonation.

| Flag | Effect |
|---|---|
| DoubleDamage / QuadDamage / FatalDamage | `dmg = base × 2 / 4 / 10` |
| FastFire | becomes auto, same cooldown |
| RapidFire | auto, `cooldown = round(max(base/4, 2))` |
| DoubleAmmo / QuadAmmo | `max = ammo = base × 2 / 4`. This is **re-applied, i.e. refilled, whenever that weapon gets any later upgrade** **[quirk]**. |
| InfinateAmmo | ammo becomes infinite |
| LongShot | `range × 1.5` |
| InfinateRange | `range = 100` |
| WideShot / WiderShot | see shotgun spread above |
| ClusterExplode | the explosion also throws **4 cluster shells**. They are spaced 90° apart with ±22.5° jitter, speed 0.05–0.10, vz 0.5, the same gravity/bounce as grenades, and a 16–23 t fuse. Each explodes with the parent's damage. |
| BigBang / BiggerBang | `n = 1/2` extra explosions at angular step `2π/(1.5n)` (2 or 3 extra), placed 1 cell out with ±(step/8) jitter, each delayed 2–5 t, same damage. These have no further cluster/bang. |

The table also contains `HomingMissiles` and the weapons Devastator, SmartBomb and D-Laser. They are **not reachable**: they are absent from the player's 10-slot loadout, and the rocket never reads `mHomingMissiles`.

---

## 5. Damage, Knock-back, Explosions, Chain Reactions

### 5.1 Explosions (`CThing_Effect_Explosion`, `CThing_Affect_Explosion`)
* `range = 2 + max(dmg − 100, 0)·0.005` cells, so 100 → 2.0, 150 → 2.25 and 250 → 2.75.
* It affects every thing with the Explosion flag in cells overlapping the square `pos ± range`, then applies distance falloff:

| `d / range` | Damage |
|---|---|
| ≤ 0.5 | 100% |
| ≤ 0.75 | 75% |
| ≤ 1 | 50% |
| > 1 | none |

* The explosion has its own unique ID, so **owners hurt themselves** and the "Damage" option only gates players.
* The animation plays at 2.5 frames/tick, followed by shake, flash and a scorch mark.

### 5.2 Chain reactions
* A barrel hit by an explosion queues the affect and resolves it in its own `Process`. It deletes itself and spawns a new explosion with its own damage and upgrade flags.
* The new explosion acts in its own first `Process`, which is the next tick or later.
* So **barrel chains propagate at most one link per tick**, reaching every barrel within the falloff range.

### 5.3 Creature hit reaction (`CThing_Creature.ProcessAffects`)
`d = damage actually dealt`. Knock-back points away from the affector's position.

| Hit | Knock-back length per tick | Animation |
|---|---|---|
| Bullet / FireBall | `max(d·0.4/32, 0.3)/mass` | `shothit_1/2` |
| Explosion | `min(d·0.4/32/mass, 0.3)` | `shothit` |
| ZombieAttack | `max(d·0.2/32/mass, 0.3)` | `shothit` |

* Each knock-back tick the creature moves by its delta (with collision) and then `delta *= 0.65`. The duration is `#halvings until |delta| < 0.01`.
* If life ≤ 0 it dies when the knock-back ends: `dying` animation at 0.34 frames/tick, then dead 2 s (players 4 s, with a 1 s fade), then removed.
* `mInvincible > 0` ignores all affects.

---

## 6. AI and Pathfinding (`CMap_Cell` flow field)

### 6.1 Flow field
* **Grid:** the room's 1-cell grid with 8 neighbours, in the order E, SE, S, SW, W, NW, N, NE (index 0–7; angle = index·45°, y down).
* **BFS** (`Nav_Update`):
  * Seeded from each player's cell. The search runs over **4-connected** neighbours, skipping cells flagged `Navigation` (Solid|Ledge|Object).
  * Each reached cell stores its distance `nDist` and a session stamp `nID`.
  * The search is time-sliced to 5 BFS layers per tick (and a 3 ms budget). When it finishes, it restarts next tick.

### 6.2 Step choice (`Nav_Direction(cur, target)`)
1. `target` = the 8-way direction from the creature's cell to the target player's cell centre. `cur` = its current facing.
2. If the cell's field is fresh (stamped < 2000 ms ago):
   1. Take `target` if that neighbour has a smaller `nDist` and is not blocked (`NavReal_d & NonMovable`; diagonals also check both adjacent orthogonals).
   2. Else take `cur` under the same test.
   3. Else, for zombies only, give up if more than 5 full scans were made this tick (the creature waits 1 s).
   4. Else compute the valid-direction mask (a blocked orthogonal also blocks its two diagonals) and pick the valid neighbour with the lowest `nDist`.
3. If the field is stale, fall back greedily: `target`, then `cur`, then the alternatives at ±1, ±3 (diagonal) or ±2 (orthogonal) around `target`, rotating toward `cur` (random side if equal).
4. If no direction is found, wait 1 s.

### 6.3 Moving and spawning
* **Turning before moving:** if the chosen direction differs from the facing, the creature turns first. If it was already turning, it sleeps `mFPS/3` ticks instead (anti-jitter).
* **Target choice:** the closest living player by 2-D distance, or any player if all are dead.
* **Spawning into the map** (`State_EnterMap`):
  * The spawn marker is usually inside a border cell.
  * The creature faces the first non-static orthogonal neighbour, waits 1 s while that cell holds a creature, then walks in.

---

## 7. Collision Summary
| Mover | Map test | Thing test |
|---|---|---|
| Player | AABB half-size `0.85·r` vs `StaticImpassable`, x/y slide, up to 3 iterations | circle push-out vs `Collidable` things (if Collisions option) |
| Zombie / devil (walking) | grid reservation (`Creature` flag) + navigation masks | — |
| Zombie / devil (knock-back) | AABB `r` vs static, 1 iteration; NaN result kills it | circle push-out |
| Grenade / cluster shell | AABB `r` | circle push-out only vs things taller than its z; reflect |
| Fireball | AABB `r` | any overlap explodes it |
| Bullet / rocket / railgun / line of sight | line vs solid cell edges | line-to-centre distance < r |

---

## 8. Waves, Scoring, Combo

### 8.1 Level table (`CUpgrades.InitLists`, levels 1…100; beyond 100 level 100 repeats as "FOREVER")
* **Zombies:**
  * Total to kill = `10 + 5(L−1)`.
  * Max alive at once = `min(10 + 5(L−1), 60)`, capped further at 40 on low quality.
  * Spawn interval = `max(26 − L, 1)` t.
* **Devils** (if enabled):
  * Spawn interval = `max(251 − L, 25)` t.
  * Max alive and total are built by **iterative f64 accumulation, then `floor`** (reproduce exactly, not in closed form):
    * `cnt₁ = 0, cnt₂ = 1, cntₗ₊₁ = min(cntₗ + 0.3, 5)`
    * `tot₁ = 0, tot₂ = 1, totₗ₊₁ = totₗ + 0.25`
  * The devil countdown drops 1 per tick, or **10 per tick** once no zombies remain to spawn.
* **Spawn point choice:**
  * Zombies take a random start index, then the first point whose cell and entry cell are not `NoSpawn`.
  * Devils take the first point whose cells are not `Creature`.
  * Points with no orthogonal exit are discarded at load.
* **Level clear:** when the zombie and devil quotas are exhausted and none are alive, the level increments, shows `-+-+-+- LEVEL n -+-+-+-` and plays a click.

### 8.2 Score
* A kill adds `mScore × multiplier` (zombie 100, devil 1000).
* The multiplier is incremented *before* scoring.

### 8.3 Combo multiplier
* Each kill: `multiplier += 1` (max 999) and `multiKill += 1`.
* **Decay:** each tick a timer counts down from `GetTicks(m)`. When it drops below 0, `multiplier −= 1` (min 1) and the timer resets.
* `GetTicks(i) = (100 − (min(i,100) − 1))^2.5 / 100000 · (3·mFPS − 3) + 3` ticks. At `mFPS = 25`:

| `i` | Ticks | Seconds |
|---|---|---|
| 1 | 75 | 3.0 |
| 10 | 59.9 | — |
| 25 | 39.3 | — |
| 50 | 16.4 | — |
| 75 | 5.5 | — |
| ≥100 | 3.0 | — |

* **Multi-kill counter:** resets to 0 when its timer (`GetTicks(k)/6`) expires.

### 8.4 Pickups
* **Drops** happen when a cell is not static-impassable and:
  * a zombie kill leaves `multiKill % 5 == 0`;
  * a devil is killed;
  * a player dies in DM.
* Dropped crates expire after 10 s, fading in the last 1 s.
* **Map crates** (from `World_Init_Pickup`) respawn 30 s after pickup (10 s in DM).
* **Contents** (`Player.RandomPickup`), a weighted roll:
  * Each unlocked non-pistol weapon has weight `0.25 + 0.75·(1 − ammo/max)`. Winning it **refills** it with a fresh instance, upgrades applied.
  * Missing life has weight `(1 − life/max)·Σweapon_weights`. Winning it heals fully.

---

## 9. Maps (`assets/maps/*.json`)

### 9.1 Extraction rules (`tools/re/rooms.py`), mirroring `CWorld.InitThings`
* **Positions:**
  * A marker's position = its clip's registration point in room space ÷ 32.
  * Spawns, barrels, walls and pickups snap to `floor + 0.5`.
  * The player angle comes from the clip rotation.
* **Collision:** each `World_Init_CollisionSolid` instance (all are nested inside `Piece.*`) marks cells `[round(p), round(p + size))` as `Solid`, with `size` = the clip's `_width/_height`.
* **Player spawns:** `World_Init_Player1` is the P1 start. Every Player1 or Player2 marker joins the respawn / P2 / DM spawn list.

### 9.2 JSON schema
```
{ name, size_px:[w,h], size_cells:[W,H],
  solids:[[x0,y0,x1,y1]...],            // cell rects, half-open
  pieces:[{kind,x,y,m:[a,b,c,d]}...],   // px registration + 2x2 matrix
  player1_spawns/player2_spawns:[{cell:[x,y],angle}...],
  zombie_spawns/devil_spawns/barrels/walls/pickups:[[x,y]...] }
```

### 9.3 Room list

| # | Cells | Pieces | Z/D spawns | Barrels | Walls | Crates | # | Cells | Pieces | Z/D | Barrels | Walls | Crates |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 1 | 22×17 | 12 | 4/4 | 12 | 0 | 2 | 10 | 58×17 | 30 | 18/4 | 6 | 0 | 8 |
| 2 | 25×21 | 16 | 32/4 | 12 | 0 | 4 | 11 | 41×33 | 11 | 29/13 | 6 | 0 | 5 |
| 3 | 34×38 | 67 | 16/3 | 6 | 12 | 7 | 12 | 40×33 | 48 | 46/6 | 0 | 0 | 5 |
| 4 | 25×25 | 4 | 44/4 | 20 | 6 | 4 | 13 | 38×34 | 199 | 8/4 | 0 | 0 | 7 |
| 5 | 46×17 | 13 | 10/3 | 2 | 6 | 4 | 14 | 58×47 | 86 | 50/10 | 10 | 87 | 20 |
| 6 | 22×41 | 34 | 14/2 | 6 | 0 | 5 | 15 | 84×17 | 44 | 14/2 | 0 | 0 | 10 |
| 7 | 33×30 | 44 | 18/6 | 12 | 12 | 5 | 16 | 58×50 | 165 | 48/20 | 32 | 24 | 16 |
| 8 | 30×25 | 49 | 24/10 | 8 | 12 | 4 | 17 | 84×22 | 85 | 30/4 | 0 | 0 | 9 |
| 9 | 41×33 | 20 | 10/6 | 24 | 0 | 18 | 18 | 87×87 | 37 | 164/8 | 0 | 0 | 4 |

Room 1 was verified by ASCII render: the classic 22×17 arena with four doors and 12 barrels in two 2×3 blocks.

---

## 10. Audio (`CSound`)
* `decompiled/sounds/` holds 32 files: **26 named samples** (`539_…` to `564_…`, MP3), 5 numbered timeline sound streams (2.5–22 KB, not referenced by the game code, so unused here) and an empty placeholder `-1.wav`. `tools/convert_sfx.sh` turns the 26 named samples into `assets/sfx/<Name>.ogg`.
* Playback is non-positional; every "positional" call plays at (0,0).
* **Volume:** zombie hits 0.4, zombie hit 0.3, screams 0.7, grenade bounce 0.4, everything else 1.0.
* **Sample mapping:**
  * Zombie damage and death sounds reuse `Creature.Zombie.Ambience.1–4` **[quirk]**.
  * Player death uses `Creature.Player.Scream.1`.
  * Wall hits pick one of 3 at random.
  * The level click is `World.End.wav`.
* **Zombie ambience** (`CWorld.ProcessAmbience`). Each tick:

| On-screen zombies | Channels | Every N ticks | Volume |
|---|---|---|---|
| 1 | 1 | 150 | 30 |
| ≤ 2 | 1 | 150 | 40 |
| ≤ 4 | 2 | 150 | 60 |
| ≤ 8 | 3 | 60 | 80 |
| more | 3 | 1 | 100 |

  The ambience samples cycle 1→4.

---

## 11. Input (`CSaveData` defaults, `CInput`)

| Action | Player 1 | Player 2 |
|---|---|---|
| Move | ←↑→↓ | W A S D |
| Fire | `/` (single player also **Space**) | Space |
| Next / previous weapon | `.` / `,` | E / Q |
| Select weapon (single player only) | 1–9, 0 | — |
| Pause | P | P |

* Key edges are latched (`IsPressed` / `IsReleased` consume the edge).
* Weapon-select and cycle keys act on **release**.
* Changing weapon renews (clears) the fire key.

---

## 12. Implementation Decisions (approved)

**Rendering**
1. **Procedural visuals:**
   * Characters become blocky Boxhead-style figures: body, head and arms boxes, tinted per character style, with 8-direction facing and walk bob. They replace the XSI vector models.
   * Scenery is drawn from footprint + height as top / south face / shadow, in the original palette.
   * Effects are simple shapes: tracers, discs, smoke rings.
   * Decals are procedural blobs stamped into a persistent floor render-target, masked against scenery.
2. **Occlusion via y-sorting:** scenery boxes join the per-row y-sort (keyed by footprint south edge) instead of the separate floor/cover bitmaps. This gives the same visible result.

**Simulation**

3. **Determinism:**
   * A seeded PRNG replaces `Math.random` / `random()`.
   * Things are processed in **insertion order**. AS2 `for…in` enumerates newest-first, which is not reproducible bit-for-bit anyway.
   * The flow field BFS runs **to completion every tick**. The 2000 ms freshness window becomes "stamped this tick". This removes the wall-clock time slicing.
   * Grenade hold time is measured in ticks (`ticks / 25`).
4. **Bullet rays only hit ahead of the muzzle** (`t ≥ 0`) instead of the infinite-line test. That test can, rarely, stop a shot on a wall or zombie just behind the muzzle.
5. **Sim stepping:** fixed timestep at `25 × GameSpeed` Hz using an accumulator, with up to 4 catch-up steps per frame. The original allowed 1, so it slowed down on frame drops.

**Scope**

6. **Front-end:**
   * Minimal menus: mode, room, difficulty and options, plus a debrief screen. The pause screen lists every unlocked upgrade (weapons and weapon/object upgrades).
   * Dropped: intro animation, highscore submission, CMG tracking and context menu.
   * All 18 rooms are unlocked ("exclusive" lock removed).
7. **Unreachable content** (Devastator, Smart Bomb, D-Laser, homing missiles) is not implemented.

**Decisions taken with you**

8. **Controls (approved: recommendation).** Your brief says "WASD + Space / Arrows + M or /". The original has **P1 = arrows + `/`** and **P2 = WASD + Space**. Proposal:
   * Keep the original 2-player layout and add **M** as an extra P1 fire key.
   * In single player, accept both movement sets and Space / `/` / M for fire, as the original did with Space.
   * Number keys 1–0 select weapons in single player. In 2-player, players use the cycle keys (`,` `.` and Q E), matching the original.
9. **Audio (approved: recommendation).** The 26 extracted named samples are the original game's copyrighted assets. Options:
   * **(a)** Ship them, converted to OGG/WAV since macroquad cannot decode MP3, generated by a script into an **untracked** `assets/sfx/` (git-ignored, rebuilt from `assets/original/boxhead.swf`).
   * **(b)** Synthesise replacement SFX procedurally at startup.

   I recommend (a) with a procedural fallback when the files are absent.

**Added during implementation**

Found while building Phase 3; README.md lists them too.

10. **Placeable origin corrected.** Barrels, fake walls, claymores, charge packs and grenades start at the player's own cell. §3.4 was fixed accordingly.
11. **Muzzle offsets** come from the 16-direction *stand* pose of each gun (`src/sim/gun_offsets.rs`, generated from the model data), even while walking. The original used the current walk frame.
12. **Collision:** a zero-distance circle push-out is skipped. The original divided by zero, produced NaN, and killed the creature as `INVALIDPOSITION`.
13. **Front-end details:**
    * The debrief appears 1.5 s after the game ends (the original switched immediately).
    * The menu starts on room 1 (the original single-player default was room 9).
    * The HUD layout approximates the original clips: score panel top-centre, life bar and weapon/ammo at each player, messages rising from the bottom.
    * Camera tracking, shake and flash update once per simulation tick. The original drew once per tick, so this is equivalent.
14. **Zombie ambience** counts zombies within about ±10.5 × 8 cells of any player instead of those actually drawn, and assumes each ambience sample lasts 2 s.
15. **Audio loading** runs in a background coroutine so a browser waiting on `decodeAudioData` (or a user gesture) never blocks the menu.
16. **Render interpolation.** The simulation still runs at a fixed `25 × GameSpeed` Hz. Each rendered frame draws thing positions and the camera blended between the previous and the current tick, so motion is smooth on high-refresh displays; the camera is rounded to whole pixels afterwards. This adds one tick (40 ms) of display latency.
    * Things that just appeared, or moved more than 2 cells in one tick (respawn), are drawn at their current position.
    * Shake, flash, animation frames and the invulnerability blink stay per tick, exactly as in the original. Before this, every frame between two ticks was identical: the camera jumped about 5 px every 40 ms, which looked like flicker.
