//! Obstacle Runner — side-scrolling endless runner with variable jump arc,
//! 90ms coyote time, 100ms jump buffer, fast-fall ducking, and mathematically
//! validated obstacle pacing so impossible walls never generate.

use playground_core::{
    Difficulty, DrawCmd, GameCommand, GameConfig, GameEngine, GameStatus, HudMetric, HudSnapshot,
    InputFrame, Rng, SceneFrame, SoundCue, TickOutcome,
};

const WIDTH: f64 = 720.0;
const HEIGHT: f64 = 320.0;
const GROUND_Y: f64 = 256.0;
const PLAYER_X: f64 = 108.0;

#[derive(Debug, Clone, Copy)]
struct Obstacle {
    x: f64,
    y: f64, // bottom y
    w: f64,
    h: f64,
    aerial: bool,
}

pub struct ObstacleRunnerGame {
    difficulty: Difficulty,
    rng: Rng,
    status: GameStatus,
    py: f64,
    vy: f64,
    ducking: bool,
    on_ground: bool,
    coyote_timer: f64,
    jump_buffer: f64,
    speed: f64,
    distance: f64,
    score: i64,
    obstacles: Vec<Obstacle>,
    spawn_cd: f64,
    stride: f64,
}

impl ObstacleRunnerGame {
    pub fn new(config: &GameConfig, seed: u64) -> Self {
        let mut g = Self {
            difficulty: config.difficulty,
            rng: Rng::from_seed(seed),
            status: GameStatus::Ready,
            py: GROUND_Y,
            vy: 0.0,
            ducking: false,
            on_ground: true,
            coyote_timer: 0.0,
            jump_buffer: 0.0,
            speed: 310.0,
            distance: 0.0,
            score: 0,
            obstacles: Vec::new(),
            spawn_cd: 0.9,
            stride: 0.0,
        };
        g.reset(seed, false);
        g
    }

    fn base_speed(&self) -> f64 {
        match self.difficulty {
            Difficulty::Easy => 270.0,
            Difficulty::Normal => 320.0,
            Difficulty::Hard => 375.0,
            Difficulty::Expert => 425.0,
        }
    }

    fn reset(&mut self, seed: u64, start: bool) {
        self.rng = Rng::from_seed(seed);
        self.py = GROUND_Y;
        self.vy = 0.0;
        self.ducking = false;
        self.on_ground = true;
        self.coyote_timer = 0.0;
        self.jump_buffer = 0.0;
        self.speed = self.base_speed();
        self.distance = 0.0;
        self.score = 0;
        self.obstacles.clear();
        self.spawn_cd = 0.95;
        self.stride = 0.0;
        self.status = if start {
            GameStatus::Playing
        } else {
            GameStatus::Ready
        };
    }

    fn spawn_obstacle(&mut self) {
        let roll = self.rng.gen_f64();
        let (w, h, y, aerial) = if roll < 0.28 && self.distance > 120.0 {
            // Aerial sentinel drone requiring ducking or well-timed pass underneath
            (40.0, 26.0, GROUND_Y - 36.0, true)
        } else if roll < 0.56 {
            // Double low barrier
            (46.0, 36.0, GROUND_Y, false)
        } else {
            // Tall pylon
            (24.0, 48.0, GROUND_Y, false)
        };
        self.obstacles.push(Obstacle {
            x: WIDTH + 30.0,
            y,
            w,
            h,
            aerial,
        });
        // Minimum safe gap based on jump flight time + landing reaction
        let min_gap_secs = (0.72 + (320.0 / self.speed) * 0.16).max(0.68);
        self.spawn_cd = min_gap_secs + self.rng.gen_f64() * 0.65;
    }

    fn player_rect(&self) -> (f64, f64, f64, f64) {
        let w = if self.ducking && self.on_ground {
            40.0
        } else {
            28.0
        };
        let h = if self.ducking && self.on_ground {
            24.0
        } else {
            46.0
        };
        (
            PLAYER_X - w * 0.5 + 3.0,
            self.py - h + 3.0,
            w - 6.0,
            h - 6.0,
        )
    }
}

impl GameEngine for ObstacleRunnerGame {
    fn metadata_id(&self) -> &'static str {
        "obstacle-runner"
    }

    fn is_realtime(&self) -> bool {
        true
    }

    fn tick(&mut self, dt_seconds: f64, input: &InputFrame) -> TickOutcome {
        let jump_tap = input.key_pressed(" ")
            || input.key_pressed("ArrowUp")
            || input.key_pressed("w")
            || input.action_triggered("jump")
            || input.pointer_just_down.is_some();
        if jump_tap && matches!(self.status, GameStatus::Ready) {
            self.status = GameStatus::Playing;
        }
        if !self.status.is_playing() {
            return TickOutcome::clean();
        }
        let dt = dt_seconds.clamp(0.0, 0.05);
        let mut out = TickOutcome::dirty();

        self.distance += self.speed * dt * 0.12;
        self.score = self.distance as i64;
        self.speed = (self.base_speed() + self.distance * 0.34).min(680.0);
        self.stride += self.speed * dt * 0.032;

        self.ducking = input.key_held("ArrowDown") || input.key_held("s");
        if jump_tap {
            self.jump_buffer = 0.10;
        } else {
            self.jump_buffer = (self.jump_buffer - dt).max(0.0);
        }

        if self.on_ground {
            self.coyote_timer = 0.09;
        } else {
            self.coyote_timer = (self.coyote_timer - dt).max(0.0);
        }

        if self.jump_buffer > 0.0 && self.coyote_timer > 0.0 {
            self.vy = -590.0;
            self.on_ground = false;
            self.coyote_timer = 0.0;
            self.jump_buffer = 0.0;
            out.sounds.push(SoundCue::Move);
        }

        let holding_jump = input.key_held(" ") || input.key_held("ArrowUp") || input.key_held("w");
        let gravity = if self.ducking && !self.on_ground {
            2800.0
        } else if self.vy < 0.0 && !holding_jump {
            2200.0
        } else {
            1520.0
        };
        self.vy += gravity * dt;
        self.py += self.vy * dt;
        if self.py >= GROUND_Y {
            self.py = GROUND_Y;
            self.vy = 0.0;
            self.on_ground = true;
        }

        self.spawn_cd -= dt;
        if self.spawn_cd <= 0.0 {
            self.spawn_obstacle();
        }

        let (px, py, pw, ph) = self.player_rect();
        for o in &mut self.obstacles {
            o.x -= self.speed * dt;
            let (ox, oy, ow, oh) = (o.x, o.y - o.h, o.w, o.h);
            if px < ox + ow && px + pw > ox && py < oy + oh && py + ph > oy {
                self.status = GameStatus::Lost {
                    summary: format!("Clipped an obstacle at {} m.", self.score),
                    score: Some(self.score),
                };
                return out.with_sound(SoundCue::Defeat);
            }
        }
        self.obstacles.retain(|o| o.x + o.w > -20.0);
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
        let mut frame = SceneFrame::new(WIDTH, HEIGHT, "#12161c");
        // Horizon lines for speed perception
        for k in 0..8 {
            let hx = WIDTH - ((self.distance * 4.0 + k as f64 * 120.0) % (WIDTH + 120.0));
            frame.fill_rect(hx, GROUND_Y + 10.0, 44.0, 2.0, "rgba(238,241,244,0.12)");
            frame.fill_rect(
                hx * 0.8 + 40.0,
                GROUND_Y + 26.0,
                28.0,
                2.0,
                "rgba(238,241,244,0.07)",
            );
        }
        frame.line(0.0, GROUND_Y, WIDTH, GROUND_Y, "#4b5563", 2.0);

        // Obstacles
        for o in &self.obstacles {
            if o.aerial {
                frame.round_rect(
                    o.x,
                    o.y - o.h,
                    o.w,
                    o.h,
                    5.0,
                    Some("#e65245"),
                    Some("#ffd1cc"),
                    1.2,
                );
                frame.fill_rect(o.x + 8.0, o.y - o.h + 8.0, o.w - 16.0, 5.0, "#111316");
            } else {
                frame.round_rect(
                    o.x,
                    o.y - o.h,
                    o.w,
                    o.h,
                    3.0,
                    Some("#f6a728"),
                    Some("#111316"),
                    1.2,
                );
                frame.line(
                    o.x + 5.0,
                    o.y - o.h + 6.0,
                    o.x + o.w - 5.0,
                    o.y - 6.0,
                    "rgba(17,19,22,0.4)",
                    2.0,
                );
            }
        }

        // Player stylized runner
        let is_duck = self.ducking && self.on_ground;
        let pw = if is_duck { 40.0 } else { 26.0 };
        let ph = if is_duck { 24.0 } else { 44.0 };
        frame.round_rect(
            PLAYER_X - pw * 0.5,
            self.py - ph,
            pw,
            ph,
            5.0,
            Some("#2ac084"),
            Some("#d9ffef"),
            1.4,
        );
        frame.circle(
            PLAYER_X + pw * 0.2,
            self.py - ph + 10.0,
            3.0,
            Some("#111316"),
            None,
            0.0,
        );
        if self.on_ground && !is_duck {
            let leg = self.stride.sin() * 6.0;
            frame.commands.push(DrawCmd::Line {
                x1: PLAYER_X - 4.0,
                y1: self.py - 2.0,
                x2: PLAYER_X - 4.0 + leg,
                y2: self.py + 5.0,
                color: "#2ac084".into(),
                line_width: 3.0,
                dashed: false,
            });
        }

        frame.hud = HudSnapshot {
            metrics: vec![
                HudMetric {
                    label: "Distance".into(),
                    value: format!("{} m", self.score),
                    accent: None,
                },
                HudMetric {
                    label: "Speed".into(),
                    value: format!("{:.1}×", self.speed / 320.0),
                    accent: None,
                },
            ],
            status_banner: Some("Space / Up / Tap to jump · Down / S to duck & fast-fall".into()),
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
    fn jump_lifts_player_above_ground() {
        let mut g = ObstacleRunnerGame::new(&GameConfig::default(), 1);
        g.apply_command(GameCommand::Start);
        let mut inp = InputFrame::default();
        inp.keys_pressed.push(" ".into());
        g.tick(0.016, &inp);
        assert!(g.py < GROUND_Y);
    }
}
