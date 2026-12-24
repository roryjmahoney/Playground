//! Paddle Duel — single-player vs calibrated predictive AI and shared-screen Local 2P
//! (separate keyboard controls + dual multi-touch halves on mobile/tablet).

use playground_core::{
    Difficulty, GameCommand, GameConfig, GameEngine, GameMode, GameStatus, HudMetric, HudSnapshot,
    InputFrame, Rng, SceneFrame, SoundCue, TextAlign, TickOutcome,
};

const WIDTH: f64 = 680.0;
const HEIGHT: f64 = 420.0;
const PADDLE_H: f64 = 78.0;
const PADDLE_W: f64 = 12.0;
const LEFT_X: f64 = 24.0;
const RIGHT_X: f64 = WIDTH - 24.0 - PADDLE_W;

pub struct PaddleDuelGame {
    mode: GameMode,
    difficulty: Difficulty,
    target_score: u32,
    rng: Rng,
    status: GameStatus,
    p1_y: f64,
    p2_y: f64,
    p1_vy: f64,
    p2_vy: f64,
    ball_x: f64,
    ball_y: f64,
    ball_vx: f64,
    ball_vy: f64,
    score1: u32,
    score2: u32,
    rally: u32,
    bumper_arena: bool,
    ai_aim_error: f64,
}

impl PaddleDuelGame {
    pub fn new(config: &GameConfig, seed: u64) -> Self {
        let mut g = Self {
            mode: if config.mode == GameMode::Local2P {
                GameMode::Local2P
            } else {
                GameMode::VsComputer
            },
            difficulty: config.difficulty,
            target_score: 7,
            rng: Rng::from_seed(seed),
            status: GameStatus::Ready,
            p1_y: HEIGHT * 0.5,
            p2_y: HEIGHT * 0.5,
            p1_vy: 0.0,
            p2_vy: 0.0,
            ball_x: WIDTH * 0.5,
            ball_y: HEIGHT * 0.5,
            ball_vx: 300.0,
            ball_vy: 120.0,
            score1: 0,
            score2: 0,
            rally: 0,
            bumper_arena: false,
            ai_aim_error: 0.0,
        };
        g.serve(true);
        g
    }

    fn reset(&mut self, seed: u64, start: bool) {
        self.rng = Rng::from_seed(seed);
        self.score1 = 0;
        self.score2 = 0;
        self.p1_y = HEIGHT * 0.5;
        self.p2_y = HEIGHT * 0.5;
        self.rally = 0;
        let to_right = self.rng.gen_bool(0.5);
        self.serve(to_right);
        self.status = if start {
            GameStatus::Playing
        } else {
            GameStatus::Ready
        };
    }

    fn serve(&mut self, to_right: bool) {
        self.ball_x = WIDTH * 0.5;
        self.ball_y = HEIGHT * 0.5;
        let angle = (self.rng.gen_f64() - 0.5) * 0.9;
        let spd = 320.0;
        self.ball_vx = if to_right { spd } else { -spd } * angle.cos();
        self.ball_vy = spd * angle.sin();
        self.rally = 0;
        let err_span = match self.difficulty {
            Difficulty::Easy => 48.0,
            Difficulty::Normal => 26.0,
            Difficulty::Hard => 12.0,
            Difficulty::Expert => 3.0,
        };
        self.ai_aim_error = (self.rng.gen_f64() - 0.5) * 2.0 * err_span;
    }

    fn predict_ball_y_at_right(&self) -> f64 {
        if self.ball_vx <= 0.0 {
            return HEIGHT * 0.5;
        }
        let t = ((RIGHT_X - self.ball_x) / self.ball_vx).max(0.0);
        let mut y = self.ball_y + self.ball_vy * t;
        let span = HEIGHT - 20.0;
        let mut m = (y - 10.0) % (span * 2.0);
        if m < 0.0 {
            m += span * 2.0;
        }
        y = if m > span { span * 2.0 - m } else { m } + 10.0;
        y + self.ai_aim_error
    }
}

impl GameEngine for PaddleDuelGame {
    fn metadata_id(&self) -> &'static str {
        "paddle-duel"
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

        let p_spd = 360.0;
        let old1 = self.p1_y;
        let old2 = self.p2_y;

        // Player 1 keyboard (W/S, or Up/Down when VsComputer)
        let p1_up =
            input.key_held("w") || (self.mode == GameMode::VsComputer && input.key_held("ArrowUp"));
        let p1_dn = input.key_held("s")
            || (self.mode == GameMode::VsComputer && input.key_held("ArrowDown"));
        if p1_up {
            self.p1_y -= p_spd * dt;
        }
        if p1_dn {
            self.p1_y += p_spd * dt;
        }

        // Dual multi-touch zones or mouse drag
        if !input.touches.is_empty() {
            for &(tx, ty) in &input.touches {
                if tx < WIDTH * 0.5 {
                    self.p1_y = ty;
                } else if self.mode == GameMode::Local2P {
                    self.p2_y = ty;
                }
            }
        } else if input.pointer_down
            && let Some((px, py)) = input.pointer_pos
        {
            if px < WIDTH * 0.5 || self.mode == GameMode::VsComputer {
                self.p1_y = py;
            } else {
                self.p2_y = py;
            }
        }

        if self.mode == GameMode::Local2P {
            if input.key_held("ArrowUp") {
                self.p2_y -= p_spd * dt;
            }
            if input.key_held("ArrowDown") {
                self.p2_y += p_spd * dt;
            }
        } else {
            let ai_spd = match self.difficulty {
                Difficulty::Easy => 195.0,
                Difficulty::Normal => 270.0,
                Difficulty::Hard => 345.0,
                Difficulty::Expert => 420.0,
            };
            let target = self.predict_ball_y_at_right();
            let diff = target - self.p2_y;
            self.p2_y += diff.clamp(-ai_spd * dt, ai_spd * dt);
        }

        self.p1_y = self
            .p1_y
            .clamp(PADDLE_H * 0.5 + 8.0, HEIGHT - PADDLE_H * 0.5 - 8.0);
        self.p2_y = self
            .p2_y
            .clamp(PADDLE_H * 0.5 + 8.0, HEIGHT - PADDLE_H * 0.5 - 8.0);
        self.p1_vy = (self.p1_y - old1) / dt.max(0.001);
        self.p2_vy = (self.p2_y - old2) / dt.max(0.001);

        // Move ball
        let r = 8.0;
        self.ball_x += self.ball_vx * dt;
        self.ball_y += self.ball_vy * dt;

        if self.ball_y < r + 6.0 {
            self.ball_y = r + 6.0;
            self.ball_vy = self.ball_vy.abs();
            out.sounds.push(SoundCue::Bounce);
        } else if self.ball_y > HEIGHT - r - 6.0 {
            self.ball_y = HEIGHT - r - 6.0;
            self.ball_vy = -self.ball_vy.abs();
            out.sounds.push(SoundCue::Bounce);
        }

        // Optional center bumper
        if self.bumper_arena {
            let bx = WIDTH * 0.5;
            let by = HEIGHT * 0.5;
            let dx = self.ball_x - bx;
            let dy = self.ball_y - by;
            let dist = dx.hypot(dy);
            let min_d = 26.0 + r;
            if dist < min_d && dist > 0.001 {
                let nx = dx / dist;
                let ny = dy / dist;
                let dot = self.ball_vx * nx + self.ball_vy * ny;
                if dot < 0.0 {
                    self.ball_vx -= 2.0 * dot * nx;
                    self.ball_vy -= 2.0 * dot * ny;
                    self.ball_x = bx + nx * min_d;
                    self.ball_y = by + ny * min_d;
                    out.sounds.push(SoundCue::Tick);
                }
            }
        }

        // Left paddle collision
        if self.ball_vx < 0.0
            && self.ball_x - r <= LEFT_X + PADDLE_W
            && self.ball_x + r >= LEFT_X
            && (self.ball_y - self.p1_y).abs() <= PADDLE_H * 0.5 + r
        {
            self.rally += 1;
            let spd = (self.ball_vx.hypot(self.ball_vy) * 1.045).min(680.0);
            let off = ((self.ball_y - self.p1_y) / (PADDLE_H * 0.5)).clamp(-0.9, 0.9);
            let spin = (self.p1_vy * 0.14).clamp(-110.0, 110.0);
            self.ball_vx = (spd * off.acos().sin().max(0.62)).abs();
            self.ball_vy = off * spd * 0.72 + spin;
            self.ball_x = LEFT_X + PADDLE_W + r + 0.5;
            out.sounds.push(SoundCue::Bounce);
            // Refresh AI error gently per return
            let err_span = match self.difficulty {
                Difficulty::Easy => 48.0,
                Difficulty::Normal => 26.0,
                Difficulty::Hard => 12.0,
                Difficulty::Expert => 3.0,
            };
            self.ai_aim_error = (self.rng.gen_f64() - 0.5) * 2.0 * err_span;
        }

        // Right paddle collision
        if self.ball_vx > 0.0
            && self.ball_x + r >= RIGHT_X
            && self.ball_x - r <= RIGHT_X + PADDLE_W
            && (self.ball_y - self.p2_y).abs() <= PADDLE_H * 0.5 + r
        {
            self.rally += 1;
            let spd = (self.ball_vx.hypot(self.ball_vy) * 1.045).min(680.0);
            let off = ((self.ball_y - self.p2_y) / (PADDLE_H * 0.5)).clamp(-0.9, 0.9);
            let spin = (self.p2_vy * 0.14).clamp(-110.0, 110.0);
            self.ball_vx = -(spd * off.acos().sin().max(0.62)).abs();
            self.ball_vy = off * spd * 0.72 + spin;
            self.ball_x = RIGHT_X - r - 0.5;
            out.sounds.push(SoundCue::Bounce);
        }

        // Scoring
        if self.ball_x < -12.0 {
            self.score2 += 1;
            out.sounds.push(SoundCue::Score);
            if self.score2 >= self.target_score {
                self.status = if self.mode == GameMode::Local2P {
                    GameStatus::Won {
                        summary: format!("Player 2 wins {}–{}!", self.score2, self.score1),
                        score: Some(self.score2 as i64),
                        time_ms: None,
                    }
                } else {
                    GameStatus::Lost {
                        summary: format!("AI wins {}–{}.", self.score2, self.score1),
                        score: Some(self.score1 as i64),
                    }
                };
            } else {
                self.serve(true);
            }
        } else if self.ball_x > WIDTH + 12.0 {
            self.score1 += 1;
            out.sounds.push(SoundCue::Score);
            if self.score1 >= self.target_score {
                self.status = GameStatus::Won {
                    summary: format!(
                        "{} wins {}–{}!",
                        if self.mode == GameMode::Local2P {
                            "Player 1"
                        } else {
                            "You"
                        },
                        self.score1,
                        self.score2
                    ),
                    score: Some(self.score1 as i64),
                    time_ms: None,
                };
            } else {
                self.serve(false);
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
                self.reset(seed, true);
                TickOutcome::dirty()
            }
            GameCommand::SetDifficulty(d) => {
                self.difficulty = d;
                let s = self.rng.next_u64();
                self.reset(s, false);
                TickOutcome::dirty()
            }
            GameCommand::SetMode(m) => {
                self.mode = if m == GameMode::Local2P {
                    GameMode::Local2P
                } else {
                    GameMode::VsComputer
                };
                let s = self.rng.next_u64();
                self.reset(s, false);
                TickOutcome::dirty()
            }
            GameCommand::Custom(s) => {
                if let Some(v) = s.strip_prefix("variant:") {
                    self.bumper_arena = v == "bumper";
                    let seed = self.rng.next_u64();
                    self.reset(seed, false);
                }
                TickOutcome::dirty()
            }
            _ => TickOutcome::clean(),
        }
    }

    fn render(&self) -> SceneFrame {
        let mut frame = SceneFrame::new(WIDTH, HEIGHT, "#101318");
        frame.round_rect(
            6.0,
            6.0,
            WIDTH - 12.0,
            HEIGHT - 12.0,
            6.0,
            Some("#141820"),
            Some("#2f3744"),
            1.5,
        );
        frame.commands.push(playground_core::DrawCmd::Line {
            x1: WIDTH * 0.5,
            y1: 12.0,
            x2: WIDTH * 0.5,
            y2: HEIGHT - 12.0,
            color: "rgba(255,255,255,0.16)".to_string(),
            line_width: 2.0,
            dashed: true,
        });
        if self.bumper_arena {
            frame.circle(
                WIDTH * 0.5,
                HEIGHT * 0.5,
                26.0,
                Some("#252d39"),
                Some("#f6a728"),
                2.0,
            );
        }

        // Score backdrop digits
        frame.text(
            WIDTH * 0.25,
            62.0,
            self.score1.to_string(),
            "rgba(238,241,244,0.28)",
            52.0,
            true,
            TextAlign::Center,
        );
        frame.text(
            WIDTH * 0.75,
            62.0,
            self.score2.to_string(),
            "rgba(238,241,244,0.28)",
            52.0,
            true,
            TextAlign::Center,
        );

        // Paddles
        frame.round_rect(
            LEFT_X,
            self.p1_y - PADDLE_H * 0.5,
            PADDLE_W,
            PADDLE_H,
            5.0,
            Some("#3aa9e8"),
            None,
            0.0,
        );
        frame.round_rect(
            RIGHT_X,
            self.p2_y - PADDLE_H * 0.5,
            PADDLE_W,
            PADDLE_H,
            5.0,
            Some("#e65245"),
            None,
            0.0,
        );

        // Ball
        frame.circle(
            self.ball_x,
            self.ball_y,
            8.0,
            Some("#f6a728"),
            Some("#fff0d4"),
            1.2,
        );

        frame.hud = HudSnapshot {
            metrics: vec![
                HudMetric {
                    label: "P1".into(),
                    value: self.score1.to_string(),
                    accent: None,
                },
                HudMetric {
                    label: if self.mode == GameMode::Local2P {
                        "P2"
                    } else {
                        "AI"
                    }
                    .into(),
                    value: self.score2.to_string(),
                    accent: None,
                },
                HudMetric {
                    label: "Rally".into(),
                    value: self.rally.to_string(),
                    accent: None,
                },
                HudMetric {
                    label: "Target".into(),
                    value: self.target_score.to_string(),
                    accent: None,
                },
            ],
            variant_label: Some("Court".into()),
            variants: vec![
                ("classic".into(), "Classic Court".into()),
                ("bumper".into(), "Center Bumper".into()),
            ],
            active_variant: Some(
                if self.bumper_arena {
                    "bumper"
                } else {
                    "classic"
                }
                .into(),
            ),
            status_banner: Some(if self.mode == GameMode::Local2P {
                "P1: W/S (or left touch) · P2: Arrows (or right touch)".into()
            } else {
                "First to 7 points wins. Impart spin by sliding on contact.".into()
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
    fn scoring_reaches_victory() {
        let mut g = PaddleDuelGame::new(&GameConfig::default(), 2);
        g.apply_command(GameCommand::Start);
        g.score1 = 6;
        g.ball_x = WIDTH + 20.0;
        g.tick(0.016, &InputFrame::default());
        assert!(matches!(g.status, GameStatus::Won { .. }));
    }
}
