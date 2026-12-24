//! Sudoku — bitmask solver verifying strictly unique solutions across 4 difficulties,
//! pencil notes mode, smart hints, live conflict detection, undo stack, and save/resume.

use serde::{Deserialize, Serialize};

use playground_core::{
    Difficulty, DrawCmd, GameCommand, GameConfig, GameEngine, GameStatus, HudMetric, HudSnapshot,
    InputFrame, Rng, SceneFrame, SoundCue, TextAlign, TickOutcome, UiActionButton,
};

const WIDTH: f64 = 520.0;
const HEIGHT: f64 = 610.0;
const GRID_X: f64 = 35.0;
const GRID_Y: f64 = 20.0;
const CELL: f64 = 50.0;

#[derive(Debug, Clone, Serialize, Deserialize)]
struct SudokuSnapshot {
    difficulty: Difficulty,
    solution: Vec<u8>,
    givens: Vec<bool>,
    board: Vec<u8>,
    notes: Vec<u16>,
    elapsed: f64,
    hints_used: u32,
}

#[derive(Debug, Clone)]
struct UndoItem {
    idx: usize,
    old_val: u8,
    old_notes: u16,
}

fn solve_count(board: &mut [u8; 81], limit: u32, rng: Option<&mut Rng>) -> u32 {
    let mut rows = [0u16; 9];
    let mut cols = [0u16; 9];
    let mut boxes = [0u16; 9];
    for (i, &v) in board.iter().enumerate() {
        if v > 0 {
            let bit = 1u16 << v;
            let r = i / 9;
            let c = i % 9;
            let b = (r / 3) * 3 + c / 3;
            if (rows[r] | cols[c] | boxes[b]) & bit != 0 {
                return 0;
            }
            rows[r] |= bit;
            cols[c] |= bit;
            boxes[b] |= bit;
        }
    }
    let mut order = [1u8, 2, 3, 4, 5, 6, 7, 8, 9];
    if let Some(r) = rng {
        r.shuffle(&mut order);
    }
    fn rec(
        board: &mut [u8; 81],
        rows: &mut [u16; 9],
        cols: &mut [u16; 9],
        boxes: &mut [u16; 9],
        order: &[u8; 9],
        limit: u32,
        found: &mut u32,
    ) {
        if *found >= limit {
            return;
        }
        // Choose empty cell with fewest candidates (MRV)
        let mut best_idx = None;
        let mut best_count = 10u32;
        let mut best_mask = 0u16;
        for (i, &cell) in board.iter().enumerate() {
            if cell != 0 {
                continue;
            }
            let r = i / 9;
            let c = i % 9;
            let b = (r / 3) * 3 + c / 3;
            let used = rows[r] | cols[c] | boxes[b];
            let avail = (!used) & 0x03fe;
            let cnt = avail.count_ones();
            if cnt == 0 {
                return;
            }
            if cnt < best_count {
                best_count = cnt;
                best_idx = Some(i);
                best_mask = avail;
                if cnt == 1 {
                    break;
                }
            }
        }
        let Some(idx) = best_idx else {
            *found += 1;
            return;
        };
        let r = idx / 9;
        let c = idx % 9;
        let b = (r / 3) * 3 + c / 3;
        for &d in order {
            let bit = 1u16 << d;
            if best_mask & bit != 0 {
                board[idx] = d;
                rows[r] |= bit;
                cols[c] |= bit;
                boxes[b] |= bit;
                rec(board, rows, cols, boxes, order, limit, found);
                board[idx] = 0;
                rows[r] &= !bit;
                cols[c] &= !bit;
                boxes[b] &= !bit;
                if *found >= limit {
                    return;
                }
            }
        }
    }
    let mut found = 0u32;
    rec(
        board, &mut rows, &mut cols, &mut boxes, &order, limit, &mut found,
    );
    found
}

fn generate_puzzle(diff: Difficulty, rng: &mut Rng) -> ([u8; 81], [u8; 81], [bool; 81]) {
    let mut sol = [0u8; 81];
    // Fill diagonal 3x3 boxes randomly first for instant diverse valid seeding
    for box_i in 0..3 {
        let mut digits = [1u8, 2, 3, 4, 5, 6, 7, 8, 9];
        rng.shuffle(&mut digits);
        let mut k = 0;
        for dr in 0..3 {
            for dc in 0..3 {
                let r = box_i * 3 + dr;
                let c = box_i * 3 + dc;
                sol[r * 9 + c] = digits[k];
                k += 1;
            }
        }
    }
    let mut tmp = sol;
    let mut order = [1u8, 2, 3, 4, 5, 6, 7, 8, 9];
    rng.shuffle(&mut order);
    let mut rows = [0u16; 9];
    let mut cols = [0u16; 9];
    let mut boxes = [0u16; 9];
    for (i, &v) in tmp.iter().enumerate() {
        if v > 0 {
            let bit = 1u16 << v;
            rows[i / 9] |= bit;
            cols[i % 9] |= bit;
            boxes[(i / 27) * 3 + (i % 9) / 3] |= bit;
        }
    }
    fn fill_one(
        b: &mut [u8; 81],
        rows: &mut [u16; 9],
        cols: &mut [u16; 9],
        boxes: &mut [u16; 9],
        order: &[u8; 9],
    ) -> bool {
        let Some(idx) = b.iter().position(|&v| v == 0) else {
            return true;
        };
        let r = idx / 9;
        let c = idx % 9;
        let bx = (r / 3) * 3 + c / 3;
        let used = rows[r] | cols[c] | boxes[bx];
        for &d in order {
            let bit = 1u16 << d;
            if used & bit == 0 {
                b[idx] = d;
                rows[r] |= bit;
                cols[c] |= bit;
                boxes[bx] |= bit;
                if fill_one(b, rows, cols, boxes, order) {
                    return true;
                }
                b[idx] = 0;
                rows[r] &= !bit;
                cols[c] &= !bit;
                boxes[bx] &= !bit;
            }
        }
        false
    }
    fill_one(&mut tmp, &mut rows, &mut cols, &mut boxes, &order);
    sol = tmp;

    let target_clues = match diff {
        Difficulty::Easy => 42,
        Difficulty::Normal => 34,
        Difficulty::Hard => 29,
        Difficulty::Expert => 26,
    };
    let mut puzzle = sol;
    let mut positions: Vec<usize> = (0..81).collect();
    rng.shuffle(&mut positions);
    let mut clues = 81usize;

    for pos in positions {
        if clues <= target_clues {
            break;
        }
        let saved = puzzle[pos];
        puzzle[pos] = 0;
        let mut check = puzzle;
        if solve_count(&mut check, 2, None) != 1 {
            puzzle[pos] = saved;
        } else {
            clues -= 1;
        }
    }

    let mut givens = [false; 81];
    for (i, &v) in puzzle.iter().enumerate() {
        givens[i] = v != 0;
    }
    (sol, puzzle, givens)
}

pub struct SudokuGame {
    difficulty: Difficulty,
    rng: Rng,
    status: GameStatus,
    solution: [u8; 81],
    givens: [bool; 81],
    board: [u8; 81],
    notes: [u16; 81],
    undo_stack: Vec<UndoItem>,
    selected: usize,
    notes_mode: bool,
    elapsed: f64,
    hints_used: u32,
    hint_msg: Option<String>,
}

impl SudokuGame {
    pub fn new(config: &GameConfig, seed: u64) -> Self {
        let mut g = Self {
            difficulty: config.difficulty,
            rng: Rng::from_seed(seed),
            status: GameStatus::Playing,
            solution: [0; 81],
            givens: [false; 81],
            board: [0; 81],
            notes: [0; 81],
            undo_stack: Vec::new(),
            selected: 40,
            notes_mode: false,
            elapsed: 0.0,
            hints_used: 0,
            hint_msg: None,
        };
        g.reset(seed);
        g
    }

    fn reset(&mut self, seed: u64) {
        self.rng = Rng::from_seed(seed);
        let (sol, puz, giv) = generate_puzzle(self.difficulty, &mut self.rng);
        self.solution = sol;
        self.board = puz;
        self.givens = giv;
        self.notes = [0; 81];
        self.undo_stack.clear();
        self.selected = puz.iter().position(|&v| v == 0).unwrap_or(0);
        self.elapsed = 0.0;
        self.hints_used = 0;
        self.hint_msg = None;
        self.status = GameStatus::Playing;
    }

    fn has_conflict(&self, idx: usize) -> bool {
        let val = self.board[idx];
        if val == 0 {
            return false;
        }
        let r = idx / 9;
        let c = idx % 9;
        let br = (r / 3) * 3;
        let bc = (c / 3) * 3;
        for k in 0..9 {
            let ri = r * 9 + k;
            if ri != idx && self.board[ri] == val {
                return true;
            }
            let ci = k * 9 + c;
            if ci != idx && self.board[ci] == val {
                return true;
            }
            let bi = (br + k / 3) * 9 + (bc + k % 3);
            if bi != idx && self.board[bi] == val {
                return true;
            }
        }
        false
    }

    fn set_digit(&mut self, digit: u8) -> TickOutcome {
        if !self.status.is_playing() || self.givens[self.selected] {
            return TickOutcome::clean();
        }
        let idx = self.selected;
        self.undo_stack.push(UndoItem {
            idx,
            old_val: self.board[idx],
            old_notes: self.notes[idx],
        });
        let mut out = TickOutcome::dirty().with_save();
        if self.notes_mode && digit > 0 {
            self.notes[idx] ^= 1u16 << digit;
            out.sounds.push(SoundCue::Tick);
            return out;
        }
        self.board[idx] = digit;
        if digit > 0 {
            self.notes[idx] = 0;
            // Clear matching pencil note in peers
            let r = idx / 9;
            let c = idx % 9;
            let br = (r / 3) * 3;
            let bc = (c / 3) * 3;
            let bit = 1u16 << digit;
            for k in 0..9 {
                self.notes[r * 9 + k] &= !bit;
                self.notes[k * 9 + c] &= !bit;
                self.notes[(br + k / 3) * 9 + (bc + k % 3)] &= !bit;
            }
            if self.has_conflict(idx) {
                out.sounds.push(SoundCue::Invalid);
            } else {
                out.sounds.push(SoundCue::Move);
            }
        }
        self.hint_msg = None;
        self.check_complete(&mut out);
        out
    }

    fn give_hint(&mut self) -> TickOutcome {
        if !self.status.is_playing() {
            return TickOutcome::clean();
        }
        // Prefer currently selected empty/wrong cell, else first empty cell
        let target = if self.board[self.selected] != self.solution[self.selected] {
            Some(self.selected)
        } else {
            (0..81).find(|&i| self.board[i] != self.solution[i])
        };
        let Some(idx) = target else {
            return TickOutcome::clean();
        };
        let val = self.solution[idx];
        self.selected = idx;
        self.undo_stack.push(UndoItem {
            idx,
            old_val: self.board[idx],
            old_notes: self.notes[idx],
        });
        self.board[idx] = val;
        self.notes[idx] = 0;
        self.hints_used += 1;
        let r = idx / 9 + 1;
        let c = idx % 9 + 1;
        self.hint_msg = Some(format!("Hint: Row {r}, Col {c} must be {val}."));
        let mut out = TickOutcome::dirty()
            .with_sound(SoundCue::PowerUp)
            .with_save();
        self.check_complete(&mut out);
        out
    }

    fn check_complete(&mut self, out: &mut TickOutcome) {
        if self.board.contains(&0) {
            return;
        }
        if (0..81).all(|i| !self.has_conflict(i)) {
            let ms = (self.elapsed * 1000.0) as u64;
            let score = (5000 - self.hints_used as i64 * 400 - (self.elapsed as i64 * 2)).max(200);
            self.status = GameStatus::Won {
                summary: format!(
                    "Puzzle verified in {:.0}s ({} hints).",
                    self.elapsed, self.hints_used
                ),
                score: Some(score),
                time_ms: Some(ms),
            };
            out.sounds.push(SoundCue::Victory);
        }
    }

    fn numpad_hit(px: f64, py: f64) -> Option<u8> {
        let ny = GRID_Y + CELL * 9.0 + 22.0;
        if py < ny || py > ny + 52.0 {
            return None;
        }
        let bw = 42.0;
        let gap = 4.0;
        let start_x = 32.0;
        for d in 0..10 {
            let x = start_x + d as f64 * (bw + gap);
            if px >= x && px <= x + bw {
                return Some(if d == 9 { 0 } else { d as u8 + 1 });
            }
        }
        None
    }
}

impl GameEngine for SudokuGame {
    fn metadata_id(&self) -> &'static str {
        "sudoku"
    }

    fn is_realtime(&self) -> bool {
        false
    }

    fn tick(&mut self, dt_seconds: f64, input: &InputFrame) -> TickOutcome {
        let mut out = TickOutcome::clean();
        if dt_seconds > 0.0 && self.status.is_playing() {
            self.elapsed += dt_seconds;
            out.dirty = true;
        }
        if let Some((px, py, _)) = input.pointer_just_down {
            if let Some(d) = Self::numpad_hit(px, py) {
                return self.set_digit(d);
            }
            let gx = ((px - GRID_X) / CELL).floor() as isize;
            let gy = ((py - GRID_Y) / CELL).floor() as isize;
            if (0..9).contains(&gx) && (0..9).contains(&gy) {
                self.selected = (gy as usize) * 9 + (gx as usize);
                out.dirty = true;
            }
        }
        if input.key_pressed("ArrowLeft") || input.key_pressed("a") {
            let c = self.selected % 9;
            if c > 0 {
                self.selected -= 1;
                out.dirty = true;
            }
        }
        if input.key_pressed("ArrowRight") || input.key_pressed("d") {
            let c = self.selected % 9;
            if c < 8 {
                self.selected += 1;
                out.dirty = true;
            }
        }
        if (input.key_pressed("ArrowUp") || input.key_pressed("w")) && self.selected >= 9 {
            self.selected -= 9;
            out.dirty = true;
        }
        if (input.key_pressed("ArrowDown") || input.key_pressed("s")) && self.selected < 72 {
            self.selected += 9;
            out.dirty = true;
        }
        if input.key_pressed("n") {
            self.notes_mode = !self.notes_mode;
            out.dirty = true;
        }
        if input.key_pressed("h") {
            return self.give_hint();
        }
        if input.key_pressed("Backspace") || input.key_pressed("Delete") || input.key_pressed("0") {
            return self.set_digit(0);
        }
        for d in 1u8..=9 {
            if input.key_pressed(&d.to_string()) {
                return self.set_digit(d);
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
            GameCommand::SetDifficulty(d) => {
                self.difficulty = d;
                let s = self.rng.next_u64();
                self.reset(s);
                TickOutcome::dirty()
            }
            GameCommand::Undo => {
                if let Some(u) = self.undo_stack.pop() {
                    self.board[u.idx] = u.old_val;
                    self.notes[u.idx] = u.old_notes;
                    self.selected = u.idx;
                    TickOutcome::dirty().with_sound(SoundCue::Tick)
                } else {
                    TickOutcome::clean()
                }
            }
            GameCommand::Hint => self.give_hint(),
            GameCommand::Custom(s) if s == "toggle_notes" => {
                self.notes_mode = !self.notes_mode;
                TickOutcome::dirty()
            }
            _ => TickOutcome::clean(),
        }
    }

    fn render(&self) -> SceneFrame {
        let mut frame = SceneFrame::new(WIDTH, HEIGHT, "#121519");
        let sel_r = self.selected / 9;
        let sel_c = self.selected % 9;
        let sel_val = self.board[self.selected];

        for r in 0..9 {
            for c in 0..9 {
                let idx = r * 9 + c;
                let x = GRID_X + c as f64 * CELL;
                let y = GRID_Y + r as f64 * CELL;
                let is_sel = idx == self.selected;
                let same_peer =
                    r == sel_r || c == sel_c || (r / 3 == sel_r / 3 && c / 3 == sel_c / 3);
                let same_num = sel_val > 0 && self.board[idx] == sel_val;
                let conflict = self.has_conflict(idx);
                let bg = if is_sel {
                    "#304259"
                } else if conflict {
                    "#4a2022"
                } else if same_num {
                    "#283242"
                } else if same_peer {
                    "#1a1f27"
                } else {
                    "#15181e"
                };
                frame.fill_rect(x, y, CELL, CELL, bg);

                let v = self.board[idx];
                if v > 0 {
                    let col = if conflict {
                        "#f47c72"
                    } else if self.givens[idx] {
                        "#eef1f4"
                    } else {
                        "#3aa9e8"
                    };
                    frame.text(
                        x + CELL * 0.5,
                        y + CELL * 0.52,
                        v.to_string(),
                        col,
                        23.0,
                        self.givens[idx],
                        TextAlign::Center,
                    );
                } else if self.notes[idx] != 0 {
                    for d in 1u8..=9 {
                        if self.notes[idx] & (1u16 << d) != 0 {
                            let nr = ((d - 1) / 3) as f64;
                            let nc = ((d - 1) % 3) as f64;
                            frame.text(
                                x + 9.0 + nc * 16.0,
                                y + 9.0 + nr * 16.0,
                                d.to_string(),
                                "#94a3b8",
                                10.5,
                                false,
                                TextAlign::Center,
                            );
                        }
                    }
                }
            }
        }

        // Grid thin & 3x3 thick dividers
        frame.commands.push(DrawCmd::GridLines {
            x: GRID_X,
            y: GRID_Y,
            w: CELL * 9.0,
            h: CELL * 9.0,
            cols: 9,
            rows: 9,
            color: "#2c3440".into(),
            line_width: 1.0,
        });
        frame.commands.push(DrawCmd::GridLines {
            x: GRID_X,
            y: GRID_Y,
            w: CELL * 9.0,
            h: CELL * 9.0,
            cols: 3,
            rows: 3,
            color: "#808c9d".into(),
            line_width: 2.2,
        });
        frame.commands.push(DrawCmd::StrokeRect {
            x: GRID_X + sel_c as f64 * CELL + 1.0,
            y: GRID_Y + sel_r as f64 * CELL + 1.0,
            w: CELL - 2.0,
            h: CELL - 2.0,
            color: "#f6a728".into(),
            line_width: 2.0,
        });

        // Integrated touch-friendly numpad
        let ny = GRID_Y + CELL * 9.0 + 22.0;
        let bw = 42.0;
        let gap = 4.0;
        let start_x = 32.0;
        for d in 0..10 {
            let x = start_x + d as f64 * (bw + gap);
            let label = if d == 9 {
                "⌫".to_string()
            } else {
                (d + 1).to_string()
            };
            let done = d < 9 && self.board.iter().filter(|&&v| v == d as u8 + 1).count() >= 9;
            frame.round_rect(
                x,
                ny,
                bw,
                48.0,
                6.0,
                Some(if done { "#15191f" } else { "#212731" }),
                Some(if self.notes_mode && d < 9 {
                    "#f6a728"
                } else {
                    "#394250"
                }),
                1.2,
            );
            frame.text(
                x + bw * 0.5,
                ny + 25.0,
                label,
                if done { "#525c6b" } else { "#eef1f4" },
                18.0,
                true,
                TextAlign::Center,
            );
        }

        let filled = self.board.iter().filter(|&&v| v > 0).count();
        frame.hud = HudSnapshot {
            metrics: vec![
                HudMetric {
                    label: "Filled".into(),
                    value: format!("{filled}/81"),
                    accent: None,
                },
                HudMetric {
                    label: "Time".into(),
                    value: format!("{:.0}s", self.elapsed),
                    accent: None,
                },
                HudMetric {
                    label: "Hints".into(),
                    value: self.hints_used.to_string(),
                    accent: None,
                },
            ],
            can_undo: !self.undo_stack.is_empty(),
            extra_actions: vec![UiActionButton {
                id: "toggle_notes".into(),
                label: if self.notes_mode {
                    "Notes: On"
                } else {
                    "Notes: Off"
                }
                .into(),
                active: self.notes_mode,
                disabled: false,
            }],
            status_banner: Some(self.hint_msg.clone().unwrap_or_else(|| {
                if self.notes_mode {
                    "Pencil notes active — tap digits to toggle candidates.".into()
                } else {
                    "Unique solution guaranteed. Press N for notes or H for a hint.".into()
                }
            })),
            ..Default::default()
        };
        frame
    }

    fn status(&self) -> GameStatus {
        self.status.clone()
    }

    fn save_state(&self) -> Option<String> {
        let snap = SudokuSnapshot {
            difficulty: self.difficulty,
            solution: self.solution.to_vec(),
            givens: self.givens.to_vec(),
            board: self.board.to_vec(),
            notes: self.notes.to_vec(),
            elapsed: self.elapsed,
            hints_used: self.hints_used,
        };
        serde_json::to_string(&snap).ok()
    }

    fn load_state(&mut self, json: &str) -> bool {
        let Ok(s) = serde_json::from_str::<SudokuSnapshot>(json) else {
            return false;
        };
        if s.solution.len() != 81
            || s.givens.len() != 81
            || s.board.len() != 81
            || s.notes.len() != 81
        {
            return false;
        }
        self.difficulty = s.difficulty;
        self.solution.copy_from_slice(&s.solution);
        self.givens.copy_from_slice(&s.givens);
        self.board.copy_from_slice(&s.board);
        self.notes.copy_from_slice(&s.notes);
        self.elapsed = s.elapsed;
        self.hints_used = s.hints_used;
        self.undo_stack.clear();
        self.status = GameStatus::Playing;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generated_sudoku_has_unique_solution() {
        let mut rng = Rng::from_seed(42);
        let (sol, mut puz, _) = generate_puzzle(Difficulty::Normal, &mut rng);
        assert_eq!(solve_count(&mut puz, 2, None), 1);
        assert_eq!(sol.iter().filter(|&&v| v == 0).count(), 0);
    }
}
