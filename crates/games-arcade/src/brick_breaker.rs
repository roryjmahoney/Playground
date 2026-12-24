//! Brick Breaker — 8 handcrafted stages, swept circle-AABB deflection,
//! armored bricks, steel bumpers, and 6 capsule power-ups.

use playground_core::{
    Difficulty, GameCommand, GameConfig, GameEngine, GameStatus, HudMetric, HudSnapshot,
    InputFrame, Rng, SceneFrame, SoundCue, TextAlign, TickOutcome,
};

const WIDTH: f64 = 640.0;
const HEIGHT: f64 = 500.0;
const BRICK_COLS: usize = 10;
const BRICK_W: f64 = 54.0;
const BRICK_H: f64 = 20.0;
const BRICK_GAP: f64 = 5.0;
const GRID_X: f64 = (WIDTH - (BRICK_COLS as f64 * (BRICK_W + BRICK_GAP) - BRICK_GAP)) * 0.5;
const GRID_Y: f64 = 56.0;

#[derive(Debug, Clone, Copy)]
struct Brick {
    col: usize,
    row: usize,
    hp: i32, // -1 = indestructible steel bumper
    color: &'static str,
}

#[derive(Debug, Clone, Copy)]
struct Ball {
    x: f64,
    y: f64,
    vx: f64,
    vy: f64,
    stuck_to_paddle: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PowerKind {
    MultiBall,
    WidePaddle,
    Laser,
    Slow,
    Catch,
    ExtraCore,
}

impl PowerKind {
    fn label(self) -> (&'static str, &'static str) {
        match self {
            Self::MultiBall => ("×3", "#f6a728"),
            Self::WidePaddle => ("⇔", "#3aa9e8"),
            Self::Laser => ("↑↑", "#e65245"),
            Self::Slow => ("«", "#2ac084"),
            Self::Catch => ("🧲", "#c29248"),
            Self::ExtraCore => ("+1", "#eef1f4"),
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct Capsule {
    x: f64,
    y: f64,
    vy: f64,
    kind: PowerKind,
}

#[derive(Debug, Clone, Copy)]
struct LaserBolt {
    x: f64,
    y: f64,
}

pub struct BrickBreakerGame {
    difficulty: Difficulty,
    rng: Rng,
    status: GameStatus,
    stage: usize,
    bricks: Vec<Brick>,
    balls: Vec<Ball>,
    capsules: Vec<Capsule>,
    lasers: Vec<LaserBolt>,
    paddle_x: f64,
    paddle_w: f64,
    lives: u32,
    score: i64,
    wide_timer: f64,
    laser_timer: f64,
    slow_timer: f64,
    catch_active: bool,
    laser_cd: f64,
}

impl BrickBreakerGame {
    pub fn new(config: &GameConfig, seed: u64) -> Self {
        let mut g = Self {
            difficulty: config.difficulty,
            rng: Rng::from_seed(seed),
            status: GameStatus::Ready,
            stage: 0,
            bricks: Vec::new(),
            balls: Vec::new(),
            capsules: Vec::new(),
            lasers: Vec::new(),
            paddle_x: WIDTH * 0.5,
            paddle_w: 100.0,
            lives: 3,
            score: 0,
            wide_timer: 0.0,
            laser_timer: 0.0,
            slow_timer: 0.0,
            catch_active: false,
            laser_cd: 0.0,
        };
        g.load_stage(0, true);
        g
    }

    fn base_speed(&self) -> f64 {
        let b = match self.difficulty {
            Difficulty::Easy => 290.0,
            Difficulty::Normal => 340.0,
            Difficulty::Hard => 390.0,
            Difficulty::Expert => 440.0,
        };
        b + (self.stage as f64 * 16.0).min(120.0)
    }

    fn load_stage(&mut self, stage: usize, reset_all: bool) {
        self.stage = stage % 8;
        if reset_all {
            self.score = 0;
            self.lives = 3;
        }
        self.paddle_x = WIDTH * 0.5;
        self.paddle_w = 104.0;
        self.wide_timer = 0.0;
        self.laser_timer = 0.0;
        self.slow_timer = 0.0;
        self.catch_active = false;
        self.capsules.clear();
        self.lasers.clear();
        self.spawn_ball_on_paddle();
        self.bricks.clear();

        let palette = ["#e65245", "#f6a728", "#2ac084", "#3aa9e8", "#d79a4e"];
        let rows = 5 + (self.stage % 2);
        for r in 0..rows {
            for c in 0..BRICK_COLS {
                let (include, hp) = match self.stage {
                    0 => (true, if r == 0 { 2 } else { 1 }),
                    1 => ((r + c) % 2 == 0 || r == 0, if r <= 1 { 2 } else { 1 }),
                    2 => {
                        let steel = r == rows - 1 && (c == 2 || c == 7);
                        let arm = r < 2;
                        (
                            c != 0 && c != 9 || r % 2 == 0,
                            if steel {
                                -1
                            } else if arm {
                                2
                            } else {
                                1
                            },
                        )
                    }
                    3 => {
                        let dist = (c as i32 - 4).abs() + (c as i32 - 5).abs();
                        (
                            dist <= (r as i32 + 2) * 2 && r < 6,
                            if r == 0 { 3 } else { 1 },
                        )
                    }
                    4 => (
                        c % 5 != 2 || r == 0,
                        if c == 0 || c == 9 {
                            -1
                        } else if r < 2 {
                            2
                        } else {
                            1
                        },
                    ),
                    5 => (
                        true,
                        if r == 0 || r == rows - 1 {
                            3
                        } else {
                            (r % 2) as i32 + 1
                        },
                    ),
                    6 => (
                        r % 2 == 0 || c % 2 == 0,
                        if r == 2 && (c == 4 || c == 5) { -1 } else { 2 },
                    ),
                    _ => (
                        true,
                        if r == 0 {
                            -1
                        } else if r <= 2 {
                            3
                        } else {
                            2
                        },
                    ),
                };
                if include {
                    self.bricks.push(Brick {
                        col: c,
                        row: r,
                        hp,
                        color: if hp < 0 {
                            "#6b7685"
                        } else {
                            palette[r % palette.len()]
                        },
                    });
                }
            }
        }
    }

    fn spawn_ball_on_paddle(&mut self) {
        let spd = self.base_speed();
        self.balls = vec![Ball {
            x: self.paddle_x,
            y: HEIGHT - 52.0,
            vx: spd * 0.45,
            vy: -spd * 0.89,
            stuck_to_paddle: true,
        }];
    }

    fn brick_rect(b: &Brick) -> (f64, f64, f64, f64) {
        (
            GRID_X + b.col as f64 * (BRICK_W + BRICK_GAP),
            GRID_Y + b.row as f64 * (BRICK_H + BRICK_GAP),
            BRICK_W,
            BRICK_H,
        )
    }

    fn breakable_remaining(&self) -> usize {
        self.bricks.iter().filter(|b| b.hp > 0).count()
    }

    fn maybe_spawn_capsule(&mut self, x: f64, y: f64) {
        if self.rng.gen_bool(0.22) {
            let kinds = [
                PowerKind::MultiBall,
                PowerKind::WidePaddle,
                PowerKind::Laser,
                PowerKind::Slow,
                PowerKind::Catch,
                PowerKind::ExtraCore,
            ];
            let kind = *self.rng.choose(&kinds).unwrap();
            self.capsules.push(Capsule {
                x,
                y,
                vy: 125.0,
                kind,
            });
        }
    }

    fn apply_power(&mut self, kind: PowerKind) {
        match kind {
            PowerKind::MultiBall => {
                let mut extras = Vec::new();
                for b in &self.balls {
                    if !b.stuck_to_paddle && self.balls.len() + extras.len() < 7 {
                        let spd = (b.vx * b.vx + b.vy * b.vy).sqrt().max(260.0);
                        for delta in [-0.35f64, 0.35] {
                            let ang = b.vy.atan2(b.vx) + delta;
                            extras.push(Ball {
                                x: b.x,
                                y: b.y,
                                vx: ang.cos() * spd,
                                vy: ang.sin() * spd,
                                stuck_to_paddle: false,
                            });
                        }
                    }
                }
                if extras.is_empty()
                    && let Some(b) = self.balls.first_mut()
                {
                    b.stuck_to_paddle = false;
                }
                self.balls.extend(extras);
            }
            PowerKind::WidePaddle => self.wide_timer = 12.0,
            PowerKind::Laser => self.laser_timer = 10.0,
            PowerKind::Slow => self.slow_timer = 10.0,
            PowerKind::Catch => self.catch_active = true,
            PowerKind::ExtraCore => self.lives += 1,
        }
    }
}

impl GameEngine for BrickBreakerGame {
    fn metadata_id(&self) -> &'static str {
        "brick-breaker"
    }

    fn is_realtime(&self) -> bool {
        true
    }

    fn tick(&mut self, dt_seconds: f64, input: &InputFrame) -> TickOutcome {
        if (input.key_pressed(" ") || input.pointer_just_down.is_some())
            && matches!(self.status, GameStatus::Ready)
        {
            self.status = GameStatus::Playing;
        }
        if !self.status.is_playing() {
            return TickOutcome::clean();
        }
        let dt = dt_seconds.clamp(0.0, 0.05);
        let mut out = TickOutcome::dirty();

        // Update timers
        self.wide_timer = (self.wide_timer - dt).max(0.0);
        self.laser_timer = (self.laser_timer - dt).max(0.0);
        self.slow_timer = (self.slow_timer - dt).max(0.0);
        self.laser_cd = (self.laser_cd - dt).max(0.0);
        self.paddle_w = if self.wide_timer > 0.0 { 148.0 } else { 104.0 };

        // Paddle control (keyboard + pointer/touch drag)
        let paddle_spd = 460.0;
        if input.key_held("ArrowLeft") || input.key_held("a") {
            self.paddle_x -= paddle_spd * dt;
        }
        if input.key_held("ArrowRight") || input.key_held("d") {
            self.paddle_x += paddle_spd * dt;
        }
        if let Some((px, _)) = input.pointer_pos
            && (input.pointer_down || input.pointer_just_down.is_some())
        {
            self.paddle_x = px;
        }
        let half_w = self.paddle_w * 0.5;
        self.paddle_x = self.paddle_x.clamp(half_w + 10.0, WIDTH - half_w - 10.0);

        // Launch or fire lasers
        if input.key_pressed(" ") || input.pointer_just_down.is_some() {
            for b in &mut self.balls {
                b.stuck_to_paddle = false;
            }
            if self.laser_timer > 0.0 && self.laser_cd <= 0.0 {
                self.lasers.push(LaserBolt {
                    x: self.paddle_x - half_w + 12.0,
                    y: HEIGHT - 40.0,
                });
                self.lasers.push(LaserBolt {
                    x: self.paddle_x + half_w - 12.0,
                    y: HEIGHT - 40.0,
                });
                self.laser_cd = 0.3;
                out.sounds.push(SoundCue::Tick);
            }
        }

        // Lasers
        let mut hit_indices = Vec::new();
        for l in &mut self.lasers {
            l.y -= 520.0 * dt;
            for (bi, br) in self.bricks.iter().enumerate() {
                let (bx, by, bw, bh) = Self::brick_rect(br);
                if l.x >= bx && l.x <= bx + bw && l.y >= by && l.y <= by + bh {
                    hit_indices.push(bi);
                    l.y = -100.0;
                    break;
                }
            }
        }
        self.lasers.retain(|l| l.y > 0.0);
        hit_indices.sort_unstable();
        hit_indices.dedup();
        for bi in hit_indices.into_iter().rev() {
            if self.bricks[bi].hp > 0 {
                self.bricks[bi].hp -= 1;
                if self.bricks[bi].hp == 0 {
                    self.bricks.remove(bi);
                    self.score += 50;
                    out.sounds.push(SoundCue::Clear);
                }
            }
        }

        // Capsules
        let paddle_y = HEIGHT - 34.0;
        let mut earned = Vec::new();
        for cap in &mut self.capsules {
            cap.y += cap.vy * dt;
            if cap.y >= paddle_y - 10.0
                && cap.y <= paddle_y + 16.0
                && (cap.x - self.paddle_x).abs() <= half_w + 12.0
            {
                earned.push(cap.kind);
                cap.y = HEIGHT + 50.0;
            }
        }
        self.capsules.retain(|c| c.y < HEIGHT + 20.0);
        for k in earned {
            self.apply_power(k);
            self.score += 75;
            out.sounds.push(SoundCue::PowerUp);
        }

        // Ball simulation with sub-stepping for anti-tunneling
        let slow_mult = if self.slow_timer > 0.0 { 0.68 } else { 1.0 };
        let ball_r = 7.0;
        let mut spawned_caps = Vec::new();
        let mut i = 0;
        while i < self.balls.len() {
            if self.balls[i].stuck_to_paddle {
                self.balls[i].x = self.paddle_x;
                self.balls[i].y = paddle_y - ball_r - 2.0;
                i += 1;
                continue;
            }

            let sub_steps = 3;
            let sdt = (dt * slow_mult) / sub_steps as f64;
            for _ in 0..sub_steps {
                self.balls[i].x += self.balls[i].vx * sdt;
                self.balls[i].y += self.balls[i].vy * sdt;

                if self.balls[i].x < ball_r + 8.0 {
                    self.balls[i].x = ball_r + 8.0;
                    self.balls[i].vx = self.balls[i].vx.abs();
                    out.sounds.push(SoundCue::Bounce);
                } else if self.balls[i].x > WIDTH - ball_r - 8.0 {
                    self.balls[i].x = WIDTH - ball_r - 8.0;
                    self.balls[i].vx = -self.balls[i].vx.abs();
                    out.sounds.push(SoundCue::Bounce);
                }
                if self.balls[i].y < ball_r + 8.0 {
                    self.balls[i].y = ball_r + 8.0;
                    self.balls[i].vy = self.balls[i].vy.abs();
                    out.sounds.push(SoundCue::Bounce);
                }

                // Paddle bounce
                if self.balls[i].vy > 0.0
                    && self.balls[i].y + ball_r >= paddle_y
                    && self.balls[i].y - ball_r <= paddle_y + 14.0
                    && (self.balls[i].x - self.paddle_x).abs() <= half_w + ball_r
                {
                    let offset = ((self.balls[i].x - self.paddle_x) / half_w).clamp(-0.92, 0.92);
                    let spd = (self.balls[i].vx.hypot(self.balls[i].vy)).max(self.base_speed());
                    let ang = -std::f64::consts::FRAC_PI_2 + offset * 1.08;
                    self.balls[i].vx = ang.cos() * spd;
                    self.balls[i].vy = ang.sin() * spd;
                    self.balls[i].y = paddle_y - ball_r - 0.5;
                    if self.catch_active {
                        self.balls[i].stuck_to_paddle = true;
                        self.catch_active = false;
                    }
                    out.sounds.push(SoundCue::Bounce);
                }

                // Brick collision
                let mut hit_idx = None;
                for (bi, br) in self.bricks.iter().enumerate() {
                    let (bx, by, bw, bh) = Self::brick_rect(br);
                    let cx = self.balls[i].x.clamp(bx, bx + bw);
                    let cy = self.balls[i].y.clamp(by, by + bh);
                    let dx = self.balls[i].x - cx;
                    let dy = self.balls[i].y - cy;
                    if dx * dx + dy * dy <= ball_r * ball_r {
                        hit_idx = Some((bi, dx, dy, bx, by, bw, bh));
                        break;
                    }
                }
                if let Some((bi, dx, dy, bx, by, bw, bh)) = hit_idx {
                    if dx.abs() > dy.abs() {
                        self.balls[i].vx = -self.balls[i].vx;
                    } else {
                        self.balls[i].vy = -self.balls[i].vy;
                    }
                    // Ensure minimum vertical angle so ball never gets stuck horizontally
                    if self.balls[i].vy.abs() < 80.0 {
                        self.balls[i].vy = self.balls[i].vy.signum().max(1.0) * 110.0;
                    }
                    if self.bricks[bi].hp > 0 {
                        self.bricks[bi].hp -= 1;
                        if self.bricks[bi].hp == 0 {
                            spawned_caps.push((bx + bw * 0.5, by + bh * 0.5));
                            self.bricks.remove(bi);
                            self.score += 60 + (self.stage as i64 * 10);
                            out.sounds.push(SoundCue::Score);
                        } else {
                            self.score += 20;
                            out.sounds.push(SoundCue::Bounce);
                        }
                    } else {
                        out.sounds.push(SoundCue::Tick);
                    }
                    break;
                }
            }

            if self.balls[i].y > HEIGHT + 24.0 {
                self.balls.remove(i);
            } else {
                i += 1;
            }
        }

        for (cx, cy) in spawned_caps {
            self.maybe_spawn_capsule(cx, cy);
        }

        if self.balls.is_empty() {
            self.lives = self.lives.saturating_sub(1);
            if self.lives == 0 {
                self.status = GameStatus::Lost {
                    summary: format!("Cleared {} stage(s).", self.stage),
                    score: Some(self.score),
                };
                return out.with_sound(SoundCue::Defeat);
            }
            self.spawn_ball_on_paddle();
            out.sounds.push(SoundCue::Invalid);
        }

        if self.breakable_remaining() == 0 {
            self.score += 300;
            if self.stage == 7 {
                self.status = GameStatus::Won {
                    summary: "All 8 Brick Breaker stages cleared!".to_string(),
                    score: Some(self.score),
                    time_ms: None,
                };
                out.sounds.push(SoundCue::Victory);
            } else {
                self.load_stage(self.stage + 1, false);
                out.sounds.push(SoundCue::PowerUp);
            }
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
                self.rng = Rng::from_seed(seed);
                self.load_stage(0, true);
                self.status = GameStatus::Playing;
                TickOutcome::dirty()
            }
            GameCommand::SetDifficulty(d) => {
                self.difficulty = d;
                self.load_stage(0, true);
                self.status = GameStatus::Ready;
                TickOutcome::dirty()
            }
            _ => TickOutcome::clean(),
        }
    }

    fn render(&self) -> SceneFrame {
        let mut frame = SceneFrame::new(WIDTH, HEIGHT, "#101318");
        frame.round_rect(
            8.0,
            8.0,
            WIDTH - 16.0,
            HEIGHT - 16.0,
            6.0,
            Some("#141920"),
            Some("#2d3542"),
            1.5,
        );

        for br in &self.bricks {
            let (bx, by, bw, bh) = Self::brick_rect(br);
            let stroke = if br.hp < 0 {
                "#aeb8c4"
            } else if br.hp > 1 {
                "#eef1f4"
            } else {
                "#111316"
            };
            frame.round_rect(
                bx,
                by,
                bw,
                bh,
                3.0,
                Some(br.color),
                Some(stroke),
                if br.hp > 1 { 1.6 } else { 1.0 },
            );
            if br.hp > 1 {
                frame.text(
                    bx + bw * 0.5,
                    by + bh * 0.54,
                    br.hp.to_string(),
                    "#111316",
                    11.0,
                    true,
                    TextAlign::Center,
                );
            }
        }

        for cap in &self.capsules {
            let (lbl, col) = cap.kind.label();
            frame.round_rect(
                cap.x - 16.0,
                cap.y - 9.0,
                32.0,
                18.0,
                8.0,
                Some(col),
                Some("#111316"),
                1.2,
            );
            frame.text(
                cap.x,
                cap.y + 0.5,
                lbl,
                "#111316",
                10.0,
                true,
                TextAlign::Center,
            );
        }

        for l in &self.lasers {
            frame.fill_rect(l.x - 2.0, l.y - 10.0, 4.0, 16.0, "#f6a728");
        }

        // Paddle
        let py = HEIGHT - 34.0;
        let pcol = if self.laser_timer > 0.0 {
            "#e65245"
        } else if self.catch_active {
            "#c29248"
        } else {
            "#eef1f4"
        };
        frame.round_rect(
            self.paddle_x - self.paddle_w * 0.5,
            py,
            self.paddle_w,
            12.0,
            6.0,
            Some(pcol),
            Some("#111316"),
            1.0,
        );

        // Balls
        for b in &self.balls {
            frame.circle(b.x, b.y, 7.0, Some("#f6a728"), Some("#fff0d4"), 1.2);
        }

        frame.hud = HudSnapshot {
            metrics: vec![
                HudMetric {
                    label: "Score".into(),
                    value: self.score.to_string(),
                    accent: None,
                },
                HudMetric {
                    label: "Stage".into(),
                    value: format!("{}/8", self.stage + 1),
                    accent: None,
                },
                HudMetric {
                    label: "Lives".into(),
                    value: self.lives.to_string(),
                    accent: None,
                },
                HudMetric {
                    label: "Bricks".into(),
                    value: self.breakable_remaining().to_string(),
                    accent: None,
                },
            ],
            status_banner: Some(if self.balls.iter().any(|b| b.stuck_to_paddle) {
                "Press Space or tap/click to launch the ball.".to_string()
            } else {
                "Drag paddle or use A/D / Arrows. Catch capsules for upgrades.".to_string()
            }),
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
    fn all_eight_stages_have_breakable_bricks() {
        let mut g = BrickBreakerGame::new(&GameConfig::default(), 1);
        for st in 0..8 {
            g.load_stage(st, false);
            assert!(g.breakable_remaining() >= 20);
        }
    }
}
