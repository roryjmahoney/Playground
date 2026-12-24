//! Snake — grid movement, buffered input queue, speed ramp, bonus timed nodes,
//! 4 difficulties, and 4 selectable arena layouts.

use std::collections::VecDeque;

use playground_core::{
    CardinalDir, Difficulty, DrawCmd, GameCommand, GameConfig, GameEngine, GameStatus, HudMetric,
    HudSnapshot, InputFrame, Rng, SceneFrame, SoundCue, TextAlign, TickOutcome,
};

const COLS: i32 = 22;
const ROWS: i32 = 18;
const CELL: f64 = 26.0;
const PAD: f64 = 14.0;
const WIDTH: f64 = COLS as f64 * CELL + PAD * 2.0;
const HEIGHT: f64 = ROWS as f64 * CELL + PAD * 2.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArenaLayout {
    OpenWrap,
    WalledVault,
    CrossPillars,
    TwinTunnels,
}

impl ArenaLayout {
    fn from_slug(s: &str) -> Self {
        match s {
            "walled" => Self::WalledVault,
            "cross" => Self::CrossPillars,
            "tunnels" => Self::TwinTunnels,
            _ => Self::OpenWrap,
        }
    }

    fn slug(self) -> &'static str {
        match self {
            Self::OpenWrap => "open",
            Self::WalledVault => "walled",
            Self::CrossPillars => "cross",
            Self::TwinTunnels => "tunnels",
        }
    }

    fn walls(self) -> Vec<(i32, i32)> {
        let mut out = Vec::new();
        match self {
            Self::OpenWrap => {}
            Self::WalledVault => {
                for x in 0..COLS {
                    out.push((x, 0));
                    out.push((x, ROWS - 1));
                }
                for y in 1..ROWS - 1 {
                    out.push((0, y));
                    out.push((COLS - 1, y));
                }
            }
            Self::CrossPillars => {
                for i in 4..8 {
                    out.push((i, 5));
                    out.push((COLS - 1 - i, 5));
                    out.push((i, ROWS - 6));
                    out.push((COLS - 1 - i, ROWS - 6));
                }
                for j in 6..12 {
                    out.push((COLS / 2, j));
                }
            }
            Self::TwinTunnels => {
                for x in 0..COLS {
                    if !(9..=12).contains(&x) {
                        out.push((x, 0));
                        out.push((x, ROWS - 1));
                    }
                }
                for y in 5..ROWS - 5 {
                    out.push((6, y));
                    out.push((COLS - 7, y));
                }
            }
        }
        out
    }
}

pub struct SnakeGame {
    difficulty: Difficulty,
    layout: ArenaLayout,
    colorblind: bool,
    rng: Rng,
    status: GameStatus,
    snake: VecDeque<(i32, i32)>,
    dir: CardinalDir,
    dir_queue: VecDeque<CardinalDir>,
    walls: Vec<(i32, i32)>,
    food: (i32, i32),
    bonus: Option<((i32, i32), f64)>,
    score: i64,
    foods_eaten: u32,
    move_accum: f64,
    elapsed: f64,
}

impl SnakeGame {
    pub fn new(config: &GameConfig, seed: u64) -> Self {
        let mut g = Self {
            difficulty: config.difficulty,
            layout: ArenaLayout::OpenWrap,
            colorblind: config.colorblind_assist,
            rng: Rng::from_seed(seed),
            status: GameStatus::Ready,
            snake: VecDeque::new(),
            dir: CardinalDir::Right,
            dir_queue: VecDeque::new(),
            walls: Vec::new(),
            food: (14, 9),
            bonus: None,
            score: 0,
            foods_eaten: 0,
            move_accum: 0.0,
            elapsed: 0.0,
        };
        g.reset(seed, false);
        g
    }

    fn reset(&mut self, seed: u64, auto_start: bool) {
        self.rng = Rng::from_seed(seed);
        self.walls = self.layout.walls();
        self.snake.clear();
        let cy = ROWS / 2;
        self.snake.push_back((5, cy));
        self.snake.push_back((4, cy));
        self.snake.push_back((3, cy));
        self.dir = CardinalDir::Right;
        self.dir_queue.clear();
        self.bonus = None;
        self.score = 0;
        self.foods_eaten = 0;
        self.move_accum = 0.0;
        self.elapsed = 0.0;
        self.spawn_food();
        self.status = if auto_start {
            GameStatus::Playing
        } else {
            GameStatus::Ready
        };
    }

    fn is_blocked(&self, p: (i32, i32)) -> bool {
        self.walls.contains(&p) || self.snake.contains(&p)
    }

    fn spawn_free_cell(&mut self) -> (i32, i32) {
        for _ in 0..500 {
            let x = self.rng.gen_range_i32(0, COLS);
            let y = self.rng.gen_range_i32(0, ROWS);
            if !self.is_blocked((x, y)) && self.bonus.is_none_or(|(b, _)| b != (x, y)) {
                return (x, y);
            }
        }
        for y in 0..ROWS {
            for x in 0..COLS {
                if !self.is_blocked((x, y)) {
                    return (x, y);
                }
            }
        }
        (0, 0)
    }

    fn spawn_food(&mut self) {
        self.food = self.spawn_free_cell();
    }

    fn step_interval(&self) -> f64 {
        let base = match self.difficulty {
            Difficulty::Easy => 0.165,
            Difficulty::Normal => 0.125,
            Difficulty::Hard => 0.092,
            Difficulty::Expert => 0.068,
        };
        let ramp = (self.foods_eaten as f64 * 0.0028).min(base * 0.48);
        (base - ramp).max(0.042)
    }

    fn enqueue_dir(&mut self, next: CardinalDir) {
        let last_planned = self.dir_queue.back().copied().unwrap_or(self.dir);
        if next != last_planned && next != last_planned.opposite() && self.dir_queue.len() < 2 {
            self.dir_queue.push_back(next);
        }
    }

    fn step_snake(&mut self) -> TickOutcome {
        if let Some(d) = self.dir_queue.pop_front() {
            self.dir = d;
        }
        let Some(&(hx, hy)) = self.snake.front() else {
            return TickOutcome::clean();
        };
        let (dx, dy) = self.dir.delta();
        let mut nx = hx + dx;
        let mut ny = hy + dy;

        if matches!(
            self.layout,
            ArenaLayout::OpenWrap | ArenaLayout::CrossPillars | ArenaLayout::TwinTunnels
        ) {
            if nx < 0 {
                nx = COLS - 1;
            } else if nx >= COLS {
                nx = 0;
            }
            if ny < 0 {
                ny = ROWS - 1;
            } else if ny >= ROWS {
                ny = 0;
            }
        } else if !(0..COLS).contains(&nx) || !(0..ROWS).contains(&ny) {
            self.status = GameStatus::Lost {
                summary: format!("Wall collision at length {}.", self.snake.len()),
                score: Some(self.score),
            };
            return TickOutcome::dirty().with_sound(SoundCue::Defeat);
        }

        if self.walls.contains(&(nx, ny)) {
            self.status = GameStatus::Lost {
                summary: format!("Barrier impact at length {}.", self.snake.len()),
                score: Some(self.score),
            };
            return TickOutcome::dirty().with_sound(SoundCue::Defeat);
        }

        let ate_food = (nx, ny) == self.food;
        let ate_bonus = self.bonus.is_some_and(|(bp, _)| bp == (nx, ny));

        // Tail vacates on non-eating move
        let hits_body = if ate_food || ate_bonus {
            self.snake.contains(&(nx, ny))
        } else {
            self.snake
                .iter()
                .take(self.snake.len().saturating_sub(1))
                .any(|&p| p == (nx, ny))
        };

        if hits_body {
            self.status = GameStatus::Lost {
                summary: format!("Self collision at length {}.", self.snake.len()),
                score: Some(self.score),
            };
            return TickOutcome::dirty().with_sound(SoundCue::Defeat);
        }

        self.snake.push_front((nx, ny));
        let mut out = TickOutcome::dirty();

        if ate_food {
            self.foods_eaten += 1;
            let mult = match self.difficulty {
                Difficulty::Easy => 10,
                Difficulty::Normal => 15,
                Difficulty::Hard => 20,
                Difficulty::Expert => 25,
            };
            self.score += mult;
            out.sounds.push(SoundCue::Score);
            if self.snake.len() >= (COLS * ROWS) as usize - self.walls.len() {
                self.status = GameStatus::Won {
                    summary: "Arena completely filled!".to_string(),
                    score: Some(self.score),
                    time_ms: Some((self.elapsed * 1000.0) as u64),
                };
                out.sounds.push(SoundCue::Victory);
                return out;
            }
            self.spawn_food();
            if self.foods_eaten.is_multiple_of(5) && self.bonus.is_none() {
                let bp = self.spawn_free_cell();
                self.bonus = Some((bp, 7.0));
            }
        } else if ate_bonus {
            self.score += 50;
            self.bonus = None;
            out.sounds.push(SoundCue::PowerUp);
        } else {
            self.snake.pop_back();
        }
        out
    }
}

impl GameEngine for SnakeGame {
    fn metadata_id(&self) -> &'static str {
        "snake"
    }

    fn is_realtime(&self) -> bool {
        true
    }

    fn tick(&mut self, dt_seconds: f64, input: &InputFrame) -> TickOutcome {
        if let Some(dir) = input.pressed_dir() {
            if matches!(self.status, GameStatus::Ready) {
                self.status = GameStatus::Playing;
            }
            self.enqueue_dir(dir);
        }
        if input.key_pressed("r") {
            let s = self.rng.next_u64();
            self.reset(s, true);
            return TickOutcome::dirty();
        }
        if !self.status.is_playing() {
            return TickOutcome::clean();
        }

        let dt = dt_seconds.clamp(0.0, 0.05);
        self.elapsed += dt;
        self.move_accum += dt;

        if let Some((_, ref mut timer)) = self.bonus {
            *timer -= dt;
            if *timer <= 0.0 {
                self.bonus = None;
            }
        }

        let interval = self.step_interval();
        let mut out = TickOutcome::clean();
        while self.move_accum >= interval && self.status.is_playing() {
            self.move_accum -= interval;
            let step_out = self.step_snake();
            out.dirty |= step_out.dirty;
            out.sounds.extend(step_out.sounds);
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
            GameCommand::SetColorblind(cb) => {
                self.colorblind = cb;
                TickOutcome::dirty()
            }
            GameCommand::Custom(s) => {
                if let Some(slug) = s.strip_prefix("variant:") {
                    self.layout = ArenaLayout::from_slug(slug);
                    let seed = self.rng.next_u64();
                    self.reset(seed, false);
                }
                TickOutcome::dirty()
            }
            _ => TickOutcome::clean(),
        }
    }

    fn render(&self) -> SceneFrame {
        let mut frame = SceneFrame::new(WIDTH, HEIGHT, "#121519");
        // Subtle playfield frame
        frame.round_rect(
            PAD,
            PAD,
            COLS as f64 * CELL,
            ROWS as f64 * CELL,
            4.0,
            Some("#171b21"),
            Some("#2d343f"),
            1.5,
        );
        frame.commands.push(DrawCmd::GridLines {
            x: PAD,
            y: PAD,
            w: COLS as f64 * CELL,
            h: ROWS as f64 * CELL,
            cols: COLS as u32,
            rows: ROWS as u32,
            color: "rgba(255,255,255,0.03)".to_string(),
            line_width: 1.0,
        });

        // Arena walls
        for &(wx, wy) in &self.walls {
            let px = PAD + wx as f64 * CELL + 1.0;
            let py = PAD + wy as f64 * CELL + 1.0;
            frame.round_rect(
                px,
                py,
                CELL - 2.0,
                CELL - 2.0,
                3.0,
                Some("#363f4c"),
                Some("#4e5a6b"),
                1.0,
            );
        }

        // Food
        let fx = PAD + self.food.0 as f64 * CELL + CELL * 0.5;
        let fy = PAD + self.food.1 as f64 * CELL + CELL * 0.5;
        frame.circle(fx, fy, CELL * 0.34, Some("#e65245"), Some("#f8a49c"), 1.2);
        if self.colorblind {
            frame.text(fx, fy, "×", "#fff", 12.0, true, TextAlign::Center);
        }

        // Timed bonus node
        if let Some(((bx, by), timer)) = self.bonus {
            let px = PAD + bx as f64 * CELL + CELL * 0.5;
            let py = PAD + by as f64 * CELL + CELL * 0.5;
            let r = CELL * 0.38;
            frame.commands.push(DrawCmd::Polygon {
                points: vec![(px, py - r), (px + r, py), (px, py + r), (px - r, py)],
                fill: Some("#f6a728".to_string()),
                stroke: Some("#ffe0a6".to_string()),
                stroke_width: 1.5,
            });
            frame.text(
                px,
                py,
                format!("{}", timer.ceil() as i32),
                "#111316",
                10.0,
                true,
                TextAlign::Center,
            );
        }

        // Snake body
        let len = self.snake.len().max(1);
        for (i, &(sx, sy)) in self.snake.iter().enumerate() {
            let px = PAD + sx as f64 * CELL + 1.5;
            let py = PAD + sy as f64 * CELL + 1.5;
            let s = CELL - 3.0;
            let color = if i == 0 {
                "#3be09a"
            } else if i % 2 == 0 {
                "#2ac084"
            } else {
                "#209d6b"
            };
            let _ = len;
            frame.round_rect(
                px,
                py,
                s,
                s,
                if i == 0 { 6.0 } else { 4.0 },
                Some(color),
                None,
                0.0,
            );
            if i == 0 {
                let (dx, dy) = self.dir.delta();
                let ex1 = px + s * 0.5 + dx as f64 * 4.5 - dy as f64 * 4.0;
                let ey1 = py + s * 0.5 + dy as f64 * 4.5 + dx as f64 * 4.0;
                let ex2 = px + s * 0.5 + dx as f64 * 4.5 + dy as f64 * 4.0;
                let ey2 = py + s * 0.5 + dy as f64 * 4.5 - dx as f64 * 4.0;
                frame.circle(ex1, ey1, 2.2, Some("#111316"), None, 0.0);
                frame.circle(ex2, ey2, 2.2, Some("#111316"), None, 0.0);
            }
        }

        frame.hud = HudSnapshot {
            metrics: vec![
                HudMetric {
                    label: "Score".to_string(),
                    value: self.score.to_string(),
                    accent: None,
                },
                HudMetric {
                    label: "Length".to_string(),
                    value: self.snake.len().to_string(),
                    accent: None,
                },
                HudMetric {
                    label: "Speed".to_string(),
                    value: format!("{:.1}x", 0.125 / self.step_interval()),
                    accent: None,
                },
            ],
            variant_label: Some("Arena".to_string()),
            variants: vec![
                ("open".to_string(), "Open Wrap".to_string()),
                ("walled".to_string(), "Walled Vault".to_string()),
                ("cross".to_string(), "Cross Pillars".to_string()),
                ("tunnels".to_string(), "Twin Tunnels".to_string()),
            ],
            active_variant: Some(self.layout.slug().to_string()),
            status_banner: Some(match self.layout {
                ArenaLayout::OpenWrap => {
                    "Wrap through edges. Chain nodes for bonus diamonds.".to_string()
                }
                ArenaLayout::WalledVault => {
                    "Solid perimeter walls — zero margin for error.".to_string()
                }
                ArenaLayout::CrossPillars => {
                    "Central circuit obstacles with edge wrap.".to_string()
                }
                ArenaLayout::TwinTunnels => {
                    "Only the top & bottom center gates wrap around.".to_string()
                }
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
    fn food_scoring_and_growth() {
        let mut g = SnakeGame::new(&GameConfig::default(), 42);
        g.apply_command(GameCommand::Start);
        let head = *g.snake.front().unwrap();
        g.food = (head.0 + 1, head.1);
        let init_len = g.snake.len();
        g.step_snake();
        assert_eq!(g.snake.len(), init_len + 1);
        assert!(g.score > 0);
    }

    #[test]
    fn prevents_direct_reversal() {
        let mut g = SnakeGame::new(&GameConfig::default(), 7);
        g.enqueue_dir(CardinalDir::Left);
        assert!(g.dir_queue.is_empty());
        g.enqueue_dir(CardinalDir::Up);
        g.enqueue_dir(CardinalDir::Left);
        assert_eq!(g.dir_queue.len(), 2);
    }

    #[test]
    fn walled_arena_collision_loses() {
        let mut g = SnakeGame::new(&GameConfig::default(), 1);
        g.apply_command(GameCommand::Custom("variant:walled".to_string()));
        g.apply_command(GameCommand::Start);
        for _ in 0..COLS {
            g.step_snake();
            if g.status.is_terminal() {
                break;
            }
        }
        assert!(matches!(g.status, GameStatus::Lost { .. }));
    }
}
