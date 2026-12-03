//! Keyboard bindings for one or two local players.
//!
//! * Single player: arrows **or** WASD to move; Space, `/` or M to fire;
//!   `.`/E next weapon, `,`/Q previous; number keys 1–0 select directly.
//! * Two players: P1 = arrows + `/` or M (cycle `,` `.`),
//!   P2 = WASD + Space (cycle Q E), matching the original defaults.

use macroquad::prelude::*;

use crate::sim::Mode;
use crate::sim::input::{RawKey, RawKeys};

struct Binding {
    left: &'static [KeyCode],
    right: &'static [KeyCode],
    up: &'static [KeyCode],
    down: &'static [KeyCode],
    fire: &'static [KeyCode],
    next: &'static [KeyCode],
    prev: &'static [KeyCode],
    digits: bool,
}

const DIGITS: [KeyCode; 10] = [
    KeyCode::Key0,
    KeyCode::Key1,
    KeyCode::Key2,
    KeyCode::Key3,
    KeyCode::Key4,
    KeyCode::Key5,
    KeyCode::Key6,
    KeyCode::Key7,
    KeyCode::Key8,
    KeyCode::Key9,
];

fn bindings(mode: Mode) -> [Binding; 2] {
    use KeyCode::*;
    let none: &'static [KeyCode] = &[];
    let empty = Binding { left: none, right: none, up: none, down: none, fire: none, next: none, prev: none, digits: false };
    if mode == Mode::Single {
        [
            Binding {
                left: &[Left, A],
                right: &[Right, D],
                up: &[Up, W],
                down: &[Down, S],
                fire: &[Space, Slash, M],
                next: &[Period, E],
                prev: &[Comma, Q],
                digits: true,
            },
            empty,
        ]
    } else {
        [
            Binding { left: &[Left], right: &[Right], up: &[Up], down: &[Down], fire: &[Slash, M], next: &[Period], prev: &[Comma], digits: false },
            Binding { left: &[A], right: &[D], up: &[W], down: &[S], fire: &[Space], next: &[E], prev: &[Q], digits: false },
        ]
    }
}

fn sample(keys: &[KeyCode]) -> RawKey {
    RawKey {
        down: keys.iter().any(|&k| is_key_down(k)),
        pressed_edge: keys.iter().any(|&k| is_key_pressed(k)),
        released_edge: keys.iter().any(|&k| is_key_released(k)),
    }
}

fn merge(acc: &mut RawKey, k: RawKey) {
    acc.down = k.down;
    acc.pressed_edge |= k.pressed_edge;
    acc.released_edge |= k.released_edge;
}

/// Collects key edges every frame until a simulation tick consumes them.
#[derive(Default)]
pub struct InputCollector {
    pending: [RawKeys; 2],
}

impl InputCollector {
    /// Call once per rendered frame.
    pub fn poll(&mut self, mode: Mode) {
        for (p, b) in self.pending.iter_mut().zip(bindings(mode).iter()) {
            merge(&mut p.left, sample(b.left));
            merge(&mut p.right, sample(b.right));
            merge(&mut p.up, sample(b.up));
            merge(&mut p.down, sample(b.down));
            merge(&mut p.fire, sample(b.fire));
            merge(&mut p.next, sample(b.next));
            merge(&mut p.prev, sample(b.prev));
            if b.digits {
                for (i, k) in DIGITS.iter().enumerate() {
                    merge(&mut p.select[i], sample(std::slice::from_ref(k)));
                }
            }
        }
    }

    /// Input for one simulation tick; edges are consumed.
    pub fn take(&mut self) -> [RawKeys; 2] {
        let out = self.pending;
        for p in &mut self.pending {
            let clear = |k: &mut RawKey| {
                k.pressed_edge = false;
                k.released_edge = false;
            };
            for k in [&mut p.left, &mut p.right, &mut p.up, &mut p.down, &mut p.fire, &mut p.next, &mut p.prev] {
                clear(k);
            }
            for k in &mut p.select {
                clear(k);
            }
        }
        out
    }

    /// Drop everything (e.g. when un-pausing).
    pub fn reset(&mut self) {
        self.pending = Default::default();
    }
}
