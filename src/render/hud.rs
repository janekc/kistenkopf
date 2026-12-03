//! HUD (`World.CHud`): score panel, combo timer, player status, messages.
//! Drawn in screen space for crisp text, using 640 × 480 virtual units.

use macroquad::prelude::*;

use crate::sim::math::{CELL_PX, V3};
use crate::sim::thing::Thing;
use crate::sim::weapon::INFINITE_AMMO;
use crate::sim::{DEATHMATCH_KILLS, Event, Mode, MsgColor, World};

struct Message {
    text: String,
    color: Color,
    age: f32,
    lift: f32,
}

struct Popup {
    text: String,
    pos: V3,
    age: f32,
}

#[derive(Default)]
pub struct Hud {
    messages: Vec<Message>,
    popups: Vec<Popup>,
}

/// Seconds per tick of HUD animation (the HUD runs on the tick clock).
const DT: f32 = 1.0 / 25.0;

impl Hud {
    pub fn handle_event(&mut self, e: &Event, _world: &World) {
        match e {
            Event::Message { text, color } => {
                for m in &mut self.messages {
                    m.lift += 19.0;
                }
                let color = match color {
                    MsgColor::Info => WHITE,
                    MsgColor::Upgrade => Color::new(0.2, 1.0, 0.2, 1.0),
                    MsgColor::Critical => Color::new(1.0, 0.25, 0.2, 1.0),
                };
                self.messages.push(Message { text: text.clone(), color, age: 0.0, lift: 0.0 });
                if self.messages.len() > 8 {
                    self.messages.remove(0);
                }
            }
            Event::Score { x, y, amount } => {
                self.popups.push(Popup { text: format!("+{amount}"), pos: V3::new(*x, *y, 0.0), age: 0.0 });
            }
            _ => {}
        }
    }

    pub fn on_tick(&mut self, _world: &World) {
        for m in &mut self.messages {
            m.age += DT;
        }
        self.messages.retain(|m| m.age < 3.5);
        for p in &mut self.popups {
            p.age += DT;
        }
        self.popups.retain(|p| p.age < 1.2);
    }

    /// `views`: screen rect of each view, its room-pixel origin and its
    /// room-to-view scale.
    pub fn draw(&self, world: &World, scale: f32, off: Vec2, views: &[(Rect, Vec2, f32)], paused: bool, pos_of: &dyn Fn(&Thing) -> V3) {
        let v = |x: f32, y: f32| vec2(off.x + x * scale, off.y + y * scale);
        let text = |s: &str, x: f32, y: f32, size: f32, c: Color| {
            let p = v(x, y);
            draw_text(s, p.x + scale, p.y + scale, size * scale, Color::new(0.0, 0.0, 0.0, c.a * 0.8));
            draw_text(s, p.x, p.y, size * scale, c);
        };
        let centered = |s: &str, x: f32, y: f32, size: f32, c: Color| {
            let w = measure_text(s, None, (size * scale) as u16, 1.0).width / scale;
            text(s, x - w / 2.0, y, size, c);
        };

        // Player status at each player's feet.
        for &uid in &world.players {
            let Some(t) = world.things.get(&uid) else { continue };
            let Some(c) = t.creature() else { continue };
            let Some(pd) = c.player.as_deref() else { continue };
            if !pd.visible || t.is_dead() {
                continue;
            }
            let pos = pos_of(t);
            for (rect, origin, s) in views {
                let px = (pos.x * CELL_PX) as f32;
                let py = (pos.y * CELL_PX) as f32;
                let sx = rect.x + (px - origin.x) * s * scale;
                let sy = rect.y + (py - origin.y) * s * scale;
                if !rect.contains(vec2(sx, sy)) {
                    continue;
                }
                let k = s * scale;
                let w = pd.weapon();
                let ammo = if w.total_ammo == INFINITE_AMMO { String::new() } else { format!(":{}", w.ammo) };
                let label = format!("{}{}", w.kind.short_name(), ammo);
                let fs = 13.0 * k;
                let tw = measure_text(&label, None, fs as u16, 1.0).width;
                draw_text(&label, sx - tw / 2.0 + k, sy + 15.0 * k + k, fs, Color::new(0.0, 0.0, 0.0, 0.7));
                draw_text(&label, sx - tw / 2.0, sy + 15.0 * k, fs, WHITE);
                let life = (c.life / c.max_life).clamp(0.0, 1.0) as f32;
                let (bw, bh) = (26.0 * k, 4.0 * k);
                let by = sy - 50.0 * k;
                draw_rectangle(sx - bw / 2.0 - k, by - k, bw + 2.0 * k, bh + 2.0 * k, Color::new(0.0, 0.0, 0.0, 0.6));
                let col = Color::new(1.0 - life, 0.2 + 0.7 * life, 0.1, 1.0);
                draw_rectangle(sx - bw / 2.0, by, bw * life, bh, col);
                if world.players.len() > 1 {
                    let n = format!("P{}", pd.index + 1);
                    draw_text(&n, sx - 5.0 * k, by - 3.0 * k, 11.0 * k, WHITE);
                }
            }
        }

        // Score popups fly from the kill towards the score panel.
        if world.config.mode != Mode::DeathMatch
            && let Some((rect, origin, s)) = views.first() {
                for p in &self.popups {
                    let px = (p.pos.x * CELL_PX) as f32;
                    let py = (p.pos.y * CELL_PX) as f32 - 30.0;
                    let start = vec2(rect.x + (px - origin.x) * s * scale, rect.y + (py - origin.y) * s * scale);
                    let end = v(320.0, 20.0);
                    let t = (p.age / 1.2).clamp(0.0, 1.0);
                    let pos = start + (end - start) * t * t;
                    let a = 1.0 - t * 0.7;
                    draw_text(&p.text, pos.x, pos.y, 16.0 * scale, Color::new(1.0, 0.9, 0.2, a));
                }
            }

        // Score panel (`Hud.ScoreTotal`) or deathmatch frags.
        if world.config.mode == Mode::DeathMatch {
            let target = DEATHMATCH_KILLS[world.config.game_amount.min(3)];
            // Frags of a player are the other player's deaths.
            centered(&format!("P2  {}   |   first to {target}   |   {}  P1", world.deaths[0], world.deaths[1]), 320.0, 22.0, 18.0, WHITE);
        } else {
            let p = v(250.0, 2.0);
            draw_rectangle(p.x, p.y, 140.0 * scale, 30.0 * scale, Color::new(0.0, 0.0, 0.0, 0.55));
            text(&format!("{:08}", world.score), 258.0, 22.0, 20.0, WHITE);
            text(&format!("x{}", world.upgrades.multiplier), 350.0, 22.0, 18.0, Color::new(1.0, 0.85, 0.2, 1.0));
            let r = world.upgrades.multiplier_ratio() as f32;
            let b = v(252.0, 28.0);
            draw_rectangle(b.x, b.y, 136.0 * scale * r, 3.0 * scale, Color::new(1.0, 0.85, 0.2, 0.9));
            text(&format!("LEVEL {}", world.upgrades.level_index), 8.0, 22.0, 18.0, WHITE);
            let left = world.upgrades.level.zombie_total + world.upgrades.level.devil_total;
            text(&format!("{} left", left.max(0)), 8.0, 40.0, 14.0, Color::new(0.85, 0.85, 0.85, 1.0));
        }

        // Messages rise from the bottom centre.
        for m in &self.messages {
            let a = if m.age > 2.8 { ((3.5 - m.age) / 0.7).clamp(0.0, 1.0) } else { 1.0 };
            centered(&m.text, 320.0, 462.0 - m.lift, 16.0, with_alpha(m.color, a));
        }

        if paused {
            let p = v(0.0, 0.0);
            draw_rectangle(p.x, p.y, 640.0 * scale, 480.0 * scale, Color::new(0.0, 0.0, 0.0, 0.6));
            centered("PAUSED", 320.0, 90.0, 40.0, WHITE);
            centered("P / Enter: resume      Esc: quit to menu", 320.0, 120.0, 16.0, Color::new(0.8, 0.8, 0.8, 1.0));
            let names = world.upgrades.unlocked_names();
            centered(&format!("Unlocked upgrades ({}/{})", names.len(), crate::sim::upgrades::UNLOCKS.len()), 320.0, 160.0, 18.0, Color::new(0.2, 1.0, 0.2, 1.0));
            for (i, n) in names.iter().enumerate() {
                let col = i / 20;
                let row = i % 20;
                text(n, 30.0 + col as f32 * 200.0, 185.0 + row as f32 * 14.0, 12.0, WHITE);
            }
        }
    }
}

fn with_alpha(c: Color, a: f32) -> Color {
    Color { a: c.a * a, ..c }
}
