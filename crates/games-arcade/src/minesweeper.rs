//! Minesweeper — guaranteed first-click 3x3 safe opening, flood fill, flagging,
//! chording, 4 board configurations, keyboard support, and color-independent styling.

use playground_core::{
    Difficulty, DrawCmd, GameCommand, GameConfig, GameEngine, GameStatus, HudMetric, HudSnapshot,
    InputFrame, Rng, SceneFrame, SoundCue, TextAlign, TickOutcome, UiActionButton,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CellState {
    Hidden,
    Revealed,
    Flagged,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct BoardCfg {
    cols: usize,
    rows: usize,
    mines: usize,
    label: &'static str,
}

fn config_for(diff: Difficulty, compact: bool) -> BoardCfg {
    if compact {
        return BoardCfg {
            cols: 10,
            rows: 14,
            mines: 22,
            label: "Mobile 10×14",
        };
    }
    match diff {
        Difficulty::Easy => BoardCfg {
            cols: 9,
            rows: 9,
            mines: 10,
            label: "Beginner 9×9",
        },
        Difficulty::Normal => BoardCfg {
            cols: 16,
            rows: 16,
            mines: 40,
            label: "Intermediate 16×16",
        },
        Difficulty::Hard => BoardCfg {
            cols: 22,
            rows: 16,
            mines: 68,
            label: "Advanced 22×16",
        },
        Difficulty::Expert => BoardCfg {
            cols: 30,
            rows: 16,
            mines: 99,
            label: "Expert 30×16",
        },
    }
}

pub struct MinesweeperGame {
    difficulty: Difficulty,
    compact_variant: bool,
    colorblind: bool,
    cfg: BoardCfg,
    rng: Rng,
    status: GameStatus,
    mines: Vec<bool>,
    adj: Vec<u8>,
    state: Vec<CellState>,
    generated: bool,
    flag_mode: bool,
    exploded: Option<usize>,
    cursor: (usize, usize),
    elapsed: f64,
    first_click_time: bool,
}

impl MinesweeperGame {
    pub fn new(config: &GameConfig, seed: u64) -> Self {
        let cfg = config_for(config.difficulty, false);
        let n = cfg.cols * cfg.rows;
        Self {
            difficulty: config.difficulty,
            compact_variant: false,
            colorblind: config.colorblind_assist,
            cfg,
            rng: Rng::from_seed(seed),
            status: GameStatus::Playing,
            mines: vec![false; n],
            adj: vec![0; n],
            state: vec![CellState::Hidden; n],
            generated: false,
            flag_mode: false,
            exploded: None,
            cursor: (cfg.cols / 2, cfg.rows / 2),
            elapsed: 0.0,
            first_click_time: false,
        }
    }

    fn reset(&mut self, seed: u64) {
        self.cfg = config_for(self.difficulty, self.compact_variant);
        let n = self.cfg.cols * self.cfg.rows;
        self.rng = Rng::from_seed(seed);
        self.mines = vec![false; n];
        self.adj = vec![0; n];
        self.state = vec![CellState::Hidden; n];
        self.generated = false;
        self.exploded = None;
        self.cursor = (self.cfg.cols / 2, self.cfg.rows / 2);
        self.elapsed = 0.0;
        self.first_click_time = false;
        self.status = GameStatus::Playing;
    }

    fn idx(&self, x: usize, y: usize) -> usize {
        y * self.cfg.cols + x
    }

    fn neighbors(&self, x: usize, y: usize) -> Vec<(usize, usize)> {
        let mut out = Vec::with_capacity(8);
        let x0 = x.saturating_sub(1);
        let y0 = y.saturating_sub(1);
        let x1 = (x + 1).min(self.cfg.cols - 1);
        let y1 = (y + 1).min(self.cfg.rows - 1);
        for ny in y0..=y1 {
            for nx in x0..=x1 {
                if nx != x || ny != y {
                    out.push((nx, ny));
                }
            }
        }
        out
    }

    fn place_mines_safe(&mut self, safe_x: usize, safe_y: usize) {
        let mut candidates = Vec::new();
        for y in 0..self.cfg.rows {
            for x in 0..self.cfg.cols {
                let dx = x.abs_diff(safe_x);
                let dy = y.abs_diff(safe_y);
                if dx > 1 || dy > 1 {
                    candidates.push(self.idx(x, y));
                }
            }
        }
        self.rng.shuffle(&mut candidates);
        let count = self.cfg.mines.min(candidates.len());
        for i in candidates.into_iter().take(count) {
            self.mines[i] = true;
        }
        for y in 0..self.cfg.rows {
            for x in 0..self.cfg.cols {
                let c = self
                    .neighbors(x, y)
                    .into_iter()
                    .filter(|&(nx, ny)| self.mines[self.idx(nx, ny)])
                    .count() as u8;
                let id = self.idx(x, y);
                self.adj[id] = c;
            }
        }
        self.generated = true;
        self.first_click_time = true;
    }

    fn reveal(&mut self, sx: usize, sy: usize) -> TickOutcome {
        if !self.status.is_playing() {
            return TickOutcome::clean();
        }
        let sid = self.idx(sx, sy);
        if self.state[sid] == CellState::Flagged {
            return TickOutcome::clean();
        }
        if !self.generated {
            self.place_mines_safe(sx, sy);
        }
        if self.state[sid] == CellState::Revealed {
            // Chording!
            return self.chord(sx, sy);
        }

        let mut out = TickOutcome::dirty();
        if self.mines[sid] {
            self.exploded = Some(sid);
            self.state[sid] = CellState::Revealed;
            self.status = GameStatus::Lost {
                summary: "Triggered a mine.".to_string(),
                score: None,
            };
            return out.with_sound(SoundCue::Defeat);
        }

        let mut stack = vec![(sx, sy)];
        let mut revealed_count = 0usize;
        while let Some((x, y)) = stack.pop() {
            let id = self.idx(x, y);
            if self.state[id] != CellState::Hidden {
                continue;
            }
            self.state[id] = CellState::Revealed;
            revealed_count += 1;
            if self.adj[id] == 0 {
                for (nx, ny) in self.neighbors(x, y) {
                    let nid = self.idx(nx, ny);
                    if self.state[nid] == CellState::Hidden && !self.mines[nid] {
                        stack.push((nx, ny));
                    }
                }
            }
        }
        out.sounds.push(if revealed_count > 4 {
            SoundCue::Clear
        } else {
            SoundCue::Move
        });
        self.check_win(&mut out);
        out
    }

    fn chord(&mut self, x: usize, y: usize) -> TickOutcome {
        let id = self.idx(x, y);
        let target = self.adj[id];
        if target == 0 {
            return TickOutcome::clean();
        }
        let neigh = self.neighbors(x, y);
        let flagged = neigh
            .iter()
            .filter(|&&(nx, ny)| self.state[self.idx(nx, ny)] == CellState::Flagged)
            .count() as u8;
        if flagged != target {
            return TickOutcome::clean();
        }
        let mut out = TickOutcome::clean();
        for (nx, ny) in neigh {
            if self.state[self.idx(nx, ny)] == CellState::Hidden {
                let sub = self.reveal(nx, ny);
                out.dirty |= sub.dirty;
                out.sounds.extend(sub.sounds);
                if self.status.is_terminal() {
                    break;
                }
            }
        }
        out
    }

    fn toggle_flag(&mut self, x: usize, y: usize) -> TickOutcome {
        if !self.status.is_playing() {
            return TickOutcome::clean();
        }
        let id = self.idx(x, y);
        match self.state[id] {
            CellState::Hidden => {
                self.state[id] = CellState::Flagged;
                TickOutcome::dirty().with_sound(SoundCue::Tick)
            }
            CellState::Flagged => {
                self.state[id] = CellState::Hidden;
                TickOutcome::dirty().with_sound(SoundCue::Tick)
            }
            CellState::Revealed => TickOutcome::clean(),
        }
    }

    fn check_win(&mut self, out: &mut TickOutcome) {
        let safe_total = self.cfg.cols * self.cfg.rows - self.cfg.mines;
        let revealed = self
            .state
            .iter()
            .filter(|&&s| s == CellState::Revealed)
            .count();
        if revealed >= safe_total {
            for (i, &is_mine) in self.mines.iter().enumerate() {
                if is_mine {
                    self.state[i] = CellState::Flagged;
                }
            }
            let ms = (self.elapsed * 1000.0) as u64;
            self.status = GameStatus::Won {
                summary: format!(
                    "All {} mines isolated in {:.1}s.",
                    self.cfg.mines, self.elapsed
                ),
                score: Some((10_000i64 - ms as i64 / 50).max(100)),
                time_ms: Some(ms),
            };
            out.sounds.push(SoundCue::Victory);
        }
    }

    fn layout_geom(&self) -> (f64, f64, f64, f64) {
        let cell = if self.cfg.cols >= 24 { 26.0 } else { 32.0 };
        let pad = 16.0;
        let w = self.cfg.cols as f64 * cell + pad * 2.0;
        let h = self.cfg.rows as f64 * cell + pad * 2.0;
        (w, h, cell, pad)
    }

    fn flags_placed(&self) -> usize {
        self.state
            .iter()
            .filter(|&&s| s == CellState::Flagged)
            .count()
    }
}

impl GameEngine for MinesweeperGame {
    fn metadata_id(&self) -> &'static str {
        "minesweeper"
    }

    fn is_realtime(&self) -> bool {
        false
    }

    fn tick(&mut self, dt_seconds: f64, input: &InputFrame) -> TickOutcome {
        let mut out = TickOutcome::clean();
        if dt_seconds > 0.0 && self.first_click_time && self.status.is_playing() {
            self.elapsed += dt_seconds;
            out.dirty = true;
        }

        if let Some((px, py, btn)) = input.pointer_just_down {
            let (_, _, cell, pad) = self.layout_geom();
            let gx = ((px - pad) / cell).floor() as isize;
            let gy = ((py - pad) / cell).floor() as isize;
            if gx >= 0 && gx < self.cfg.cols as isize && gy >= 0 && gy < self.cfg.rows as isize {
                let (ux, uy) = (gx as usize, gy as usize);
                self.cursor = (ux, uy);
                if btn == 2 || self.flag_mode {
                    let sub = self.toggle_flag(ux, uy);
                    out.dirty |= sub.dirty;
                    out.sounds.extend(sub.sounds);
                } else {
                    let sub = self.reveal(ux, uy);
                    out.dirty |= sub.dirty;
                    out.sounds.extend(sub.sounds);
                }
            }
        }

        if input.key_pressed("ArrowLeft") || input.key_pressed("a") {
            self.cursor.0 = self.cursor.0.saturating_sub(1);
            out.dirty = true;
        }
        if input.key_pressed("ArrowRight") || input.key_pressed("d") {
            self.cursor.0 = (self.cursor.0 + 1).min(self.cfg.cols - 1);
            out.dirty = true;
        }
        if input.key_pressed("ArrowUp") || input.key_pressed("w") {
            self.cursor.1 = self.cursor.1.saturating_sub(1);
            out.dirty = true;
        }
        if input.key_pressed("ArrowDown") || input.key_pressed("s") {
            self.cursor.1 = (self.cursor.1 + 1).min(self.cfg.rows - 1);
            out.dirty = true;
        }
        if input.key_pressed(" ") || input.key_pressed("Enter") {
            let (cx, cy) = self.cursor;
            let sub = if self.flag_mode {
                self.toggle_flag(cx, cy)
            } else {
                self.reveal(cx, cy)
            };
            out.dirty |= sub.dirty;
            out.sounds.extend(sub.sounds);
        }
        if input.key_pressed("f") {
            let (cx, cy) = self.cursor;
            let sub = self.toggle_flag(cx, cy);
            out.dirty |= sub.dirty;
            out.sounds.extend(sub.sounds);
        }

        out
    }

    fn apply_command(&mut self, cmd: GameCommand) -> TickOutcome {
        match cmd {
            GameCommand::Restart(seed) => {
                self.reset(seed);
                TickOutcome::dirty()
            }
            GameCommand::SetDifficulty(d) => {
                self.difficulty = d;
                self.compact_variant = false;
                let s = self.rng.next_u64();
                self.reset(s);
                TickOutcome::dirty()
            }
            GameCommand::SetColorblind(cb) => {
                self.colorblind = cb;
                TickOutcome::dirty()
            }
            GameCommand::Custom(s) => {
                if s == "toggle_flag" {
                    self.flag_mode = !self.flag_mode;
                } else if let Some(v) = s.strip_prefix("variant:") {
                    self.compact_variant = v == "mobile";
                    let seed = self.rng.next_u64();
                    self.reset(seed);
                }
                TickOutcome::dirty()
            }
            _ => TickOutcome::clean(),
        }
    }

    fn render(&self) -> SceneFrame {
        let (w, h, cell, pad) = self.layout_geom();
        let mut frame = SceneFrame::new(w, h, "#121519");
        let lost = matches!(self.status, GameStatus::Lost { .. });

        let num_colors = [
            "", "#3aa9e8", "#2ac084", "#e65245", "#c8a2ff", "#f6a728", "#4fd1c5", "#eef1f4",
            "#9aa4b2",
        ];

        for y in 0..self.cfg.rows {
            for x in 0..self.cfg.cols {
                let id = self.idx(x, y);
                let px = pad + x as f64 * cell;
                let py = pad + y as f64 * cell;
                let st = self.state[id];
                let is_cursor = (x, y) == self.cursor && self.status.is_playing();

                match st {
                    CellState::Hidden => {
                        frame.round_rect(
                            px + 1.0,
                            py + 1.0,
                            cell - 2.0,
                            cell - 2.0,
                            3.0,
                            Some("#262d37"),
                            Some(if is_cursor { "#f6a728" } else { "#3b4554" }),
                            if is_cursor { 2.0 } else { 1.0 },
                        );
                        if lost && self.mines[id] {
                            let cx = px + cell * 0.5;
                            let cy = py + cell * 0.5;
                            frame.circle(
                                cx,
                                cy,
                                cell * 0.24,
                                Some("#e65245"),
                                Some("#14171c"),
                                1.2,
                            );
                            frame.line(cx - 8.0, cy, cx + 8.0, cy, "#e65245", 1.8);
                            frame.line(cx, cy - 8.0, cx, cy + 8.0, "#e65245", 1.8);
                        }
                    }
                    CellState::Flagged => {
                        frame.round_rect(
                            px + 1.0,
                            py + 1.0,
                            cell - 2.0,
                            cell - 2.0,
                            3.0,
                            Some("#2b3340"),
                            Some(if is_cursor { "#f6a728" } else { "#e65245" }),
                            1.5,
                        );
                        let cx = px + cell * 0.5;
                        let cy = py + cell * 0.5;
                        frame.line(cx - 4.0, cy + 8.0, cx - 4.0, cy - 7.0, "#eef1f4", 2.0);
                        frame.commands.push(DrawCmd::Polygon {
                            points: vec![
                                (cx - 3.5, cy - 7.0),
                                (cx + 7.5, cy - 2.5),
                                (cx - 3.5, cy + 2.0),
                            ],
                            fill: Some("#e65245".to_string()),
                            stroke: None,
                            stroke_width: 0.0,
                        });
                    }
                    CellState::Revealed => {
                        let bg = if self.exploded == Some(id) {
                            "#7a221c"
                        } else {
                            "#15191f"
                        };
                        frame.round_rect(
                            px + 1.0,
                            py + 1.0,
                            cell - 2.0,
                            cell - 2.0,
                            2.0,
                            Some(bg),
                            Some(if is_cursor { "#f6a728" } else { "#232932" }),
                            if is_cursor { 1.8 } else { 0.8 },
                        );
                        if self.mines[id] {
                            let cx = px + cell * 0.5;
                            let cy = py + cell * 0.5;
                            frame.circle(
                                cx,
                                cy,
                                cell * 0.27,
                                Some("#e65245"),
                                Some("#ffd1cd"),
                                1.2,
                            );
                        } else {
                            let n = self.adj[id] as usize;
                            if n > 0 {
                                let col = if self.colorblind {
                                    "#eef1f4"
                                } else {
                                    num_colors[n]
                                };
                                frame.text(
                                    px + cell * 0.5,
                                    py + cell * 0.52,
                                    n.to_string(),
                                    col,
                                    cell * 0.54,
                                    true,
                                    TextAlign::Center,
                                );
                                if self.colorblind && n >= 3 {
                                    frame.line(
                                        px + 5.0,
                                        py + cell - 4.0,
                                        px + cell - 5.0,
                                        py + cell - 4.0,
                                        "#f6a728",
                                        1.5,
                                    );
                                }
                            }
                        }
                    }
                }
            }
        }

        let remaining = self.cfg.mines as i32 - self.flags_placed() as i32;
        frame.hud = HudSnapshot {
            metrics: vec![
                HudMetric {
                    label: "Mines".to_string(),
                    value: remaining.to_string(),
                    accent: None,
                },
                HudMetric {
                    label: "Time".to_string(),
                    value: format!("{:.0}s", self.elapsed),
                    accent: None,
                },
                HudMetric {
                    label: "Board".to_string(),
                    value: format!("{}×{}", self.cfg.cols, self.cfg.rows),
                    accent: None,
                },
            ],
            extra_actions: vec![UiActionButton {
                id: "toggle_flag".to_string(),
                label: if self.flag_mode {
                    "Mode: Flag"
                } else {
                    "Mode: Reveal"
                }
                .to_string(),
                active: self.flag_mode,
                disabled: false,
            }],
            variant_label: Some("Layout".to_string()),
            variants: vec![
                ("standard".to_string(), self.cfg.label.to_string()),
                ("mobile".to_string(), "Compact Mobile 10×14".to_string()),
            ],
            active_variant: Some(
                if self.compact_variant {
                    "mobile"
                } else {
                    "standard"
                }
                .to_string(),
            ),
            status_banner: Some(if !self.generated {
                "First click always opens a safe 3×3 zone.".to_string()
            } else if self.flag_mode {
                "Tap cells to place or remove flags.".to_string()
            } else {
                "Right-click / F to flag. Click a satisfied digit to chord.".to_string()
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
    fn first_click_3x3_is_always_safe() {
        for seed in 1..20 {
            let mut g = MinesweeperGame::new(&GameConfig::default(), seed);
            g.reveal(8, 8);
            for dy in -1..=1 {
                for dx in -1..=1 {
                    let x = (8 + dx) as usize;
                    let y = (8 + dy) as usize;
                    assert!(!g.mines[g.idx(x, y)]);
                }
            }
            assert!(g.adj[g.idx(8, 8)] == 0);
        }
    }

    #[test]
    fn winning_clears_when_all_safe_cells_revealed() {
        let cfg = GameConfig {
            difficulty: Difficulty::Easy,
            ..Default::default()
        };
        let mut g = MinesweeperGame::new(&cfg, 99);
        g.reveal(0, 0);
        for y in 0..g.cfg.rows {
            for x in 0..g.cfg.cols {
                let id = g.idx(x, y);
                if !g.mines[id] && g.state[id] == CellState::Hidden {
                    g.reveal(x, y);
                }
            }
        }
        assert!(matches!(g.status, GameStatus::Won { .. }));
    }
}
