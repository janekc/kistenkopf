//! Vector and angle helpers mirroring `CThing_Position` and `CThing_Angle`.
//!
//! All positions are in cells (1 cell = 32 px). `y` grows downwards, angles are
//! radians measured clockwise from east (screen convention), and `z` is height.

use std::f64::consts::PI;
use std::ops::{Add, AddAssign, Mul, Sub};

pub const TAU: f64 = PI * 2.0;
/// `CMap_Cell.mCellSize`.
pub const CELL_PX: f64 = 32.0;
/// `CThing_Position.mPFactor = -Math.sin(mTilt)` with `mTilt = 45` taken as
/// radians (the shipped behaviour): `-sin(45)`.
pub const P_FACTOR: f64 = -0.850_903_524_534_118_4;

/// ActionScript `Math.round`: rounds halves towards +infinity.
pub fn js_round(v: f64) -> f64 {
    (v + 0.5).floor()
}

/// `scidd.Math.CMath.Range`.
pub fn clamp(v: f64, lo: f64, hi: f64) -> f64 {
    if v > hi {
        hi
    } else if v < lo {
        lo
    } else {
        v
    }
}

/// `scidd.Math.CMath.Sign`.
pub fn sign(v: f64) -> f64 {
    if v > 0.0 {
        1.0
    } else if v < 0.0 {
        -1.0
    } else {
        0.0
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct V3 {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl V3 {
    pub const ZERO: V3 = V3 { x: 0.0, y: 0.0, z: 0.0 };

    pub const fn new(x: f64, y: f64, z: f64) -> V3 {
        V3 { x, y, z }
    }

    pub fn length(self) -> f64 {
        (self.x * self.x + self.y * self.y + self.z * self.z).sqrt()
    }

    pub fn length2d(self) -> f64 {
        (self.x * self.x + self.y * self.y).sqrt()
    }

    pub fn is_zero(self) -> bool {
        self.x == 0.0 && self.y == 0.0 && self.z == 0.0
    }

    /// `CThing_Position.Normalize`: scale to `len`; a zero vector is left untouched.
    pub fn normalize(self, len: f64) -> V3 {
        if self.is_zero() {
            self
        } else {
            self * (len / self.length())
        }
    }

    /// `Normalize2D`: scales x/y only.
    pub fn normalize2d(self, len: f64) -> V3 {
        if self.x == 0.0 && self.y == 0.0 {
            self
        } else {
            let s = len / self.length2d();
            V3::new(self.x * s, self.y * s, self.z)
        }
    }

    pub fn dist(self, o: V3) -> f64 {
        (self - o).length()
    }

    pub fn dist_sqr(self, o: V3) -> f64 {
        let d = self - o;
        d.x * d.x + d.y * d.y + d.z * d.z
    }

    pub fn dist2d(self, o: V3) -> f64 {
        (self.x - o.x).hypot(self.y - o.y)
    }

    pub fn dist2d_sqr(self, o: V3) -> f64 {
        let dx = self.x - o.x;
        let dy = self.y - o.y;
        dx * dx + dy * dy
    }

    /// `mCellCentre`: centre of the containing cell, z preserved.
    pub fn cell_centre(self) -> V3 {
        V3::new(self.x.floor() + 0.5, self.y.floor() + 0.5, self.z)
    }

    /// `toAngleZ`.
    pub fn angle_z(self) -> f64 {
        self.y.atan2(self.x)
    }

    /// `AngleToPosition`: angle from self towards `p`, in `[0, 2π)`.
    pub fn angle_to(self, p: V3) -> f64 {
        let a = (p.y - self.y).atan2(p.x - self.x);
        if a >= 0.0 { a } else { a + TAU }
    }

    /// `RotateZ`.
    pub fn rotate_z(self, r: f64) -> V3 {
        let (s, c) = r.sin_cos();
        V3::new(self.x * c - self.y * s, self.y * c + self.x * s, self.z)
    }

    pub fn is_nan(self) -> bool {
        self.x.is_nan() || self.y.is_nan() || self.z.is_nan()
    }
}

impl Add for V3 {
    type Output = V3;
    fn add(self, o: V3) -> V3 {
        V3::new(self.x + o.x, self.y + o.y, self.z + o.z)
    }
}

impl AddAssign for V3 {
    fn add_assign(&mut self, o: V3) {
        *self = *self + o;
    }
}

impl Sub for V3 {
    type Output = V3;
    fn sub(self, o: V3) -> V3 {
        V3::new(self.x - o.x, self.y - o.y, self.z - o.z)
    }
}

impl Mul<f64> for V3 {
    type Output = V3;
    fn mul(self, s: f64) -> V3 {
        V3::new(self.x * s, self.y * s, self.z * s)
    }
}

/// The eight compass directions, index = `CThing_Angle.mDirection_*`.
pub const DIR_DELTAS: [(i32, i32); 8] = [(1, 0), (1, 1), (0, 1), (-1, 1), (-1, 0), (-1, -1), (0, -1), (1, -1)];

/// `CThing_Angle.Correct`: wrap into `[0, 2π)`.
pub fn wrap_angle(a: f64) -> f64 {
    let r = (a + TAU * 100.0) % TAU;
    if r < 0.0 { r + TAU } else { r }
}

/// `mDirection` getter.
pub fn direction_of(a: f64) -> i32 {
    (js_round(a / (TAU / 8.0)) as i64 & 7) as i32
}

/// `mDirection` setter.
pub fn angle_of_direction(d: i32) -> f64 {
    (d & 7) as f64 * PI * 0.25
}

/// `mDirectionDelta` as a vector.
pub fn direction_delta(d: i32) -> V3 {
    let (x, y) = DIR_DELTAS[(d & 7) as usize];
    V3::new(x as f64, y as f64, 0.0)
}

/// `mDelta` getter: unit vector of the angle.
pub fn angle_delta(a: f64) -> V3 {
    V3::new(a.cos(), a.sin(), 0.0)
}

/// `TurnAngle`: +1 / -1 (shortest way) or 0 when equal.
pub fn turn_sign(cur: f64, target: f64) -> f64 {
    if target == cur {
        return 0.0;
    }
    let s = if (target - cur).abs() <= PI { 1.0 } else { -1.0 };
    if target <= cur { -s } else { s }
}

/// `AngleDifference`: signed difference wrapped into `[-π, π]`.
pub fn angle_difference(cur: f64, target: f64) -> f64 {
    let d = target - cur;
    if d < -PI {
        d + TAU
    } else if d > PI {
        d - TAU
    } else {
        d
    }
}

/// `mAngle256`.
pub fn angle256(a: f64) -> i32 {
    ((a * 256.0 / TAU) as i64 & 0xFF) as i32
}

/// Index into an `n`-direction pre-rendered sprite set (`mLookup256[n][a256]`).
pub fn sprite_direction(a: f64, n: i32) -> i32 {
    let a256 = angle256(a) as f64;
    (js_round(a256 / (256.0 / n as f64)) as i32) % n
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn p_factor_matches_original_formula() {
        assert_eq!(P_FACTOR, -(45.0f64).sin());
    }

    #[test]
    fn directions_round_trip() {
        for d in 0..8 {
            assert_eq!(direction_of(angle_of_direction(d)), d);
        }
        assert_eq!(direction_of(TAU - 0.01), 0);
        assert_eq!(direction_of(0.3), 0);
        assert_eq!(direction_of(0.5), 1);
    }

    #[test]
    fn turn_sign_takes_shortest_way() {
        assert_eq!(turn_sign(0.1, 0.5), 1.0);
        assert_eq!(turn_sign(0.1, TAU - 0.1), -1.0);
        assert_eq!(turn_sign(1.0, 1.0), 0.0);
        assert!((angle_difference(0.1, TAU - 0.1) + 0.2).abs() < 1e-12);
    }

    #[test]
    fn js_round_rounds_half_up() {
        assert_eq!(js_round(2.5), 3.0);
        assert_eq!(js_round(-2.5), -2.0);
        assert_eq!(js_round(-2.6), -3.0);
    }
}
