//! Per-player key latches with `CInput` semantics.
//!
//! The front-end samples the keyboard and passes a [`RawKeys`] snapshot per
//! player into every simulation tick. Edges that happened between ticks are
//! carried by the `*_edge` fields so short taps are never lost, matching the
//! original, which updated keys from key events rather than polling.

/// One key as seen by the front-end since the previous tick.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RawKey {
    pub down: bool,
    pub pressed_edge: bool,
    pub released_edge: bool,
}

impl RawKey {
    pub fn held(down: bool) -> RawKey {
        RawKey { down, pressed_edge: false, released_edge: false }
    }

    pub fn tap() -> RawKey {
        RawKey { down: false, pressed_edge: true, released_edge: true }
    }
}

/// Raw input for one player for one tick.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RawKeys {
    pub left: RawKey,
    pub right: RawKey,
    pub up: RawKey,
    pub down: RawKey,
    pub fire: RawKey,
    pub next: RawKey,
    pub prev: RawKey,
    /// Number keys 0..9 (index = digit).
    pub select: [RawKey; 10],
}

/// `CInput` key object: `IsPressed` / `IsReleased` consume latched edges.
#[derive(Clone, Copy, Debug, Default)]
pub struct KeyLatch {
    pub down: bool,
    pressed: bool,
    released: bool,
    /// Tick of the latched press (`mTimePressed`).
    pub t_pressed: u64,
}

impl KeyLatch {
    /// `UpdateKey`, fed with the front-end's view of the key.
    pub fn feed(&mut self, k: RawKey, tick: u64) {
        let went_down = k.pressed_edge || (k.down && !self.down);
        if went_down && !self.pressed {
            self.pressed = true;
            self.t_pressed = tick;
        }
        let went_up = k.released_edge || (!k.down && self.down);
        if went_up && (self.down || k.pressed_edge) {
            self.released = true;
        }
        self.down = k.down;
    }

    pub fn is_down(&self) -> bool {
        self.down
    }

    pub fn is_pressed(&mut self) -> bool {
        std::mem::take(&mut self.pressed)
    }

    pub fn is_released(&mut self) -> bool {
        if self.released {
            self.released = false;
            self.pressed = false;
            true
        } else {
            false
        }
    }

    /// `Renew`: forget edges and treat the key as up, so a key that is still
    /// held produces a fresh press on the next update.
    pub fn renew(&mut self) {
        self.pressed = false;
        self.released = false;
        self.down = false;
    }
}

/// Latched controls of one player (`mControls`).
#[derive(Clone, Copy, Debug, Default)]
pub struct Controls {
    pub left: KeyLatch,
    pub right: KeyLatch,
    pub up: KeyLatch,
    pub down: KeyLatch,
    pub fire: KeyLatch,
    pub next: KeyLatch,
    pub prev: KeyLatch,
    pub select: [KeyLatch; 10],
}

impl Controls {
    pub fn feed(&mut self, r: &RawKeys, tick: u64) {
        self.left.feed(r.left, tick);
        self.right.feed(r.right, tick);
        self.up.feed(r.up, tick);
        self.down.feed(r.down, tick);
        self.fire.feed(r.fire, tick);
        self.next.feed(r.next, tick);
        self.prev.feed(r.prev, tick);
        for (l, k) in self.select.iter_mut().zip(r.select.iter()) {
            l.feed(*k, tick);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn press_is_latched_until_consumed() {
        let mut k = KeyLatch::default();
        k.feed(RawKey::held(true), 1);
        k.feed(RawKey::held(true), 2);
        assert!(k.is_pressed());
        assert!(!k.is_pressed());
        k.feed(RawKey::held(false), 3);
        assert!(k.is_released());
        assert!(!k.is_released());
    }

    #[test]
    fn tap_between_ticks_is_not_lost() {
        let mut k = KeyLatch::default();
        k.feed(RawKey::tap(), 5);
        assert!(!k.is_down());
        assert_eq!(k.t_pressed, 5);
        assert!(k.is_released());
    }

    #[test]
    fn renew_retriggers_a_held_key() {
        let mut k = KeyLatch::default();
        k.feed(RawKey::held(true), 1);
        assert!(k.is_pressed());
        k.renew();
        k.feed(RawKey::held(true), 2);
        assert!(k.is_pressed());
    }
}
