//! Asteroid Survival — momentum-based space drift, jagged fracturing rocks,
//! phase-shield dash, saucer interceptors, and escalating waves.

use std::f64::consts::TAU;

use playground_core::{
    Difficulty, DrawCmd, GameCommand, GameConfig, GameEngine, GameStatus, HudMetric, HudSnapshot,
    InputFrame, Rng, SceneFrame, SoundCue, TickOutcome,
};

const WIDTH: f64 = 660.0;
const HEIGHT: f64 = 480.0;

#[derive(Debug, Clone)]
struct Rock {
    x: f64,
    y: f64,
    vx: f64,
    vy: f64,
    r: f64,
    tier: u8, // 3=large, 2=med, 1=small
    angle: f64,
    spin: f64,
    offsets: Vec<f64>,
}

#[derive(Debug, Clone, Copy)]
struct Bullet {
    x: f64,
    y: f64,
    vx: f64,
    vy: f64,
    life: f64,
    from_enemy: bool,
}

#[derive(Debug, Clone, Copy)]
struct Saucer {
    x: f64,
    y: f64,
    vx: f64,
    fire_cd: f64,
}

pub struct AsteroidSurvivalGame {
    difficulty: Difficulty,
    rng: Rng,
    status: GameStatus,
    wave: u32,
    px: f64,
    py: f64,
    vx: f64,
    vy: f64,
    angle: f64,
    lives: u32,
    score: i64,
    invuln: f64,
    dash_cd: f64,
    dash_active: f64,
    fire_cd: f64,
    rocks: Vec<Rock>,
    bullets: Vec<Bullet>,
    saucer: Option<Saucer>,
    saucer_timer: f64,
    stars: Vec<(f64, f64, f64)>,
}

impl AsteroidSurvivalGame {
    pub fn new(config: &GameConfig, seed: u64) -> Self {
        let mut g = Self {
            difficulty: config.difficulty,
            rng: Rng::from_seed(seed),
            status: GameStatus::Ready,
            wave: 1,
            px: WIDTH * 0.5,
            py: HEIGHT * 0.5,
            vx: 0.0,
            vy: 0.0,
            angle: -std::f64::consts::FRAC_PI_2,
            lives: 3,
            score: 0,
            invuln: 1.5,
            dash_cd: 0.0,
            dash_active: 0.0,
            fire_cd: 0.0,
            rocks: Vec::new(),
            bullets: Vec::new(),
            saucer: None,
            saucer_timer: 14.0,
            stars: Vec::new(),
        };
        g.reset(seed, false);
        g
    }

    fn reset(&mut self, seed: u64, start: bool) {
        self.rng = Rng::from_seed(seed);
        self.stars.clear();
        for _ in 0..55 {
            self.stars.push((
                self.rng.gen_f64() * WIDTH,
                self.rng.gen_f64() * HEIGHT,
                0.8 + self.rng.gen_f64() * 1.4,
            ));
        }
        self.wave = 1;
        self.lives = 3;
        self.score = 0;
        self.px = WIDTH * 0.5;
        self.py = HEIGHT * 0.5;
        self.vx = 0.0;
        self.vy = 0.0;
        self.angle = -std::f64::consts::FRAC_PI_2;
        self.invuln = 1.6;
        self.dash_cd = 0.0;
        self.dash_active = 0.0;
        self.fire_cd = 0.0;
        self.bullets.clear();
        self.saucer = None;
        self.saucer_timer = 14.0;
        self.spawn_wave(1);
        self.status = if start {
            GameStatus::Playing
        } else {
            GameStatus::Ready
        };
    }

    fn make_rock(&mut self, x: f64, y: f64, tier: u8) -> Rock {
        let r = match tier {
            3 => 36.0,
            2 => 22.0,
            _ => 12.0,
        };
        let speed_base = match self.difficulty {
            Difficulty::Easy => 48.0,
            Difficulty::Normal => 66.0,
            Difficulty::Hard => 86.0,
            Difficulty::Expert => 108.0,
        };
        let spd = speed_base * (1.0 + (3 - tier) as f64 * 0.32 + self.wave as f64 * 0.08);
        let dir = self.rng.gen_f64() * TAU;
        let verts = 9;
        let mut offsets = Vec::with_capacity(verts);
        for _ in 0..verts {
            offsets.push(0.74 + self.rng.gen_f64() * 0.36);
        }
        Rock {
            x,
            y,
            vx: dir.cos() * spd,
            vy: dir.sin() * spd,
            r,
            tier,
            angle: self.rng.gen_f64() * TAU,
            spin: (self.rng.gen_f64() - 0.5) * 1.8,
            offsets,
        }
    }

    fn spawn_wave(&mut self, wave: u32) {
        self.wave = wave;
        self.rocks.clear();
        let count = (3 + wave).min(11) as usize;
        for _ in 0..count {
            let mut rx = self.rng.gen_f64() * WIDTH;
            let mut ry = self.rng.gen_f64() * HEIGHT;
            if (rx - self.px).hypot(ry - self.py) < 130.0 {
                rx = (rx + WIDTH * 0.45) % WIDTH;
                ry = (ry + HEIGHT * 0.45) % HEIGHT;
            }
            let rock = self.make_rock(rx, ry, 3);
            self.rocks.push(rock);
        }
    }

    fn wrap(x: &mut f64, y: &mut f64) {
        if *x < -10.0 {
            *x += WIDTH + 20.0;
        } else if *x > WIDTH + 10.0 {
            *x -= WIDTH + 20.0;
        }
        if *y < -10.0 {
            *y += HEIGHT + 20.0;
        } else if *y > HEIGHT + 10.0 {
            *y -= HEIGHT + 20.0;
        }
    }

    fn damage_player(&mut self) -> SoundCue {
        self.lives = self.lives.saturating_sub(1);
        if self.lives == 0 {
            self.status = GameStatus::Lost {
                summary: format!("Ship lost in Wave {}.", self.wave),
                score: Some(self.score),
            };
            SoundCue::Defeat
        } else {
            self.px = WIDTH * 0.5;
            self.py = HEIGHT * 0.5;
            self.vx = 0.0;
            self.vy = 0.0;
            self.invuln = 2.4;
            SoundCue::Invalid
        }
    }
}

impl GameEngine for AsteroidSurvivalGame {
    fn metadata_id(&self) -> &'static str {
        "asteroid-survival"
    }

    fn is_realtime(&self) -> bool {
        true
    }

    fn tick(&mut self, dt_seconds: f64, input: &InputFrame) -> TickOutcome {
        if !self.status.is_playing() {
            return TickOutcome::clean();
        }
        let dt = dt_seconds.clamp(0.0, 0.05);
        let mut out = TickOutcome::dirty();

        self.invuln = (self.invuln - dt).max(0.0);
        self.dash_cd = (self.dash_cd - dt).max(0.0);
        self.dash_active = (self.dash_active - dt).max(0.0);
        self.fire_cd = (self.fire_cd - dt).max(0.0);

        if input.key_held("ArrowLeft") || input.key_held("a") {
            self.angle -= 3.9 * dt;
        }
        if input.key_held("ArrowRight") || input.key_held("d") {
            self.angle += 3.9 * dt;
        }
        if input.key_held("ArrowUp") || input.key_held("w") {
            self.vx += self.angle.cos() * 290.0 * dt;
            self.vy += self.angle.sin() * 290.0 * dt;
        }
        if (input.key_pressed("Shift") || input.key_pressed("e") || input.action_triggered("dash"))
            && self.dash_cd <= 0.0
        {
            self.vx = self.angle.cos() * 340.0;
            self.vy = self.angle.sin() * 340.0;
            self.dash_active = 0.35;
            self.invuln = self.invuln.max(0.4);
            self.dash_cd = 4.0;
            out.sounds.push(SoundCue::PowerUp);
        }

        // Gentle damping & speed cap
        self.vx *= 0.992;
        self.vy *= 0.992;
        let spd = self.vx.hypot(self.vy);
        if spd > 360.0 {
            self.vx = self.vx / spd * 360.0;
            self.vy = self.vy / spd * 360.0;
        }
        self.px += self.vx * dt;
        self.py += self.vy * dt;
        Self::wrap(&mut self.px, &mut self.py);

        if (input.key_held(" ") || input.key_pressed(" ")) && self.fire_cd <= 0.0 {
            self.bullets.push(Bullet {
                x: self.px + self.angle.cos() * 16.0,
                y: self.py + self.angle.sin() * 16.0,
                vx: self.angle.cos() * 520.0 + self.vx * 0.25,
                vy: self.angle.sin() * 520.0 + self.vy * 0.25,
                life: 1.05,
                from_enemy: false,
            });
            self.fire_cd = 0.16;
            out.sounds.push(SoundCue::Tick);
        }

        // Saucer logic
        if self.wave >= 2 && self.saucer.is_none() {
            self.saucer_timer -= dt;
            if self.saucer_timer <= 0.0 {
                let from_left = self.rng.gen_bool(0.5);
                self.saucer = Some(Saucer {
                    x: if from_left { -16.0 } else { WIDTH + 16.0 },
                    y: 70.0 + self.rng.gen_f64() * (HEIGHT - 140.0),
                    vx: if from_left { 95.0 } else { -95.0 },
                    fire_cd: 1.4,
                });
                self.saucer_timer = 15.0;
            }
        }
        if let Some(ref mut s) = self.saucer {
            s.x += s.vx * dt;
            s.fire_cd -= dt;
            if s.fire_cd <= 0.0 {
                let ang = (self.py - s.y).atan2(self.px - s.x) + (self.rng.gen_f64() - 0.5) * 0.25;
                self.bullets.push(Bullet {
                    x: s.x,
                    y: s.y,
                    vx: ang.cos() * 250.0,
                    vy: ang.sin() * 250.0,
                    life: 2.4,
                    from_enemy: true,
                });
                s.fire_cd = 2.1;
            }
            if s.x < -40.0 || s.x > WIDTH + 40.0 {
                self.saucer = None;
            }
        }

        // Update bullets
        for b in &mut self.bullets {
            b.x += b.vx * dt;
            b.y += b.vy * dt;
            b.life -= dt;
            Self::wrap(&mut b.x, &mut b.y);
        }
        self.bullets.retain(|b| b.life > 0.0);

        // Update rocks
        for r in &mut self.rocks {
            r.x += r.vx * dt;
            r.y += r.vy * dt;
            r.angle += r.spin * dt;
            Self::wrap(&mut r.x, &mut r.y);
        }

        // Bullet vs rock & saucer
        let mut splits = Vec::new();
        let mut remove_rocks = Vec::new();
        let mut hit_player = false;
        for b in &mut self.bullets {
            if b.life <= 0.0 {
                continue;
            }
            if b.from_enemy {
                if self.invuln <= 0.0 && (b.x - self.px).hypot(b.y - self.py) < 13.0 {
                    b.life = 0.0;
                    hit_player = true;
                }
                continue;
            }
            if let Some(s) = self.saucer
                && (b.x - s.x).hypot(b.y - s.y) < 18.0
            {
                b.life = 0.0;
                self.saucer = None;
                self.score += 350;
                out.sounds.push(SoundCue::Clear);
                continue;
            }
            for (ri, r) in self.rocks.iter().enumerate() {
                if remove_rocks.contains(&ri) {
                    continue;
                }
                if (b.x - r.x).hypot(b.y - r.y) < r.r + 3.0 {
                    b.life = 0.0;
                    remove_rocks.push(ri);
                    self.score += match r.tier {
                        3 => 50,
                        2 => 80,
                        _ => 120,
                    };
                    if r.tier > 1 {
                        splits.push((r.x, r.y, r.tier - 1));
                        splits.push((r.x, r.y, r.tier - 1));
                    }
                    out.sounds.push(SoundCue::Capture);
                    break;
                }
            }
        }
        remove_rocks.sort_unstable();
        for ri in remove_rocks.into_iter().rev() {
            self.rocks.remove(ri);
        }
        for (x, y, tier) in splits {
            let nr = self.make_rock(x, y, tier);
            self.rocks.push(nr);
        }
        self.bullets.retain(|b| b.life > 0.0);
        if hit_player {
            out.sounds.push(self.damage_player());
        }

        // Player vs rock
        if self.invuln <= 0.0 && self.status.is_playing() {
            let hit = self
                .rocks
                .iter()
                .any(|r| (r.x - self.px).hypot(r.y - self.py) < r.r + 9.0);
            if hit {
                out.sounds.push(self.damage_player());
            }
        }

        if self.rocks.is_empty() && self.status.is_playing() {
            self.score += 200;
            self.spawn_wave(self.wave + 1);
            out.sounds.push(SoundCue::PowerUp);
        }
        out
    }

    fn apply_command(&mut self, cmd: GameCommand) -> TickOutcome {
        match cmd {
            GameCommand::Start | GameCommand::Resume => {
                if matches!(self.status, GameStatus::Ready | GameStatus::Paused) {
                    self.status = GameStatus::Playing;
                }
                TickOutcome::dirty()
            }
            GameCommand::Pause => {
                if self.status.is_playing() {
                    self.status = GameStatus::Paused;
                }
                TickOutcome::dirty()
            }
            GameCommand::TogglePause => {
                if self.status.is_playing() {
                    self.status = GameStatus::Paused;
                } else if matches!(self.status, GameStatus::Paused) {
                    self.status = GameStatus::Playing;
                }
                TickOutcome::dirty()
            }
            GameCommand::Restart(seed) => {
                self.reset(seed, true);
                TickOutcome::dirty()
            }
            GameCommand::SetDifficulty(d) => {
                self.difficulty = d;
                let s = self.rng.next_u64();
                self.reset(s, false);
                TickOutcome::dirty()
            }
            _ => TickOutcome::clean(),
        }
    }

    fn render(&self) -> SceneFrame {
        let mut frame = SceneFrame::new(WIDTH, HEIGHT, "#0d1015");
        for &(sx, sy, sr) in &self.stars {
            frame.circle(sx, sy, sr, Some("rgba(238,241,244,0.22)"), None, 0.0);
        }

        for r in &self.rocks {
            let mut pts = Vec::with_capacity(r.offsets.len());
            for (k, &off) in r.offsets.iter().enumerate() {
                let a = r.angle + TAU * (k as f64) / (r.offsets.len() as f64);
                pts.push((r.x + a.cos() * r.r * off, r.y + a.sin() * r.r * off));
            }
            frame.commands.push(DrawCmd::Polygon {
                points: pts,
                fill: Some("#202630".to_string()),
                stroke: Some("#98a4b5".to_string()),
                stroke_width: 1.8,
            });
        }

        if let Some(s) = self.saucer {
            frame.round_rect(
                s.x - 16.0,
                s.y - 6.0,
                32.0,
                12.0,
                6.0,
                Some("#e65245"),
                Some("#ffd1cc"),
                1.3,
            );
            frame.circle(s.x, s.y - 5.0, 6.5, Some("#3aa9e8"), Some("#d8f1ff"), 1.0);
        }

        for b in &self.bullets {
            let col = if b.from_enemy { "#e65245" } else { "#f6a728" };
            frame.circle(b.x, b.y, 2.8, Some(col), None, 0.0);
        }

        // Player ship
        let blink = self.invuln > 0.0 && ((self.invuln * 14.0) as i32) % 2 == 0;
        if !blink {
            let cos = self.angle.cos();
            let sin = self.angle.sin();
            let pts = vec![
                (self.px + cos * 15.0, self.py + sin * 15.0),
                (
                    self.px - cos * 11.0 - sin * 9.5,
                    self.py - sin * 11.0 + cos * 9.5,
                ),
                (self.px - cos * 6.0, self.py - sin * 6.0),
                (
                    self.px - cos * 11.0 + sin * 9.5,
                    self.py - sin * 11.0 - cos * 9.5,
                ),
            ];
            let stroke = if self.dash_active > 0.0 {
                "#2ac084"
            } else {
                "#eef1f4"
            };
            frame.commands.push(DrawCmd::Polygon {
                points: pts,
                fill: Some(
                    if self.dash_active > 0.0 {
                        "#2ac084"
                    } else {
                        "#1a2028"
                    }
                    .to_string(),
                ),
                stroke: Some(stroke.to_string()),
                stroke_width: 2.0,
            });
            if self.dash_active > 0.0 {
                frame.circle(
                    self.px,
                    self.py,
                    21.0,
                    None,
                    Some("rgba(42,192,132,0.55)"),
                    1.8,
                );
            }
        }

        frame.hud = HudSnapshot {
            metrics: vec![
                HudMetric {
                    label: "Score".into(),
                    value: self.score.to_string(),
                    accent: None,
                },
                HudMetric {
                    label: "Wave".into(),
                    value: self.wave.to_string(),
                    accent: None,
                },
                HudMetric {
                    label: "Lives".into(),
                    value: self.lives.to_string(),
                    accent: None,
                },
                HudMetric {
                    label: "Dash".into(),
                    value: if self.dash_cd <= 0.0 {
                        "Ready".into()
                    } else {
                        format!("{:.1}s", self.dash_cd)
                    },
                    accent: None,
                },
            ],
            status_banner: Some(
                "A/D rotate · W thrust · Space fire · Shift/E phase-shield dash".into(),
            ),
            ..Default::default()
        };
        frame
    }

    fn status(&self) -> GameStatus {
        self.status.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wave_spawns_rocks_far_from_player() {
        let g = AsteroidSurvivalGame::new(&GameConfig::default(), 77);
        assert!(g.rocks.len() >= 4);
        for r in &g.rocks {
            assert!((r.x - g.px).hypot(r.y - g.py) >= 100.0);
        }
    }
}
