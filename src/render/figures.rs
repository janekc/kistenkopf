//! Procedural Boxhead-style figures, objects and effects.
//!
//! Everything is drawn from primitives (no sprites). Coordinates are room
//! pixels; `(x, y)` is the point on the floor below the thing.

use macroquad::prelude::*;

use crate::sim::math::P_FACTOR;
use crate::sim::thing::{AnimId, CreatureKind, FxKind, St};
use crate::sim::weapon::WeaponKind;

/// Screen pixels per cell of height.
pub const HEIGHT_PX: f32 = (-P_FACTOR * 32.0) as f32;

pub fn rgb(hex: u32) -> Color {
    Color::from_rgba((hex >> 16) as u8, (hex >> 8) as u8, hex as u8, 255)
}

pub fn with_alpha(c: Color, a: f32) -> Color {
    Color { a: c.a * a, ..c }
}

fn lerp_color(a: Color, b: Color, t: f32) -> Color {
    Color::new(a.r + (b.r - a.r) * t, a.g + (b.g - a.g) * t, a.b + (b.b - a.b) * t, a.a)
}

fn shade(c: Color, f: f32) -> Color {
    Color::new(c.r * f, c.g * f, c.b * f, c.a)
}

/// Colour scheme of a character model (`CDrawPrimitive_XSI_StyleSheet.SS_*`).
#[derive(Clone, Copy, Debug)]
pub struct Style {
    pub skin: Color,
    pub hair: Color,
    pub shirt: Color,
    pub pants: Color,
    pub bare_chest: bool,
    pub horns: bool,
    pub scale: f32,
}

/// Player character styles in `CSaveData` order: SWAT, Bond, GI-Joe, Bambo.
pub const CHARACTER_NAMES: [&str; 4] = ["SWAT", "Bond", "GI-Joe", "Bambo"];

pub fn player_style(index: u8) -> Style {
    let skin = rgb(0xE2A877);
    match index % 4 {
        0 => Style { skin, hair: rgb(0x1E2A3C), shirt: rgb(0x2B3A55), pants: rgb(0x1E2A3C), bare_chest: false, horns: false, scale: 1.0 },
        1 => Style { skin, hair: rgb(0x3B2A1A), shirt: rgb(0x1C1C1C), pants: rgb(0x151515), bare_chest: false, horns: false, scale: 1.0 },
        2 => Style { skin, hair: rgb(0x4B5A2B), shirt: rgb(0x5C6B32), pants: rgb(0x46532A), bare_chest: false, horns: false, scale: 1.0 },
        _ => Style { skin, hair: rgb(0xC8201E), shirt: skin, pants: rgb(0x4E5A2C), bare_chest: true, horns: false, scale: 1.0 },
    }
}

pub fn zombie_style() -> Style {
    Style {
        skin: rgb(0x9DB089),
        hair: rgb(0x232323),
        shirt: rgb(0xB0C4DE),
        pants: rgb(0x4A5A70),
        bare_chest: false,
        horns: false,
        scale: 1.0,
    }
}

pub fn devil_style() -> Style {
    Style {
        skin: rgb(0xB3241C),
        hair: rgb(0x4A0806),
        shirt: rgb(0x8C1A14),
        pants: rgb(0x4A0806),
        bare_chest: false,
        horns: true,
        scale: 0.42 / 0.35,
    }
}

/// Everything needed to draw one creature.
pub struct CreatureView {
    pub kind: CreatureKind,
    pub x: f32,
    pub y: f32,
    pub angle: f32,
    pub state: St,
    pub anim: AnimId,
    pub frame: f32,
    pub alpha: f32,
    pub weapon: Option<WeaponKind>,
    /// Muzzle point on screen, for drawing the gun.
    pub muzzle: Option<Vec2>,
}

fn rect(x: f32, y: f32, w: f32, h: f32, c: Color) {
    draw_rectangle(x, y, w, h, c);
}

pub fn draw_shadow(x: f32, y: f32, w: f32, a: f32) {
    draw_ellipse(x, y, w, w * 0.42, 0.0, Color::new(0.0, 0.0, 0.0, 0.22 * a));
}

/// Draw a creature standing at `(x, y)`.
pub fn draw_creature(v: &CreatureView, style: &Style) {
    let a = v.alpha;
    let s = style.scale;
    let hit = matches!(v.state, St::BulletHit | St::ExplosionHit | St::ZombieHit);
    let flash = |c: Color| with_alpha(if hit { lerp_color(c, WHITE, 0.45) } else { c }, a);
    match v.anim {
        AnimId::Dead => return draw_corpse(v, style),
        AnimId::Dying => {
            // Topple over during the 5-frame dying animation.
            let t = (v.frame / 5.0).clamp(0.0, 1.0);
            if t > 0.6 {
                return draw_corpse(v, style);
            }
        }
        _ => {}
    }
    let (fx, fy) = (v.angle.cos(), v.angle.sin());
    let walking = matches!(v.anim, AnimId::Walk | AnimId::GunWalk(_));
    let phase = v.frame / 5.0 * std::f32::consts::TAU;
    let bob = if walking { phase.sin().abs() * 1.5 * s } else { 0.0 };
    let (x, y) = (v.x, v.y);

    draw_shadow(x, y, 12.0 * s, a);

    // Legs.
    let stride = if walking { phase.sin() * 2.5 * s } else { 0.0 };
    let leg_h = 11.0 * s;
    let leg_w = 5.0 * s;
    let pants = flash(style.pants);
    rect(x - 6.0 * s, y - leg_h - stride.max(0.0), leg_w, leg_h, pants);
    rect(x + 1.0 * s, y - leg_h + stride.min(0.0), leg_w, leg_h, shade(pants, 0.85));

    let torso_h = 14.0 * s;
    let torso_w = 16.0 * s;
    let torso_top = y - leg_h - torso_h - bob;
    let head = 14.0 * s;
    let head_top = torso_top - head + 1.0 * s;
    let shoulder = vec2(x + fx * 5.0 * s, torso_top + 4.0 * s);

    let back = fy < -0.3;
    let arms = |front: bool| {
        if front == back {
            return;
        }
        draw_arms(v, style, shoulder, fx, fy, a, hit);
    };
    arms(false);

    // Torso: lit top half, darker lower half (or bare chest + pants).
    let shirt = flash(style.shirt);
    rect(x - torso_w / 2.0, torso_top, torso_w, torso_h, shirt);
    rect(x - torso_w / 2.0, torso_top + torso_h * 0.6, torso_w, torso_h * 0.4, shade(if style.bare_chest { pants } else { shirt }, 0.8));
    draw_rectangle_lines(x - torso_w / 2.0, torso_top, torso_w, torso_h, 1.0, with_alpha(BLACK, 0.35 * a));

    // Head (a big Boxhead cube) with hair/helmet band and eyes towards the facing.
    let skin = flash(style.skin);
    rect(x - head / 2.0, head_top, head, head, skin);
    let hair = flash(style.hair);
    let band = if back { head * 0.75 } else { head * 0.32 };
    rect(x - head / 2.0, head_top, head, band, hair);
    if style.horns {
        let c = with_alpha(rgb(0x2A0402), a);
        draw_triangle(vec2(x - head / 2.0, head_top + 2.0), vec2(x - head / 2.0 + 4.0 * s, head_top), vec2(x - head / 2.0 - 2.0 * s, head_top - 6.0 * s), c);
        draw_triangle(vec2(x + head / 2.0, head_top + 2.0), vec2(x + head / 2.0 - 4.0 * s, head_top), vec2(x + head / 2.0 + 2.0 * s, head_top - 6.0 * s), c);
    }
    draw_rectangle_lines(x - head / 2.0, head_top, head, head, 1.0, with_alpha(BLACK, 0.4 * a));
    if !back {
        let eye = with_alpha(if style.horns { rgb(0xFFD000) } else { rgb(0x111111) }, a);
        let ey = head_top + head * 0.5;
        let es = 2.0 * s;
        let shift = fx * 3.5 * s;
        if fx.abs() < 0.8 {
            rect(x - 4.0 * s + shift, ey, es, es, eye);
            rect(x + 2.0 * s + shift, ey, es, es, eye);
        } else {
            rect(x + fx.signum() * 3.0 * s - es / 2.0 + shift * 0.3, ey, es, es, eye);
        }
    }
    arms(true);
}

fn draw_arms(v: &CreatureView, style: &Style, shoulder: Vec2, fx: f32, fy: f32, a: f32, hit: bool) {
    let s = style.scale;
    let arm_col = with_alpha(if hit { lerp_color(style.skin, WHITE, 0.45) } else { style.skin }, a);
    let sleeve = with_alpha(if style.bare_chest { style.skin } else { style.shirt }, a);
    let forward = vec2(fx, fy * 0.85);
    match v.kind {
        CreatureKind::Player => {
            // Gun from the shoulder to the muzzle point of the model.
            if let (Some(m), Some(w)) = (v.muzzle, v.weapon) {
                let (thick, col) = match w {
                    WeaponKind::Pistol => (3.0, rgb(0x2A2A2A)),
                    WeaponKind::Uzi => (4.0, rgb(0x303030)),
                    WeaponKind::Shotgun => (3.5, rgb(0x5A3A1A)),
                    WeaponKind::Rocket => (6.0, rgb(0x3F4A2A)),
                    _ => (5.0, rgb(0x6A8A9A)),
                };
                draw_line(shoulder.x, shoulder.y, m.x, m.y, 3.5 * s, sleeve);
                let grip = shoulder + (m - shoulder) * 0.45;
                draw_line(grip.x, grip.y, m.x, m.y, thick * s, with_alpha(col, a));
                draw_circle(grip.x, grip.y, 2.2 * s, arm_col);
            } else {
                // Holding a placeable: arms carrying it in front.
                let hand = shoulder + forward * 8.0 * s;
                draw_line(shoulder.x, shoulder.y, hand.x, hand.y, 3.5 * s, sleeve);
                draw_circle(hand.x, hand.y, 2.5 * s, arm_col);
            }
        }
        CreatureKind::Zombie | CreatureKind::Devil => {
            let reach = if v.anim == AnimId::Attack { 9.0 + (v.frame / 4.0) * 7.0 } else { 9.0 };
            let side = vec2(-fy, fx * 0.85) * 5.0 * s;
            for off in [side, -side] {
                let st = shoulder + off * 0.6;
                let hand = st + forward * reach * s;
                draw_line(st.x, st.y, hand.x, hand.y, 3.5 * s, sleeve);
                draw_circle(hand.x, hand.y, 2.4 * s, arm_col);
            }
            if v.kind == CreatureKind::Devil && v.anim == AnimId::Attack {
                let p = shoulder + forward * (reach + 2.0) * s;
                draw_circle(p.x, p.y, (3.0 + v.frame * 1.5) * s, with_alpha(rgb(0xFF8A00), 0.7 * a));
            }
        }
    }
}

/// A body lying on the floor (dying end / dead state).
fn draw_corpse(v: &CreatureView, style: &Style) {
    let s = style.scale;
    let a = v.alpha;
    let dir = if v.angle.cos() >= 0.0 { -1.0 } else { 1.0 };
    let (x, y) = (v.x, v.y - 4.0 * s);
    draw_shadow(v.x, v.y, 16.0 * s, a);
    rect(x - 14.0 * s, y - 5.0 * s, 20.0 * s, 10.0 * s, with_alpha(shade(style.shirt, 0.8), a));
    rect(x + dir * 10.0 * s - 6.0 * s, y - 6.0 * s, 12.0 * s, 12.0 * s, with_alpha(shade(style.skin, 0.85), a));
    rect(x - dir * 14.0 * s - 5.0 * s, y - 3.0 * s, 10.0 * s, 7.0 * s, with_alpha(style.pants, a));
}

// ----- objects --------------------------------------------------------------

/// Extruded box: footprint `(x0, y0, x1, y1)` lifted by `h` pixels.
pub fn draw_box(x0: f32, y0: f32, x1: f32, y1: f32, h: f32, top: Color, front: Color, a: f32) {
    let w = x1 - x0;
    let fh = y1 - y0;
    rect(x0, y0 - h, w, fh, with_alpha(top, a));
    rect(x0, y1 - h, w, h, with_alpha(front, a));
    let edge = with_alpha(rgb(0x5A5A5A), 0.8 * a);
    draw_rectangle_lines(x0, y0 - h, w, fh + h, 1.0, edge);
    draw_line(x0, y1 - h, x1, y1 - h, 1.0, edge);
}

pub fn draw_box_shadow(x0: f32, y0: f32, x1: f32, y1: f32, h: f32) {
    let s = h * 0.45;
    let c = Color::new(0.0, 0.0, 0.0, 0.25);
    let a = vec2(x0, y0 - h * 0.2);
    let b = vec2(x0, y1);
    let c2 = vec2(x0 - s, y1 + s * 0.15);
    let d = vec2(x0 - s, y0 - h * 0.2 + s * 0.4);
    draw_triangle(a, b, c2, c);
    draw_triangle(a, c2, d, c);
    draw_rectangle(x0, y1, x1 - x0 - s * 0.3, s * 0.25, c);
}

pub fn draw_barrel(x: f32, y: f32, a: f32) {
    draw_shadow(x, y, 11.0, a);
    let h = 0.9 * HEIGHT_PX;
    let body = with_alpha(rgb(0xA8361E), a);
    rect(x - 9.0, y - h, 18.0, h, body);
    for f in [0.25, 0.7] {
        rect(x - 9.0, y - h * f - 1.5, 18.0, 3.0, with_alpha(rgb(0x6E2010), a));
    }
    rect(x - 9.0, y - h, 4.0, h, with_alpha(rgb(0xC24A30), a));
    draw_ellipse(x, y - h, 9.0, 4.0, 0.0, with_alpha(rgb(0xD0603F), a));
    draw_ellipse_lines(x, y - h, 9.0, 4.0, 0.0, 1.0, with_alpha(rgb(0x6E2010), a));
}

pub fn draw_fake_wall(x: f32, y: f32, damage_frame: usize, a: f32) {
    let (x0, y0, x1, y1) = (x - 16.0, y - 16.0, x + 16.0, y + 16.0);
    let h = HEIGHT_PX;
    draw_box(x0, y0, x1, y1, h, rgb(0xF4F1EC), rgb(0x8E8A84), a);
    let crack = with_alpha(rgb(0x3A3A3A), 0.8 * a);
    let n = damage_frame.min(9);
    for i in 0..n {
        let fi = i as f32;
        let cx = x0 + 4.0 + (fi * 7.3) % 24.0;
        let cy = y0 - h + 4.0 + (fi * 11.1) % 26.0;
        draw_line(cx, cy, cx + 5.0 - (fi % 3.0) * 4.0, cy + 6.0, 1.0, crack);
    }
}

pub fn draw_trap(x: f32, y: f32, charge: bool, anim: f32, armed_fast: bool, a: f32) {
    let blink = (anim as i32) % 2 == 0;
    if charge {
        rect(x - 6.0, y - 6.0, 12.0, 9.0, with_alpha(rgb(0x555555), a));
        rect(x - 6.0, y - 6.0, 12.0, 3.0, with_alpha(rgb(0x777777), a));
        let l = if blink { rgb(0x30FF30) } else { rgb(0x105010) };
        draw_circle(x + 3.0, y - 1.0, 1.8, with_alpha(if armed_fast { rgb(0xFF3020) } else { l }, a));
    } else {
        rect(x - 8.0, y - 4.0, 16.0, 7.0, with_alpha(rgb(0x4D5530), a));
        rect(x - 8.0, y - 4.0, 16.0, 2.5, with_alpha(rgb(0x67703F), a));
        let l = if blink { rgb(0xFF2A1A) } else { rgb(0x501010) };
        draw_circle(x + 4.0, y - 1.0, 1.8, with_alpha(l, a));
    }
}

pub fn draw_pickup(x: f32, y: f32, a: f32) {
    let (x0, y0, x1, y1) = (x - 10.0, y - 8.0, x + 10.0, y + 8.0);
    draw_shadow(x, y + 6.0, 12.0, a);
    draw_box(x0, y0, x1, y1, 12.0, rgb(0xC9A15C), rgb(0x93723C), a);
    let c = with_alpha(WHITE, 0.9 * a);
    rect(x - 1.5, y0 - 12.0 + 3.0, 3.0, 10.0, c);
    rect(x - 5.0, y0 - 12.0 + 6.5, 10.0, 3.0, c);
}

// ----- shots and effects ------------------------------------------------------

pub fn draw_tracer(from: Vec2, to: Vec2, railgun: bool, alpha: f32) {
    if railgun {
        draw_line(from.x, from.y, to.x, to.y, 2.0, Color::new(0.6, 0.4, 1.0, 0.75 * alpha));
        draw_line(from.x, from.y, to.x, to.y, 0.8, Color::new(1.0, 1.0, 1.0, 0.8 * alpha));
    } else {
        draw_line(from.x, from.y, to.x, to.y, 1.0, Color::new(0.8, 0.8, 0.8, 0.75 * alpha));
    }
}

pub fn draw_rocket(x: f32, y: f32, angle: f32) {
    let d = vec2(angle.cos(), angle.sin() * 0.85);
    let tail = vec2(x, y) - d * 7.0;
    let nose = vec2(x, y) + d * 5.0;
    draw_line(tail.x, tail.y, nose.x, nose.y, 4.0, rgb(0x3A3F2A));
    let flame = tail - d * 4.0;
    draw_line(tail.x, tail.y, flame.x, flame.y, 3.0, rgb(0xFFA020));
}

pub fn draw_grenade(x: f32, ground_y: f32, z_px: f32) {
    draw_shadow(x, ground_y, 4.0, 1.0);
    draw_circle(x, ground_y - z_px, 3.5, rgb(0x2F3A22));
    draw_circle(x - 1.0, ground_y - z_px - 1.0, 1.2, rgb(0x6A7A4A));
}

pub fn draw_fireball(x: f32, y: f32, big: bool, t: f32) {
    let r = if big { 11.0 } else { 6.0 };
    let flick = 1.0 + (t * 1.7).sin() * 0.12;
    draw_circle(x, y, r * 1.5 * flick, Color::new(1.0, 0.35, 0.0, 0.35));
    draw_circle(x, y, r * flick, Color::new(1.0, 0.55, 0.05, 0.9));
    draw_circle(x, y, r * 0.5, Color::new(1.0, 0.95, 0.5, 1.0));
}

pub fn draw_explosion(x: f32, y: f32, frame: f32, frames: f32, range_px: f32) {
    let t = (frame / frames).clamp(0.0, 1.0);
    let r = range_px * (0.35 + 0.65 * t);
    let fade = 1.0 - t;
    draw_circle(x, y, r * 1.1, Color::new(0.2, 0.2, 0.2, 0.25 * fade));
    draw_circle(x, y - 6.0 * t, r, Color::new(1.0, 0.45, 0.05, 0.75 * fade));
    draw_circle(x, y - 10.0 * t, r * 0.62, Color::new(1.0, 0.8, 0.2, 0.85 * fade));
    draw_circle(x, y - 12.0 * t, r * 0.3, Color::new(1.0, 1.0, 0.85, 0.9 * fade));
}

pub fn draw_fx(kind: FxKind, x: f32, y: f32, angle: f32, frame: f32) {
    match kind {
        FxKind::MuzzleFlash(w) => {
            let size = match w {
                WeaponKind::Shotgun => 8.0,
                WeaponKind::Railgun => 7.0,
                WeaponKind::Uzi => 6.0,
                _ => 5.0,
            };
            let d = vec2(angle.cos(), angle.sin() * 0.85);
            let tip = vec2(x, y) + d * size * 1.6;
            let side = vec2(-d.y, d.x) * size * 0.6;
            draw_triangle(vec2(x, y) + side, vec2(x, y) - side, tip, Color::new(1.0, 0.85, 0.3, 0.9));
            draw_circle(x, y, size * 0.55, Color::new(1.0, 1.0, 0.7, 0.95));
        }
        FxKind::BulletHit => {
            let t = frame / 13.0;
            let c = Color::new(1.0, 0.95, 0.6, 1.0 - t);
            for i in 0..4 {
                let a = i as f32 * 1.7 + 0.4;
                let r0 = 1.0 + t * 4.0;
                let r1 = r0 + 3.0;
                draw_line(x + a.cos() * r0, y + a.sin() * r0, x + a.cos() * r1, y + a.sin() * r1, 1.0, c);
            }
        }
        FxKind::RocketSmoke => {
            let t = frame / 6.0;
            draw_circle(x, y, 3.0 + t * 6.0, Color::new(0.55, 0.55, 0.55, 0.45 * (1.0 - t)));
        }
        FxKind::SmokeCloud => {
            let t = frame / 15.0;
            for i in 0..5 {
                let a = i as f32 * 1.256;
                let r = 6.0 + t * 14.0;
                draw_circle(x + a.cos() * r * 0.6, y - 10.0 - t * 12.0 + a.sin() * r * 0.4, r * 0.7, Color::new(0.6, 0.6, 0.6, 0.4 * (1.0 - t)));
            }
        }
    }
}

// ----- decals -----------------------------------------------------------------

fn hash(x: f32, y: f32, k: u32) -> f32 {
    let mut h = (x * 73.17 + y * 191.3) as i64 as u64 ^ (k as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    h ^= h >> 33;
    h = h.wrapping_mul(0xff51_afd7_ed55_8ccd);
    h ^= h >> 29;
    (h % 1000) as f32 / 1000.0
}

/// `Effect.BloodSplat` (scale 1 × 0.6) stamped into the floor.
pub fn draw_blood(x: f32, y: f32, variant: u8) {
    let base = Color::new(0.55, 0.02, 0.02, 0.55);
    let n = 3 + variant as u32;
    for i in 0..n {
        let r = 2.0 + hash(x, y, i) * 5.0;
        let ox = (hash(x, y, i + 17) - 0.5) * 14.0;
        let oy = (hash(x, y, i + 31) - 0.5) * 14.0 * 0.6;
        draw_ellipse(x + ox, y + oy, r, r * 0.6, 0.0, base);
    }
}

/// `Effect.ScorchMark` stamped into the floor.
pub fn draw_scorch(x: f32, y: f32, variant: u8) {
    let w = 20.0 + variant as f32 * 3.0;
    draw_ellipse(x, y, w, w * 0.6, 0.0, Color::new(0.1, 0.08, 0.06, 0.28));
    draw_ellipse(x, y, w * 0.6, w * 0.36, 0.0, Color::new(0.05, 0.04, 0.03, 0.3));
}
