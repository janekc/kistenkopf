//! Sound effects. Samples converted from the original SWF are loaded from
//! `assets/sfx/` (native) or `sfx/` (web) when present (`tools/convert_sfx.sh`);
//! otherwise every effect is synthesised procedurally at start-up.

pub mod synth;

use std::collections::BTreeMap;

use macroquad::audio::{PlaySoundParams, Sound, load_sound, load_sound_from_bytes, play_sound, stop_sound};

use crate::sim::Sfx;

/// Every distinct effect the simulation can request.
pub const ALL_SFX: [Sfx; 26] = [
    Sfx::PistolFire,
    Sfx::UziFire,
    Sfx::ShotgunFire,
    Sfx::RocketFire,
    Sfx::RailgunFire,
    Sfx::GrenadeBounce,
    Sfx::HitWall(0),
    Sfx::HitWall(1),
    Sfx::HitWall(2),
    Sfx::Explosion,
    Sfx::BarrelPlace,
    Sfx::MinePlace,
    Sfx::MineDetonate,
    Sfx::Pickup,
    Sfx::ZombieHurt(0),
    Sfx::ZombieHurt(1),
    Sfx::ZombieHurt(2),
    Sfx::ZombieHurt(3),
    Sfx::ZombieAmbience(0),
    Sfx::ZombieAmbience(1),
    Sfx::ZombieAmbience(2),
    Sfx::ZombieAmbience(3),
    Sfx::PlayerScream,
    Sfx::HitFloor,
    Sfx::LevelUp,
    Sfx::Click,
];

/// Linkage name of the original sample (`CSound.RegisterSound`).
pub fn sample_name(s: Sfx) -> String {
    match s {
        Sfx::PistolFire => "Weapon.Pistol.Fire".into(),
        Sfx::UziFire => "Weapon.UZI.Fire".into(),
        Sfx::ShotgunFire => "Weapon.ShotGun.Fire".into(),
        Sfx::RocketFire => "Weapon.Rocket.Fire".into(),
        Sfx::RailgunFire => "Weapon.Railgun.Fire".into(),
        Sfx::GrenadeBounce => "Shot.Grenade.Bounce".into(),
        Sfx::HitWall(n) => format!("Shot.HitWall.{}", n % 3 + 1),
        Sfx::Explosion => "Effect.Explosion".into(),
        Sfx::BarrelPlace => "Object.Barrel.Place".into(),
        Sfx::MinePlace => "Weapon.Mine.Place".into(),
        Sfx::MineDetonate => "Object.Mine.Detonate".into(),
        Sfx::Pickup => "Object.Pickup".into(),
        // The original plays the ambience samples for zombie hits.
        Sfx::ZombieHurt(n) | Sfx::ZombieAmbience(n) => format!("Creature.Zombie.Ambience.{}", n % 4 + 1),
        Sfx::PlayerScream => "Creature.Player.Scream.1".into(),
        Sfx::HitFloor => "Creature.HitFloor".into(),
        Sfx::LevelUp => "World.End".into(),
        Sfx::Click => "CLICK".into(),
    }
}

/// `RegisterSound` volume levels.
fn volume(s: Sfx) -> f32 {
    match s {
        Sfx::ZombieHurt(_) | Sfx::ZombieAmbience(_) | Sfx::GrenadeBounce => 0.4,
        Sfx::PlayerScream => 0.7,
        _ => 1.0,
    }
}

#[cfg(target_arch = "wasm32")]
const SFX_DIR: &str = "sfx";
#[cfg(not(target_arch = "wasm32"))]
const SFX_DIR: &str = "assets/sfx";

pub struct Audio {
    sounds: BTreeMap<Sfx, Sound>,
    pub original_samples: bool,
    pub muted: bool,
    ambience_ticker: u64,
    ambience_index: u8,
    /// Remaining ticks of each ambience sample currently playing.
    ambience_playing: Vec<(u8, u32)>,
}

impl Audio {
    /// An audio set with no sounds loaded yet (plays nothing).
    pub fn silent() -> Audio {
        Audio {
            sounds: BTreeMap::new(),
            original_samples: false,
            muted: false,
            ambience_ticker: 0,
            ambience_index: 0,
            ambience_playing: Vec::new(),
        }
    }

    pub async fn load() -> Audio {
        let mut sounds = BTreeMap::new();
        let mut original = 0;
        for s in ALL_SFX {
            let path = format!("{SFX_DIR}/{}.ogg", sample_name(s));
            let snd = match load_sound(&path).await {
                Ok(snd) => {
                    original += 1;
                    snd
                }
                Err(_) => match load_sound_from_bytes(&synth::wav(s)).await {
                    Ok(snd) => snd,
                    Err(_) => continue,
                },
            };
            sounds.insert(s, snd);
        }
        Audio {
            sounds,
            original_samples: original == ALL_SFX.len(),
            muted: false,
            ambience_ticker: 0,
            ambience_index: 0,
            ambience_playing: Vec::new(),
        }
    }

    pub fn play(&self, s: Sfx) {
        self.play_vol(s, 1.0);
    }

    fn play_vol(&self, s: Sfx, v: f32) {
        if self.muted {
            return;
        }
        if let Some(snd) = self.sounds.get(&s) {
            play_sound(snd, PlaySoundParams { looped: false, volume: volume(s) * v });
        }
    }

    /// `CWorld.ProcessAmbience`, run once per tick with the number of
    /// zombies drawn on screen.
    pub fn on_tick(&mut self, zombies_on_screen: usize) {
        self.ambience_ticker += 1;
        for p in &mut self.ambience_playing {
            p.1 = p.1.saturating_sub(1);
        }
        self.ambience_playing.retain(|p| p.1 > 0);
        let (channels, every, vol) = match zombies_on_screen {
            0 => {
                for (i, _) in self.ambience_playing.drain(..) {
                    if let Some(s) = self.sounds.get(&Sfx::ZombieAmbience(i)) {
                        stop_sound(s);
                    }
                }
                return;
            }
            1 => (1, 150, 0.3),
            2 => (1, 150, 0.4),
            3..=4 => (2, 150, 0.6),
            5..=8 => (3, 60, 0.8),
            _ => (3, 1, 1.0),
        };
        if self.ambience_ticker.is_multiple_of(every) && self.ambience_playing.len() < channels {
            let i = self.ambience_index;
            self.ambience_index = (i + 1) % 4;
            self.ambience_playing.push((i, 50));
            self.play_vol(Sfx::ZombieAmbience(i), vol);
        }
    }
}
