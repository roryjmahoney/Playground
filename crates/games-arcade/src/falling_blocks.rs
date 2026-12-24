//! Falling Blocks — clean dark-slate 10x20 well, 7-bag piece fairness,
//! SRS rotation & wall kicks, hold slot, next-3 preview, ghost landing projection,
//! lock delay with move-reset cap, and back-to-back combo scoring.

use playground_core::{
    Difficulty, DrawCmd, GameCommand, GameConfig, GameEngine, GameStatus, HudMetric, HudSnapshot,
    InputFrame, Rng, SceneFrame, SoundCue, TextAlign, TickOutcome,
};

const COLS: usize = 10;
const ROWS: usize = 20;
const CELL: f64 = 24.0;
const BOARD_X: f64 = 128.0;
const BOARD_Y: f64 = 22.0;
const WIDTH: f64 = 510.0;
const HEIGHT: f64 = ROWS as f64 * CELL + 44.0;

// Piece IDs: 0=I, 1=O, 2=T, 3=S, 4=Z, 5=J, 6=L
const PIECE_COLORS: [&str; 7] = [
    "#3aa9e8", "#f6a728", "#9c8ce0", "#2ac084", "#e65245", "#4c78d8", "#e58939",
];

fn piece_cells(kind: u8, rot: u8) -> [(i32, i32); 4] {
    let base: [(i32, i32); 4] = match kind {
        0 => [(0, 1), (1, 1), (2, 1), (3, 1)], // I
        1 => [(1, 0), (2, 0), (1, 1), (2, 1)], // O
        2 => [(1, 0), (0, 1), (1, 1), (2, 1)], // T
        3 => [(1, 0), (2, 0), (0, 1), (1, 1)], // S
        4 => [(0, 0), (1, 0), (1, 1), (2, 1)], // Z
        5 => [(0, 0), (0, 1), (1, 1), (2, 1)], // J
        _ => [(2, 0), (0, 1), (1, 1), (2, 1)], // L
    };
    if kind == 1 {
        return base;
    }
    let size = if kind == 0 { 3 } else { 2 };
    let mut out = base;
    for _ in 0..(rot % 4) {
        for p in &mut out {
            let (x, y) = *p;
            *p = (size - y, x);
        }
    }
    out
}

pub struct FallingBlocksGame {
    difficulty: Difficulty,
    rng: Rng,
    status: GameStatus,
    grid: [[u8; COLS]; ROWS], // 0=empty, 1..=7=piece color
    bag: Vec<u8>,
    queue: Vec<u8>,
    active_kind: u8,
    active_rot: u8,
    active_x: i32,
    active_y: i32,
    hold: Option<u8>,
    hold_used: bool,
    score: i64,
    lines: u32,
    level: u32,
    combo: i32,
    b2b: bool,
    gravity_accum: f64,
    lock_timer: f64,
    lock_resets: u32,
}

impl FallingBlocksGame {
    pub fn new(config: &GameConfig, seed: u64) -> Self {
        let mut g = Self {
            difficulty: config.difficulty,
            rng: Rng::from_seed(seed),
            status: GameStatus::Ready,
            grid: [[0; COLS]; ROWS],
            bag: Vec::new(),
            queue: Vec::new(),
            active_kind: 0,
            active_rot: 0,
            active_x: 3,
            active_y: 0,
            hold: None,
            hold_used: false,
            score: 0,
            lines: 0,
            level: 1,
            combo: -1,
            b2b: false,
            gravity_accum: 0.0,
            lock_timer: 0.0,
            lock_resets: 0,
        };
        g.reset(seed, false);
        g
    }

    fn base_level(&self) -> u32 {
        match self.difficulty {
            Difficulty::Easy => 1,
            Difficulty::Normal => 2,
            Difficulty::Hard => 5,
            Difficulty::Expert => 8,
        }
    }

    fn reset(&mut self, seed: u64, start: bool) {
        self.rng = Rng::from_seed(seed);
        self.grid = [[0; COLS]; ROWS];
        self.bag.clear();
        self.queue.clear();
        self.hold = None;
        self.hold_used = false;
        self.score = 0;
        self.lines = 0;
        self.level = self.base_level();
        self.combo = -1;
        self.b2b = false;
        self.gravity_accum = 0.0;
        self.lock_timer = 0.0;
        self.lock_resets = 0;
        for _ in 0..4 {
            let p = self.draw_bag();
            self.queue.push(p);
        }
        self.spawn_next();
        self.status = if start {
            GameStatus::Playing
        } else {
            GameStatus::Ready
        };
    }

    fn draw_bag(&mut self) -> u8 {
        if self.bag.is_empty() {
            self.bag = vec![0, 1, 2, 3, 4, 5, 6];
            self.rng.shuffle(&mut self.bag);
        }
        self.bag.pop().unwrap()
    }

    fn spawn_piece(&mut self, kind: u8) -> bool {
        self.active_kind = kind;
        self.active_rot = 0;
        self.active_x = 3;
        self.active_y = 0;
        self.lock_timer = 0.0;
        self.lock_resets = 0;
        self.collides(self.active_x, self.active_y, self.active_rot)
    }

    fn spawn_next(&mut self) {
        let next = self.queue.remove(0);
        let fill = self.draw_bag();
        self.queue.push(fill);
        self.hold_used = false;
        if self.spawn_piece(next) {
            self.status = GameStatus::Lost {
                summary: format!(
                    "Stack topped out at {} lines (Lv {}).",
                    self.lines, self.level
                ),
                score: Some(self.score),
            };
        }
    }

    fn collides(&self, x: i32, y: i32, rot: u8) -> bool {
        for (dx, dy) in piece_cells(self.active_kind, rot) {
            let nx = x + dx;
            let ny = y + dy;
            if nx < 0 || nx >= COLS as i32 || ny >= ROWS as i32 {
                return true;
            }
            if ny >= 0 && self.grid[ny as usize][nx as usize] != 0 {
                return true;
            }
        }
        false
    }

    fn try_move(&mut self, dx: i32, dy: i32) -> bool {
        if !self.collides(self.active_x + dx, self.active_y + dy, self.active_rot) {
            self.active_x += dx;
            self.active_y += dy;
            if dy == 0 && self.lock_resets < 15 && self.is_grounded() {
                self.lock_timer = 0.0;
                self.lock_resets += 1;
            }
            true
        } else {
            false
        }
    }

    fn try_rotate(&mut self, dir: i32) -> bool {
        let next_rot = ((self.active_rot as i32 + dir).rem_euclid(4)) as u8;
        let kicks: [(i32, i32); 5] = if self.active_kind == 0 {
            [(0, 0), (-2, 0), (2, 0), (-1, -1), (1, -1)]
        } else {
            [(0, 0), (-1, 0), (1, 0), (0, -1), (-1, -1)]
        };
        for (kx, ky) in kicks {
            if !self.collides(self.active_x + kx, self.active_y + ky, next_rot) {
                self.active_x += kx;
                self.active_y += ky;
                self.active_rot = next_rot;
                if self.lock_resets < 15 && self.is_grounded() {
                    self.lock_timer = 0.0;
                    self.lock_resets += 1;
                }
                return true;
            }
        }
        false
    }

    fn is_grounded(&self) -> bool {
        self.collides(self.active_x, self.active_y + 1, self.active_rot)
    }

    fn ghost_y(&self) -> i32 {
        let mut gy = self.active_y;
        while !self.collides(self.active_x, gy + 1, self.active_rot) {
            gy += 1;
        }
        gy
    }

    fn lock_piece(&mut self) -> TickOutcome {
        for (dx, dy) in piece_cells(self.active_kind, self.active_rot) {
            let nx = self.active_x + dx;
            let ny = self.active_y + dy;
            if ny >= 0 && ny < ROWS as i32 && nx >= 0 && nx < COLS as i32 {
                self.grid[ny as usize][nx as usize] = self.active_kind + 1;
            }
        }
        let mut cleared = 0u32;
        let mut write = ROWS as i32 - 1;
        for read in (0..ROWS).rev() {
            if self.grid[read].iter().all(|&c| c != 0) {
                cleared += 1;
            } else {
                self.grid[write as usize] = self.grid[read];
                write -= 1;
            }
        }
        while write >= 0 {
            self.grid[write as usize] = [0; COLS];
            write -= 1;
        }

        let mut out = TickOutcome::dirty();
        if cleared > 0 {
            self.combo += 1;
            self.lines += cleared;
            let mut pts = match cleared {
                1 => 100,
                2 => 300,
                3 => 500,
                _ => 800,
            } * self.level as i64;
            if cleared == 4 {
                if self.b2b {
                    pts = (pts * 3) / 2;
                }
                self.b2b = true;
            } else {
                self.b2b = false;
            }
            if self.combo > 0 {
                pts += 50 * self.combo as i64 * self.level as i64;
            }
            self.score += pts;
            self.level = self.base_level() + self.lines / 10;
            out.sounds.push(if cleared == 4 {
                SoundCue::PowerUp
            } else {
                SoundCue::Clear
            });
        } else {
            self.combo = -1;
            out.sounds.push(SoundCue::Move);
        }
        self.spawn_next();
        if matches!(self.status, GameStatus::Lost { .. }) {
            out.sounds.push(SoundCue::Defeat);
        }
        out
    }

    fn do_hold(&mut self) -> bool {
        if self.hold_used {
            return false;
        }
        let current = self.active_kind;
        if let Some(prev) = self.hold.replace(current) {
            self.spawn_piece(prev);
        } else {
            self.spawn_next();
        }
        self.hold_used = true;
        true
    }

    fn drop_interval(&self) -> f64 {
        let lv = self.level.min(20) as f64;
        (0.82 * 0.85_f64.powf(lv - 1.0)).max(0.055)
    }
}

impl GameEngine for FallingBlocksGame {
    fn metadata_id(&self) -> &'static str {
        "falling-blocks"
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

        if (input.key_pressed("ArrowLeft")
            || input.key_pressed("a")
            || input.action_triggered("left"))
            && self.try_move(-1, 0)
        {
            out.dirty = true;
            out.sounds.push(SoundCue::Tick);
        }
        if (input.key_pressed("ArrowRight")
            || input.key_pressed("d")
            || input.action_triggered("right"))
            && self.try_move(1, 0)
        {
            out.dirty = true;
            out.sounds.push(SoundCue::Tick);
        }
        if (input.key_pressed("ArrowUp")
            || input.key_pressed("x")
            || input.action_triggered("rotate_cw"))
            && self.try_rotate(1)
        {
            out.dirty = true;
            out.sounds.push(SoundCue::Tick);
        }
        if (input.key_pressed("z") || input.action_triggered("rotate_ccw")) && self.try_rotate(-1) {
            out.dirty = true;
            out.sounds.push(SoundCue::Tick);
        }
        if (input.key_pressed("c") || input.key_pressed("Shift") || input.action_triggered("hold"))
            && self.do_hold()
        {
            out.dirty = true;
            out.sounds.push(SoundCue::Move);
        }
        if input.key_pressed(" ") || input.action_triggered("drop") {
            let gy = self.ghost_y();
            self.score += (gy - self.active_y).max(0) as i64 * 2;
            self.active_y = gy;
            let locked = self.lock_piece();
            out.dirty = true;
            out.sounds.extend(locked.sounds);
            return out;
        }

        let soft = input.key_held("ArrowDown") || input.key_held("s");
        let interval = if soft {
            (self.drop_interval() * 0.12).max(0.03)
        } else {
            self.drop_interval()
        };
        self.gravity_accum += dt;
        while self.gravity_accum >= interval {
            self.gravity_accum -= interval;
            if self.try_move(0, 1) {
                if soft {
                    self.score += 1;
                }
                out.dirty = true;
            }
        }

        if self.is_grounded() {
            self.lock_timer += dt;
            if self.lock_timer >= 0.45 {
                let locked = self.lock_piece();
                out.dirty = true;
                out.sounds.extend(locked.sounds);
            }
        } else {
            self.lock_timer = 0.0;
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
        let mut frame = SceneFrame::new(WIDTH, HEIGHT, "#101318");
        let bw = COLS as f64 * CELL;
        let bh = ROWS as f64 * CELL;

        // Well
        frame.round_rect(
            BOARD_X - 2.0,
            BOARD_Y - 2.0,
            bw + 4.0,
            bh + 4.0,
            5.0,
            Some("#161a21"),
            Some("#333c4a"),
            2.0,
        );
        frame.commands.push(DrawCmd::GridLines {
            x: BOARD_X,
            y: BOARD_Y,
            w: bw,
            h: bh,
            cols: COLS as u32,
            rows: ROWS as u32,
            color: "rgba(255,255,255,0.04)".to_string(),
            line_width: 1.0,
        });

        // Locked cells
        for (r, row) in self.grid.iter().enumerate() {
            for (c, &v) in row.iter().enumerate() {
                if v > 0 {
                    let px = BOARD_X + c as f64 * CELL + 1.0;
                    let py = BOARD_Y + r as f64 * CELL + 1.0;
                    frame.round_rect(
                        px,
                        py,
                        CELL - 2.0,
                        CELL - 2.0,
                        3.0,
                        Some(PIECE_COLORS[(v - 1) as usize]),
                        Some("#0e1116"),
                        1.0,
                    );
                }
            }
        }

        // Ghost landing
        let gy = self.ghost_y();
        for (dx, dy) in piece_cells(self.active_kind, self.active_rot) {
            let nx = self.active_x + dx;
            let ny = gy + dy;
            if ny >= 0 {
                let px = BOARD_X + nx as f64 * CELL + 1.5;
                let py = BOARD_Y + ny as f64 * CELL + 1.5;
                frame.round_rect(
                    px,
                    py,
                    CELL - 3.0,
                    CELL - 3.0,
                    3.0,
                    None,
                    Some("rgba(238,241,244,0.38)"),
                    1.4,
                );
            }
        }

        // Active piece
        let col = PIECE_COLORS[self.active_kind as usize];
        for (dx, dy) in piece_cells(self.active_kind, self.active_rot) {
            let nx = self.active_x + dx;
            let ny = self.active_y + dy;
            if ny >= 0 {
                let px = BOARD_X + nx as f64 * CELL + 1.0;
                let py = BOARD_Y + ny as f64 * CELL + 1.0;
                frame.round_rect(
                    px,
                    py,
                    CELL - 2.0,
                    CELL - 2.0,
                    3.0,
                    Some(col),
                    Some("#101318"),
                    1.0,
                );
            }
        }

        // Hold box
        frame.round_rect(
            18.0,
            BOARD_Y,
            92.0,
            92.0,
            6.0,
            Some("#171b22"),
            Some("#2d3542"),
            1.2,
        );
        frame.text(
            64.0,
            BOARD_Y + 16.0,
            "HOLD",
            "#8a94a2",
            11.0,
            true,
            TextAlign::Center,
        );
        if let Some(h) = self.hold {
            draw_mini_piece(&mut frame, h, 30.0, BOARD_Y + 34.0, 16.0);
        }

        // Next 3 queue
        frame.round_rect(
            BOARD_X + bw + 18.0,
            BOARD_Y,
            96.0,
            238.0,
            6.0,
            Some("#171b22"),
            Some("#2d3542"),
            1.2,
        );
        frame.text(
            BOARD_X + bw + 66.0,
            BOARD_Y + 16.0,
            "NEXT",
            "#8a94a2",
            11.0,
            true,
            TextAlign::Center,
        );
        for (idx, &k) in self.queue.iter().take(3).enumerate() {
            draw_mini_piece(
                &mut frame,
                k,
                BOARD_X + bw + 32.0,
                BOARD_Y + 36.0 + idx as f64 * 66.0,
                15.0,
            );
        }

        frame.hud = HudSnapshot {
            metrics: vec![
                HudMetric {
                    label: "Score".into(),
                    value: self.score.to_string(),
                    accent: None,
                },
                HudMetric {
                    label: "Lines".into(),
                    value: self.lines.to_string(),
                    accent: None,
                },
                HudMetric {
                    label: "Level".into(),
                    value: self.level.to_string(),
                    accent: None,
                },
            ],
            status_banner: Some(if self.combo > 0 {
                format!("Combo ×{}!", self.combo + 1)
            } else {
                "7-bag fairness · Space hard drop · C hold · Z/Up rotate".to_string()
            }),
            ..Default::default()
        };
        frame
    }

    fn status(&self) -> GameStatus {
        self.status.clone()
    }
}

fn draw_mini_piece(frame: &mut SceneFrame, kind: u8, ox: f64, oy: f64, s: f64) {
    for (dx, dy) in piece_cells(kind, 0) {
        frame.round_rect(
            ox + dx as f64 * s,
            oy + dy as f64 * s,
            s - 2.0,
            s - 2.0,
            2.0,
            Some(PIECE_COLORS[kind as usize]),
            None,
            0.0,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seven_bag_contains_all_distinct_pieces() {
        let mut g = FallingBlocksGame::new(&GameConfig::default(), 123);
        let mut seen = Vec::new();
        g.bag.clear();
        for _ in 0..7 {
            seen.push(g.draw_bag());
        }
        seen.sort();
        assert_eq!(seen, vec![0, 1, 2, 3, 4, 5, 6]);
    }

    #[test]
    fn line_clear_awards_score_and_clears_row() {
        let mut g = FallingBlocksGame::new(&GameConfig::default(), 5);
        g.apply_command(GameCommand::Start);
        for cell in g.grid[ROWS - 1].iter_mut().take(COLS - 1) {
            *cell = 1;
        }
        g.active_kind = 0;
        g.active_rot = 1;
        g.active_x = (COLS as i32) - 3;
        g.active_y = ROWS as i32 - 4;
        g.lock_piece();
        assert!(g.lines >= 1);
        assert!(g.score > 0);
    }
}
