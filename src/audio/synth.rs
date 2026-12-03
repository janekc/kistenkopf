//! Tiny procedural sound synthesiser: used when the converted original
//! samples are not available. Produces 16-bit mono WAV files in memory.

use std::f32::consts::TAU;

use crate::sim::Sfx;

const RATE: u32 = 22_050;

/// Deterministic white noise.
struct Noise(u32);

impl Noise {
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 as f32 / u32::MAX as f32) * 2.0 - 1.0
    }
}

/// Generate `secs` seconds by calling `f(t, i)` per sample.
fn render(secs: f32, mut f: impl FnMut(f32, usize) -> f32) -> Vec<f32> {
    let n = (secs * RATE as f32) as usize;
    (0..n).map(|i| f(i as f32 / RATE as f32, i).clamp(-1.0, 1.0)).collect()
}

/// Noise burst through a one-pole low-pass, exponential decay.
fn burst(secs: f32, decay: f32, cutoff: f32, seed: u32, gain: f32) -> Vec<f32> {
    let mut n = Noise(seed | 1);
    let mut lp = 0.0f32;
    let a = (cutoff / RATE as f32).clamp(0.001, 1.0);
    render(secs, |t, _| {
        lp += (n.next() - lp) * a;
        lp * (-t * decay).exp() * gain
    })
}

fn tone(secs: f32, f0: f32, f1: f32, decay: f32, gain: f32) -> Vec<f32> {
    let mut phase = 0.0f32;
    render(secs, |t, _| {
        let f = f0 + (f1 - f0) * (t / secs);
        phase += f / RATE as f32;
        (phase * TAU).sin() * (-t * decay).exp() * gain
    })
}

fn mix(a: Vec<f32>, b: Vec<f32>) -> Vec<f32> {
    let n = a.len().max(b.len());
    (0..n).map(|i| a.get(i).copied().unwrap_or(0.0) + b.get(i).copied().unwrap_or(0.0)).collect()
}

fn growl(secs: f32, f: f32, seed: u32) -> Vec<f32> {
    let mut n = Noise(seed | 1);
    let mut phase = 0.0f32;
    render(secs, |t, _| {
        let vib = 1.0 + (t * 7.0).sin() * 0.08;
        phase += f * vib / RATE as f32;
        let saw = (phase.fract() * 2.0 - 1.0) * 0.5;
        let env = (t * 8.0).min(1.0) * (1.0 - t / secs);
        (saw + n.next() * 0.15) * env * 0.6
    })
}

/// Samples for one effect.
fn samples(s: Sfx) -> Vec<f32> {
    match s {
        Sfx::PistolFire => mix(burst(0.18, 28.0, 6000.0, 11, 0.9), tone(0.08, 180.0, 90.0, 40.0, 0.5)),
        Sfx::UziFire => burst(0.1, 45.0, 7000.0, 12, 0.8),
        Sfx::ShotgunFire => mix(burst(0.35, 12.0, 3500.0, 13, 1.0), tone(0.15, 120.0, 50.0, 18.0, 0.6)),
        Sfx::RocketFire => mix(burst(0.6, 5.0, 1500.0, 14, 0.8), tone(0.4, 300.0, 120.0, 6.0, 0.3)),
        Sfx::RailgunFire => mix(tone(0.45, 400.0, 2400.0, 5.0, 0.4), burst(0.2, 20.0, 9000.0, 15, 0.4)),
        Sfx::GrenadeBounce => tone(0.08, 900.0, 600.0, 50.0, 0.5),
        Sfx::HitWall(n) => burst(0.06, 70.0, 8000.0, 20 + n as u32, 0.5),
        Sfx::Explosion => mix(burst(1.2, 3.5, 700.0, 16, 1.0), tone(0.8, 70.0, 30.0, 4.0, 0.7)),
        Sfx::BarrelPlace => tone(0.15, 140.0, 80.0, 25.0, 0.8),
        Sfx::MinePlace => mix(tone(0.07, 1200.0, 1200.0, 40.0, 0.4), tone(0.12, 200.0, 150.0, 30.0, 0.5)),
        Sfx::MineDetonate => {
            let a = tone(0.12, 1500.0, 1500.0, 10.0, 0.5);
            let mut b = vec![0.0; (0.18 * RATE as f32) as usize];
            b.extend(tone(0.12, 1500.0, 1500.0, 10.0, 0.5));
            mix(a, b)
        }
        Sfx::Pickup => {
            let mut a = tone(0.09, 660.0, 660.0, 8.0, 0.5);
            a.extend(tone(0.14, 990.0, 990.0, 10.0, 0.5));
            a
        }
        Sfx::ZombieHurt(n) | Sfx::ZombieAmbience(n) => growl(0.7 + n as f32 * 0.1, 70.0 + n as f32 * 9.0, 30 + n as u32),
        Sfx::PlayerScream => mix(tone(0.8, 700.0, 260.0, 2.5, 0.5), burst(0.8, 3.0, 2500.0, 40, 0.15)),
        Sfx::HitFloor => burst(0.2, 18.0, 500.0, 41, 0.9),
        Sfx::LevelUp => {
            let mut a = Vec::new();
            for f in [523.0, 659.0, 784.0, 1046.0] {
                a.extend(tone(0.1, f, f, 6.0, 0.4));
            }
            a
        }
        Sfx::Click => tone(0.03, 1800.0, 1800.0, 60.0, 0.4),
    }
}

/// A complete WAV file for an effect.
pub fn wav(s: Sfx) -> Vec<u8> {
    let data: Vec<i16> = samples(s).iter().map(|v| (v * 32_000.0) as i16).collect();
    let bytes = data.len() as u32 * 2;
    let mut out = Vec::with_capacity(44 + bytes as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + bytes).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&1u16.to_le_bytes()); // mono
    out.extend_from_slice(&RATE.to_le_bytes());
    out.extend_from_slice(&(RATE * 2).to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&bytes.to_le_bytes());
    for v in data {
        out.extend_from_slice(&v.to_le_bytes());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::ALL_SFX;

    #[test]
    fn every_effect_synthesises_a_valid_wav() {
        for s in ALL_SFX {
            let w = wav(s);
            assert_eq!(&w[0..4], b"RIFF");
            assert_eq!(&w[8..12], b"WAVE");
            assert!(w.len() > 44 + 200, "{s:?} too short");
            let size = u32::from_le_bytes([w[40], w[41], w[42], w[43]]) as usize;
            assert_eq!(size + 44, w.len());
        }
    }
}
