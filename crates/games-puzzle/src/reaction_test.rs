//! Reaction Test — precision millisecond reflex instrument with 3 challenge modes:
//! Signal Flash (5 rounds + false-start detection), Target Acquisition (15 targets),
//! and Directional Reflex (10 choice prompts).

use playground_core::{
    CardinalDir, GameCommand, GameConfig, GameEngine, GameStatus, HudMetric, HudSnapshot,
    InputFrame, Rng, SceneFrame, SoundCue, TextAlign, TickOutcome,
};

const WIDTH: f64 = 660.0;
const HEIGHT: f64 = 380.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ChallengeMode {
    SignalFlash,
    Targets,
    Directional,
}

impl ChallengeMode {
    fn from_slug(s: &str) -> Self {
        match s {
            "targets" => Self::Targets,
            "directional" => Self::Directional,
            _ => Self::SignalFlash,
        }
    }
    fn slug(self) -> &'static str {
        match self {
            Self::SignalFlash => "flash",
            Self::Targets => "targets",
            Self::Directional => "directional",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Phase {
    Idle,
    Waiting,
    CueActive,
    FalseStart,
    RoundResult,
}

pub struct ReactionTestGame {
    mode: ChallengeMode,
    rng: Rng,
    status: GameStatus,
    phase: Phase,
    delay_left: f64,
    cue_started_ms: f64,
    cue_elapsed_s: f64,
    samples_ms: Vec<u64>,
    false_starts: u32,
    misses: u32,
    target_pos: (f64, f64),
    prompt_dir: CardinalDir,
    last_ms: Option<u64>,
}

impl ReactionTestGame {
    pub fn new(_config: &GameConfig, seed: u64) -> Self {
        Self {
            mode: ChallengeMode::SignalFlash,
            rng: Rng::from_seed(seed),
            status: GameStatus::Playing,
            phase: Phase::Idle,
            delay_left: 0.0,
            cue_started_ms: 0.0,
            cue_elapsed_s: 0.0,
            samples_ms: Vec::new(),
            false_starts: 0,
            misses: 0,
            target_pos: (WIDTH * 0.5, HEIGHT * 0.5),
            prompt_dir: CardinalDir::Up,
            last_ms: None,
        }
    }

    fn reset(&mut self, seed: u64) {
        self.rng = Rng::from_seed(seed);
        self.phase = Phase::Idle;
        self.delay_left = 0.0;
        self.cue_started_ms = 0.0;
        self.cue_elapsed_s = 0.0;
        self.samples_ms.clear();
        self.false_starts = 0;
        self.misses = 0;
        self.last_ms = None;
        self.status = GameStatus::Playing;
    }

    fn target_rounds(&self) -> usize {
        match self.mode {
            ChallengeMode::SignalFlash => 5,
            ChallengeMode::Targets => 15,
            ChallengeMode::Directional => 10,
        }
    }

    fn arm_next_round(&mut self) {
        self.cue_elapsed_s = 0.0;
        match self.mode {
            ChallengeMode::SignalFlash => {
                self.delay_left = 1.4 + self.rng.gen_f64() * 2.8;
                self.phase = Phase::Waiting;
            }
            ChallengeMode::Targets => {
                self.target_pos = (
                    70.0 + self.rng.gen_f64() * (WIDTH - 140.0),
                    70.0 + self.rng.gen_f64() * (HEIGHT - 140.0),
                );
                self.phase = Phase::CueActive;
                self.cue_started_ms = 0.0;
            }
            ChallengeMode::Directional => {
                let dirs = [
                    CardinalDir::Up,
                    CardinalDir::Down,
                    CardinalDir::Left,
                    CardinalDir::Right,
                ];
                self.prompt_dir = *self.rng.choose(&dirs).unwrap();
                self.delay_left = 0.45 + self.rng.gen_f64() * 0.85;
                self.phase = Phase::Waiting;
            }
        }
    }

    fn record_sample(&mut self, ms: u64) -> TickOutcome {
        self.last_ms = Some(ms);
        self.samples_ms.push(ms);
        if self.samples_ms.len() >= self.target_rounds() {
            let avg = self.samples_ms.iter().sum::<u64>() / self.samples_ms.len() as u64;
            let best = self.samples_ms.iter().copied().min().unwrap_or(avg);
            let score = (2000i64
                - avg as i64 * 2
                - self.false_starts as i64 * 50
                - self.misses as i64 * 40)
                .max(100);
            self.status = GameStatus::Won {
                summary: format!(
                    "Average: {avg} ms · Best: {best} ms · False starts: {}",
                    self.false_starts
                ),
                score: Some(score),
                time_ms: Some(avg),
            };
            return TickOutcome::dirty().with_sound(SoundCue::Victory);
        }
        if self.mode == ChallengeMode::Targets {
            self.arm_next_round();
        } else {
            self.phase = Phase::RoundResult;
        }
        TickOutcome::dirty().with_sound(SoundCue::Score)
    }

    fn measured_ms(&self, now_ms: f64) -> u64 {
        if now_ms > 0.0 && self.cue_started_ms > 0.0 && now_ms >= self.cue_started_ms {
            (now_ms - self.cue_started_ms).round().max(1.0) as u64
        } else {
            (self.cue_elapsed_s * 1000.0).round().max(1.0) as u64
        }
    }
}

impl GameEngine for ReactionTestGame {
    fn metadata_id(&self) -> &'static str {
        "reaction-test"
    }

    fn is_realtime(&self) -> bool {
        true
    }

    fn tick(&mut self, dt_seconds: f64, input: &InputFrame) -> TickOutcome {
        if !self.status.is_playing() {
            return TickOutcome::clean();
        }
        let dt = dt_seconds.clamp(0.0, 0.05);
        let mut out = TickOutcome::clean();

        if self.phase == Phase::Waiting {
            self.delay_left -= dt;
            if self.delay_left <= 0.0 {
                self.phase = Phase::CueActive;
                self.cue_started_ms = input.now_ms;
                self.cue_elapsed_s = 0.0;
                out.dirty = true;
                out.sounds.push(SoundCue::Tick);
            }
        } else if self.phase == Phase::CueActive {
            self.cue_elapsed_s += dt;
            if self.cue_started_ms == 0.0 && input.now_ms > 0.0 {
                self.cue_started_ms = input.now_ms;
            }
        }

        let action_tap = input.pointer_just_down.is_some()
            || input.key_pressed(" ")
            || input.key_pressed("Enter");
        match self.mode {
            ChallengeMode::SignalFlash => {
                if action_tap {
                    match self.phase {
                        Phase::Idle | Phase::FalseStart | Phase::RoundResult => {
                            self.arm_next_round();
                            out.dirty = true;
                        }
                        Phase::Waiting => {
                            self.false_starts += 1;
                            self.phase = Phase::FalseStart;
                            out.dirty = true;
                            out.sounds.push(SoundCue::Invalid);
                        }
                        Phase::CueActive => {
                            let ms = self.measured_ms(input.now_ms);
                            return self.record_sample(ms);
                        }
                    }
                }
            }
            ChallengeMode::Targets => {
                if self.phase == Phase::Idle && action_tap {
                    self.arm_next_round();
                    out.dirty = true;
                } else if self.phase == Phase::CueActive
                    && let Some((px, py, _)) = input.pointer_just_down
                {
                    if (px - self.target_pos.0).hypot(py - self.target_pos.1) <= 32.0 {
                        let ms = self.measured_ms(input.now_ms);
                        return self.record_sample(ms);
                    }
                    self.misses += 1;
                    out.dirty = true;
                    out.sounds.push(SoundCue::Invalid);
                }
            }
            ChallengeMode::Directional => {
                if matches!(
                    self.phase,
                    Phase::Idle | Phase::FalseStart | Phase::RoundResult
                ) && action_tap
                {
                    self.arm_next_round();
                    out.dirty = true;
                } else if let Some(dir) = input.pressed_dir() {
                    if self.phase == Phase::Waiting {
                        self.false_starts += 1;
                        self.phase = Phase::FalseStart;
                        out.dirty = true;
                        out.sounds.push(SoundCue::Invalid);
                    } else if self.phase == Phase::CueActive {
                        if dir == self.prompt_dir {
                            let ms = self.measured_ms(input.now_ms);
                            return self.record_sample(ms);
                        }
                        self.false_starts += 1;
                        out.dirty = true;
                        out.sounds.push(SoundCue::Invalid);
                    }
                }
            }
        }
        out
    }

    fn apply_command(&mut self, cmd: GameCommand) -> TickOutcome {
        match cmd {
            GameCommand::Restart(seed) => {
                self.reset(seed);
                TickOutcome::dirty()
            }
            GameCommand::Custom(s) => {
                if let Some(v) = s.strip_prefix("variant:") {
                    self.mode = ChallengeMode::from_slug(v);
                    let seed = self.rng.next_u64();
                    self.reset(seed);
                }
                TickOutcome::dirty()
            }
            _ => TickOutcome::clean(),
        }
    }

    fn render(&self) -> SceneFrame {
        let bg = match self.phase {
            Phase::Waiting => "#4a1f1e",
            Phase::CueActive if self.mode == ChallengeMode::SignalFlash => "#165c42",
            Phase::FalseStart => "#5c3b12",
            _ => "#14181f",
        };
        let mut frame = SceneFrame::new(WIDTH, HEIGHT, bg);
        frame.round_rect(
            12.0,
            12.0,
            WIDTH - 24.0,
            HEIGHT - 24.0,
            10.0,
            None,
            Some("rgba(255,255,255,0.14)"),
            1.5,
        );

        match (self.mode, self.phase) {
            (ChallengeMode::Targets, Phase::CueActive) => {
                let (tx, ty) = self.target_pos;
                frame.circle(tx, ty, 30.0, Some("#e65245"), Some("#eef1f4"), 2.0);
                frame.circle(tx, ty, 19.0, Some("#eef1f4"), None, 0.0);
                frame.circle(tx, ty, 9.0, Some("#e65245"), None, 0.0);
            }
            (ChallengeMode::Directional, Phase::CueActive) => {
                let arrow = match self.prompt_dir {
                    CardinalDir::Up => "▲ UP",
                    CardinalDir::Down => "▼ DOWN",
                    CardinalDir::Left => "◄ LEFT",
                    CardinalDir::Right => "► RIGHT",
                };
                frame.text(
                    WIDTH * 0.5,
                    HEIGHT * 0.48,
                    arrow,
                    "#2ac084",
                    54.0,
                    true,
                    TextAlign::Center,
                );
                frame.text(
                    WIDTH * 0.5,
                    HEIGHT * 0.66,
                    "Press matching Arrow / WASD key",
                    "#c6d0dd",
                    15.0,
                    false,
                    TextAlign::Center,
                );
            }
            (_, Phase::Idle) => {
                let title = match self.mode {
                    ChallengeMode::SignalFlash => "Signal Flash (5 Rounds)",
                    ChallengeMode::Targets => "Target Acquisition (15 Targets)",
                    ChallengeMode::Directional => "Directional Reflex (10 Prompts)",
                };
                frame.text(
                    WIDTH * 0.5,
                    HEIGHT * 0.44,
                    title,
                    "#eef1f4",
                    26.0,
                    true,
                    TextAlign::Center,
                );
                frame.text(
                    WIDTH * 0.5,
                    HEIGHT * 0.56,
                    "Click anywhere or press Space to begin",
                    "#9aa4b2",
                    16.0,
                    false,
                    TextAlign::Center,
                );
            }
            (_, Phase::Waiting) => {
                frame.text(
                    WIDTH * 0.5,
                    HEIGHT * 0.48,
                    "Wait for cue...",
                    "#ffd8d5",
                    32.0,
                    true,
                    TextAlign::Center,
                );
            }
            (ChallengeMode::SignalFlash, Phase::CueActive) => {
                frame.text(
                    WIDTH * 0.5,
                    HEIGHT * 0.48,
                    "CLICK / SPACE NOW!",
                    "#e7fff5",
                    38.0,
                    true,
                    TextAlign::Center,
                );
            }
            (_, Phase::FalseStart) => {
                frame.text(
                    WIDTH * 0.5,
                    HEIGHT * 0.45,
                    "Too early!",
                    "#ffdfa0",
                    30.0,
                    true,
                    TextAlign::Center,
                );
                frame.text(
                    WIDTH * 0.5,
                    HEIGHT * 0.58,
                    "Click or press Space to retry round",
                    "#e0d0b0",
                    15.0,
                    false,
                    TextAlign::Center,
                );
            }
            (_, Phase::RoundResult) => {
                let ms = self.last_ms.unwrap_or(0);
                frame.text(
                    WIDTH * 0.5,
                    HEIGHT * 0.44,
                    format!("{ms} ms"),
                    "#2ac084",
                    48.0,
                    true,
                    TextAlign::Center,
                );
                frame.text(
                    WIDTH * 0.5,
                    HEIGHT * 0.60,
                    "Click or press Space for next round",
                    "#9aa4b2",
                    15.0,
                    false,
                    TextAlign::Center,
                );
            }
        }

        let avg = if self.samples_ms.is_empty() {
            "—".to_string()
        } else {
            format!(
                "{} ms",
                self.samples_ms.iter().sum::<u64>() / self.samples_ms.len() as u64
            )
        };
        let best = self
            .samples_ms
            .iter()
            .copied()
            .min()
            .map(|b| format!("{b} ms"))
            .unwrap_or_else(|| "—".to_string());

        frame.hud = HudSnapshot {
            metrics: vec![
                HudMetric {
                    label: "Round".into(),
                    value: format!("{}/{}", self.samples_ms.len(), self.target_rounds()),
                    accent: None,
                },
                HudMetric {
                    label: "Average".into(),
                    value: avg,
                    accent: None,
                },
                HudMetric {
                    label: "Best".into(),
                    value: best,
                    accent: None,
                },
                HudMetric {
                    label: "Errors".into(),
                    value: (self.false_starts + self.misses).to_string(),
                    accent: None,
                },
            ],
            variant_label: Some("Challenge".into()),
            variants: vec![
                ("flash".into(), "Signal Flash".into()),
                ("targets".into(), "Target Acquisition".into()),
                ("directional".into(), "Directional Reflex".into()),
            ],
            active_variant: Some(self.mode.slug().into()),
            status_banner: Some(
                "Precision timing via performance.now(). Avoid false starts.".into(),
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
    fn false_start_is_detected() {
        let mut g = ReactionTestGame::new(&GameConfig::default(), 1);
        g.arm_next_round();
        let mut inp = InputFrame::default();
        inp.keys_pressed.push(" ".into());
        g.tick(0.01, &inp);
        assert_eq!(g.phase, Phase::FalseStart);
        assert_eq!(g.false_starts, 1);
    }
}
