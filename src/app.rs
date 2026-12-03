//! Application shell: menu → game → debrief.

use macroquad::prelude::*;

use crate::audio::Audio;
use crate::input::InputCollector;
use crate::maps::{self, MapData, ROOM_COUNT};
use crate::render::figures::{self, CHARACTER_NAMES, Style};
use crate::render::{Renderer, VIEW_H, VIEW_W};
use crate::sim::input::RawKeys;
use crate::sim::thing::CreatureKind;
use crate::sim::{BASE_TICK_RATE, Config, DEATHMATCH_KILLS, Mode, Outcome, World};

/// Maximum simulation catch-up steps per rendered frame.
const MAX_STEPS_PER_FRAME: u32 = 4;

#[derive(Clone)]
struct Settings {
    mode: Mode,
    room: usize,
    difficulty: u32,
    speed: usize,
    devils: bool,
    collisions: bool,
    damage: bool,
    game_amount: usize,
    characters: [u8; 2],
}

impl Default for Settings {
    fn default() -> Settings {
        // `CSaveData` defaults: P1 Bambo, P2 SWAT, single-player room 9.
        Settings { mode: Mode::Single, room: 0, difficulty: 0, speed: 1, devils: true, collisions: true, damage: true, game_amount: 1, characters: [3, 0] }
    }
}

const SPEEDS: [(f64, &str); 3] = [(0.5, "Slow"), (1.0, "Normal"), (2.0, "Fast")];
const DIFFICULTIES: [&str; 4] = ["Beginner", "Intermediate", "Expert", "Nightmare"];

impl Settings {
    fn config(&self, seed: u64) -> Config {
        Config {
            mode: self.mode,
            difficulty: self.difficulty,
            game_speed: SPEEDS[self.speed].0,
            devils: self.devils,
            collisions: self.collisions,
            damage: self.damage,
            game_amount: self.game_amount,
            seed,
        }
    }

    fn styles(&self) -> [Style; 2] {
        [figures::player_style(self.characters[0]), figures::player_style(self.characters[1])]
    }
}

struct Game {
    world: World,
    renderer: Renderer,
    input: InputCollector,
    acc: f64,
    paused: bool,
    end_timer: f64,
    settings: Settings,
}

impl Game {
    fn new(settings: &Settings, seed: u64) -> Game {
        let map = maps::room(settings.room);
        let world = World::new(settings.config(seed), &map);
        let renderer = Renderer::new(&map, settings.mode, settings.styles());
        let mut g = Game { world, renderer, input: InputCollector::default(), acc: 0.0, paused: false, end_timer: 0.0, settings: settings.clone() };
        let w = &g.world;
        g.renderer.on_tick(w);
        g
    }

    fn tick_rate(&self) -> f64 {
        BASE_TICK_RATE * self.world.config.game_speed
    }

    /// One simulation tick plus the event fan-out.
    fn step(&mut self, keys: &[RawKeys; 2], audio: &mut Audio) {
        self.world.step(keys);
        for e in std::mem::take(&mut self.world.events) {
            if let crate::sim::Event::Sound(s) = e {
                audio.play(s);
            } else {
                self.renderer.handle_event(&e, &self.world);
            }
        }
        self.renderer.on_tick(&self.world);
        audio.on_tick(self.zombies_on_screen());
    }

    fn zombies_on_screen(&self) -> usize {
        self.world
            .things
            .values()
            .filter(|t| t.creature().is_some_and(|c| c.kind == CreatureKind::Zombie) && t.cell.is_some())
            .filter(|t| {
                self.world.players.iter().filter_map(|u| self.world.things.get(u)).any(|p| (p.pos.x - t.pos.x).abs() < 10.5 && (p.pos.y - t.pos.y).abs() < 8.0)
            })
            .count()
    }

    /// Returns false when the player quits to the menu.
    fn frame(&mut self, audio: &mut Audio) -> bool {
        let mode = self.world.config.mode;
        self.input.poll(mode);
        if is_key_pressed(KeyCode::P) || is_key_pressed(KeyCode::Escape) && !self.paused {
            self.paused = !self.paused;
            self.input.reset();
            self.acc = 0.0;
        } else if self.paused && is_key_pressed(KeyCode::Enter) {
            self.paused = false;
            self.input.reset();
        } else if self.paused && is_key_pressed(KeyCode::Escape) {
            return false;
        }
        if !self.paused && self.world.outcome.is_none() {
            self.acc += (get_frame_time() as f64).min(0.25);
            let dt = 1.0 / self.tick_rate();
            let mut n = 0;
            while self.acc >= dt && n < MAX_STEPS_PER_FRAME {
                let keys = self.input.take();
                self.step(&keys, audio);
                self.acc -= dt;
                n += 1;
            }
            if n == MAX_STEPS_PER_FRAME {
                self.acc = 0.0;
            }
        }
        if self.world.outcome.is_some() {
            self.end_timer += get_frame_time() as f64;
        }
        // Draw between the last two ticks so motion is smooth at any refresh rate.
        let alpha = if self.paused || self.world.outcome.is_some() { 1.0 } else { (self.acc * self.tick_rate()) as f32 };
        self.renderer.draw(&self.world, self.paused, alpha);
        true
    }
}

/// Screen transform for the 640 × 480 virtual layout used by menus.
struct Ui {
    scale: f32,
    off: Vec2,
}

impl Ui {
    fn new() -> Ui {
        let scale = (screen_width() / VIEW_W).min(screen_height() / VIEW_H);
        Ui { scale, off: vec2((screen_width() - VIEW_W * scale) / 2.0, (screen_height() - VIEW_H * scale) / 2.0) }
    }

    fn p(&self, x: f32, y: f32) -> Vec2 {
        self.off + vec2(x, y) * self.scale
    }

    fn text(&self, s: &str, x: f32, y: f32, size: f32, c: Color) {
        let p = self.p(x, y);
        draw_text(s, p.x, p.y, size * self.scale, c);
    }

    fn centered(&self, s: &str, y: f32, size: f32, c: Color) {
        let w = measure_text(s, None, (size * self.scale) as u16, 1.0).width / self.scale;
        self.text(s, 320.0 - w / 2.0, y, size, c);
    }
}

struct Menu {
    settings: Settings,
    cursor: usize,
    preview: MapData,
    preview_room: usize,
}

const ITEMS: usize = 11;

impl Menu {
    fn new(settings: Settings) -> Menu {
        let preview = maps::room(settings.room);
        Menu { preview_room: settings.room, settings, cursor: 10, preview }
    }

    fn adjust(&mut self, d: i32) {
        let s = &mut self.settings;
        let wrap = |v: usize, n: usize| ((v as i32 + d).rem_euclid(n as i32)) as usize;
        match self.cursor {
            0 => {
                let modes = [Mode::Single, Mode::Coop, Mode::DeathMatch];
                let i = modes.iter().position(|m| *m == s.mode).unwrap_or(0);
                s.mode = modes[wrap(i, 3)];
            }
            1 => s.room = wrap(s.room, ROOM_COUNT),
            2 => s.difficulty = wrap(s.difficulty as usize, 4) as u32,
            3 => s.speed = wrap(s.speed, 3),
            4 => s.devils = !s.devils,
            5 => s.collisions = !s.collisions,
            6 => s.damage = !s.damage,
            7 => s.game_amount = wrap(s.game_amount, 4),
            8 => s.characters[0] = wrap(s.characters[0] as usize, 4) as u8,
            9 => s.characters[1] = wrap(s.characters[1] as usize, 4) as u8,
            _ => {}
        }
    }

    /// Returns `Some(settings)` when a game should start.
    fn frame(&mut self) -> Option<Settings> {
        if is_key_pressed(KeyCode::Up) || is_key_pressed(KeyCode::W) {
            self.cursor = (self.cursor + ITEMS - 1) % ITEMS;
        }
        if is_key_pressed(KeyCode::Down) || is_key_pressed(KeyCode::S) {
            self.cursor = (self.cursor + 1) % ITEMS;
        }
        if is_key_pressed(KeyCode::Left) || is_key_pressed(KeyCode::A) {
            self.adjust(-1);
        }
        if is_key_pressed(KeyCode::Right) || is_key_pressed(KeyCode::D) {
            self.adjust(1);
        }
        let start = is_key_pressed(KeyCode::Enter) || (self.cursor == 10 && is_key_pressed(KeyCode::Space));
        if self.preview_room != self.settings.room {
            self.preview = maps::room(self.settings.room);
            self.preview_room = self.settings.room;
        }
        self.draw();
        start.then(|| self.settings.clone())
    }

    fn draw(&self) {
        clear_background(Color::new(0.08, 0.08, 0.08, 1.0));
        let ui = Ui::new();
        let p = ui.p(0.0, 0.0);
        draw_rectangle(p.x, p.y, VIEW_W * ui.scale, VIEW_H * ui.scale, figures::rgb(0x2A2622));
        ui.centered("BOXHEAD", 52.0, 52.0, WHITE);
        ui.centered("2Play Rooms  -  Rust edition", 74.0, 18.0, Color::new(0.85, 0.75, 0.55, 1.0));
        let s = &self.settings;
        let mode = match s.mode {
            Mode::Single => "Single player",
            Mode::Coop => "Co-op (2 players)",
            Mode::DeathMatch => "Deathmatch (2 players)",
        };
        let onoff = |b: bool| if b { "On" } else { "Off" };
        let rows: [(String, String); ITEMS] = [
            ("Mode".into(), mode.into()),
            ("Room".into(), format!("{} / {}", s.room + 1, ROOM_COUNT)),
            ("Difficulty".into(), DIFFICULTIES[s.difficulty as usize].into()),
            ("Game speed".into(), SPEEDS[s.speed].1.into()),
            ("Devils".into(), onoff(s.devils).into()),
            ("Collisions".into(), onoff(s.collisions).into()),
            ("Friendly damage".into(), onoff(s.damage).into()),
            ("Deathmatch kills".into(), DEATHMATCH_KILLS[s.game_amount].to_string()),
            ("Player 1".into(), CHARACTER_NAMES[s.characters[0] as usize].into()),
            ("Player 2".into(), CHARACTER_NAMES[s.characters[1] as usize].into()),
            ("START".into(), String::new()),
        ];
        for (i, (k, v)) in rows.iter().enumerate() {
            let y = 112.0 + i as f32 * 24.0;
            let sel = i == self.cursor;
            let col = if sel { Color::new(1.0, 0.85, 0.2, 1.0) } else { Color::new(0.85, 0.85, 0.85, 1.0) };
            if sel {
                ui.text(">", 34.0, y, 20.0, col);
            }
            ui.text(k, 52.0, y, 20.0, col);
            if !v.is_empty() {
                ui.text(&format!("< {v} >"), 210.0, y, 20.0, col);
            }
        }
        self.draw_preview(&ui);
        let help = match s.mode {
            Mode::Single => "Move: arrows/WASD  Fire: Space / or M  Weapons: 1-0, Q/E or ,/.  Pause: P",
            _ => "P1: arrows, fire / or M, cycle , .     P2: WASD, fire Space, cycle Q E     Pause: P",
        };
        ui.centered(help, 440.0, 13.0, Color::new(0.7, 0.7, 0.7, 1.0));
        ui.centered("Up/Down select  -  Left/Right change  -  Enter start", 462.0, 14.0, Color::new(0.7, 0.7, 0.7, 1.0));
    }

    /// Mini-map of the selected room: solids, spawns, barrels and crates.
    fn draw_preview(&self, ui: &Ui) {
        let m = &self.preview;
        let [w, h] = m.size_cells;
        let box_ = Rect::new(400.0, 100.0, 220.0, 260.0);
        let cell = (box_.w / w as f32).min(box_.h / h as f32);
        let o = ui.p(box_.x + (box_.w - cell * w as f32) / 2.0, box_.y);
        let c = cell * ui.scale;
        draw_rectangle(o.x, o.y, w as f32 * c, h as f32 * c, figures::rgb(0xEBDCC7));
        for r in &m.solids {
            draw_rectangle(o.x + r[0] as f32 * c, o.y + r[1] as f32 * c, (r[2] - r[0]) as f32 * c, (r[3] - r[1]) as f32 * c, figures::rgb(0x777777));
        }
        let dot = |p: [f64; 2], col: Color| draw_circle(o.x + p[0] as f32 * c, o.y + p[1] as f32 * c, (c * 0.45).max(1.5), col);
        for b in &m.barrels {
            dot(*b, figures::rgb(0xB03A20));
        }
        for p in &m.pickups {
            dot(*p, figures::rgb(0xC9A15C));
        }
        for z in &m.zombie_spawns {
            dot(*z, figures::rgb(0x6A8A50));
        }
        for p in &m.player1_spawns {
            dot(p.cell, figures::rgb(0x2060FF));
        }
        ui.text(&format!("Room {} - {}x{} cells", self.preview_room + 1, w, h), 400.0, 380.0, 14.0, Color::new(0.8, 0.8, 0.8, 1.0));
    }
}

struct Debrief {
    title: String,
    lines: Vec<String>,
}

impl Debrief {
    fn from(g: &Game) -> Debrief {
        let w = &g.world;
        let title = match w.outcome {
            Some(Outcome::PlayerWins(i)) => format!("PLAYER {} WINS!", i + 1),
            _ => "GAME OVER".to_string(),
        };
        let lines = if w.config.mode == Mode::DeathMatch {
            vec![format!("Player 1 deaths: {}", w.deaths[0]), format!("Player 2 deaths: {}", w.deaths[1])]
        } else {
            vec![
                format!("Room {}  -  {}", g.settings.room + 1, DIFFICULTIES[g.settings.difficulty as usize]),
                format!("Score: {}", w.score),
                format!("Level reached: {}", w.upgrades.level_index),
                format!("Kills: {}", w.kills),
                format!("Upgrades unlocked: {}", w.upgrades.unlocked_names().len()),
            ]
        };
        Debrief { title, lines }
    }

    fn frame(&self) -> bool {
        clear_background(Color::new(0.08, 0.08, 0.08, 1.0));
        let ui = Ui::new();
        ui.centered(&self.title, 140.0, 48.0, Color::new(0.9, 0.2, 0.15, 1.0));
        for (i, l) in self.lines.iter().enumerate() {
            ui.centered(l, 200.0 + i as f32 * 28.0, 22.0, WHITE);
        }
        ui.centered("Press Enter", 420.0, 18.0, Color::new(0.7, 0.7, 0.7, 1.0));
        is_key_pressed(KeyCode::Enter) || is_key_pressed(KeyCode::Escape)
    }
}

enum Screen {
    Menu(Box<Menu>),
    Game(Box<Game>),
    Debrief(Debrief, Settings),
}

pub async fn run() {
    if autoplay::run().await {
        return;
    }
    // Decoding samples can take a while in a browser (or wait for a user
    // gesture), so sounds load in the background while the menu is shown.
    let loader = macroquad::experimental::coroutines::start_coroutine(Audio::load());
    let mut audio = Audio::silent();
    let mut audio_loaded = false;
    let mut seed: u64 = 1;
    let mut screen = Screen::Menu(Box::new(Menu::new(Settings::default())));
    loop {
        if !audio_loaded && let Some(a) = loader.retrieve() {
            audio = a;
            audio_loaded = true;
        }
        let next = match &mut screen {
            Screen::Menu(m) => m.frame().map(|s| {
                seed = seed.wrapping_mul(6364136223846793005).wrapping_add((get_time() * 1000.0) as u64);
                Screen::Game(Box::new(Game::new(&s, seed)))
            }),
            Screen::Game(g) => {
                if !g.frame(&mut audio) {
                    Some(Screen::Menu(Box::new(Menu::new(g.settings.clone()))))
                } else if g.end_timer > 1.5 {
                    Some(Screen::Debrief(Debrief::from(g), g.settings.clone()))
                } else {
                    None
                }
            }
            Screen::Debrief(d, s) => d.frame().then(|| Screen::Menu(Box::new(Menu::new(s.clone())))),
        };
        if let Some(n) = next {
            screen = n;
        }
        next_frame().await;
    }
}

/// Scripted runs for automated screenshots (native only):
/// `BOXHEAD_AUTOPLAY="room=0;mode=coop;frames=300;shot=out.png;fire=1;multiplier=60"`.
mod autoplay {
    use super::*;

    #[cfg(target_arch = "wasm32")]
    pub async fn run() -> bool {
        false
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub async fn run() -> bool {
        use crate::sim::input::RawKey;
        let Ok(spec) = std::env::var("BOXHEAD_AUTOPLAY") else { return false };
        let mut settings = Settings::default();
        let (mut frames, mut shot, mut fire, mut mult) = (200u32, String::from("boxhead.png"), false, 1i64);
        let (mut next_taps, mut god) = (0u32, false);
        for kv in spec.split(';') {
            let (k, v) = kv.split_once('=').unwrap_or((kv, ""));
            match k {
                "room" => settings.room = v.parse().unwrap_or(0),
                "mode" => {
                    settings.mode = match v {
                        "coop" => Mode::Coop,
                        "dm" => Mode::DeathMatch,
                        _ => Mode::Single,
                    }
                }
                "frames" => frames = v.parse().unwrap_or(200),
                "shot" => shot = v.to_string(),
                "fire" => fire = v == "1",
                "multiplier" => mult = v.parse().unwrap_or(1),
                "difficulty" => settings.difficulty = v.parse().unwrap_or(0),
                "next" => next_taps = v.parse().unwrap_or(0),
                "god" => god = v == "1",
                _ => {}
            }
        }
        let mut audio = Audio::load().await;
        let audio = &mut audio;
        eprintln!("sfx: {}", if audio.original_samples { "original samples" } else { "synthesised fallback" });
        audio.muted = true;
        let mut g = Game::new(&settings, 7);
        if mult > 1 {
            let ev = g.world.upgrades.set_multiplier(mult, g.world.fps);
            g.world.handle_upgrade_events(ev);
        }
        for i in 0..frames {
            // Two ticks per frame at most: deterministic regardless of FPS.
            let mut k = RawKeys::default();
            k.fire = RawKey::held(fire && i % 6 < 3);
            k.right = RawKey::held(i % 160 < 40);
            k.down = RawKey::held((40..80).contains(&(i % 160)));
            k.left = RawKey::held((80..120).contains(&(i % 160)));
            k.up = RawKey::held((120..160).contains(&(i % 160)));
            if i < next_taps * 4 && i % 4 == 0 {
                k.next = RawKey::tap();
            }
            if god {
                for &uid in &g.world.players {
                    if let Some(c) = g.world.things.get_mut(&uid).and_then(|t| t.creature_mut()) {
                        c.invincible = 3;
                    }
                }
            }
            if i % 2 == 0 {
                g.step(&[k, k], audio);
            }
            g.renderer.draw(&g.world, false, 1.0);
            if i + 1 == frames {
                get_screen_data().export_png(&shot);
            }
            next_frame().await;
        }
        true
    }
}
