//! Tic-Tac-Toe — Classic 3x3 (Expert is 100% unbeatable exact full-tree Minimax)
//! plus 4x4 Tactical mode, supporting Vs AI and Local 2-Player.

use serde::{Deserialize, Serialize};

use playground_core::{
    Difficulty, GameCommand, GameConfig, GameEngine, GameMode, GameStatus, HudMetric, HudSnapshot,
    InputFrame, Rng, SceneFrame, SoundCue, TextAlign, TickOutcome,
};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TttAiState {
    pub size: usize,
    pub cells: Vec<u8>, // 0=empty, 1=X, 2=O
    pub turn: u8,
}

fn check_winner(cells: &[u8], size: usize) -> Option<(u8, Vec<usize>)> {
    let need = size;
    // Rows
    for r in 0..size {
        let first = cells[r * size];
        if first != 0 && (1..need).all(|c| cells[r * size + c] == first) {
            return Some((first, (0..need).map(|c| r * size + c).collect()));
        }
    }
    // Cols
    for c in 0..size {
        let first = cells[c];
        if first != 0 && (1..need).all(|r| cells[r * size + c] == first) {
            return Some((first, (0..need).map(|r| r * size + c).collect()));
        }
    }
    // Diags
    let d1 = cells[0];
    if d1 != 0 && (1..need).all(|i| cells[i * size + i] == d1) {
        return Some((d1, (0..need).map(|i| i * size + i).collect()));
    }
    let d2 = cells[size - 1];
    if d2 != 0 && (1..need).all(|i| cells[i * size + (size - 1 - i)] == d2) {
        return Some((d2, (0..need).map(|i| i * size + (size - 1 - i)).collect()));
    }
    None
}

fn evaluate_lines(cells: &[u8], size: usize, player: u8) -> i32 {
    let opp = 3 - player;
    let mut score = 0i32;
    let mut score_line = |line: &[usize]| {
        let mut mine = 0;
        let mut theirs = 0;
        for &idx in line {
            if cells[idx] == player {
                mine += 1;
            } else if cells[idx] == opp {
                theirs += 1;
            }
        }
        if mine > 0 && theirs == 0 {
            score += match mine {
                1 => 2,
                2 => 10,
                3 => 45,
                _ => 100,
            };
        } else if theirs > 0 && mine == 0 {
            score -= match theirs {
                1 => 2,
                2 => 11,
                3 => 48,
                _ => 100,
            };
        }
    };
    let mut buf = Vec::with_capacity(size);
    for r in 0..size {
        buf.clear();
        for c in 0..size {
            buf.push(r * size + c);
        }
        score_line(&buf);
    }
    for c in 0..size {
        buf.clear();
        for r in 0..size {
            buf.push(r * size + c);
        }
        score_line(&buf);
    }
    buf.clear();
    for i in 0..size {
        buf.push(i * size + i);
    }
    score_line(&buf);
    buf.clear();
    for i in 0..size {
        buf.push(i * size + (size - 1 - i));
    }
    score_line(&buf);
    score
}

fn negamax(
    cells: &mut [u8],
    size: usize,
    turn: u8,
    depth: i8,
    ply: i32,
    mut alpha: i32,
    beta: i32,
) -> (i32, Option<usize>) {
    if let Some((w, _)) = check_winner(cells, size) {
        return (if w == turn { 1000 - ply } else { -1000 + ply }, None);
    }
    if cells.iter().all(|&v| v != 0) {
        return (0, None);
    }
    if depth == 0 {
        return (evaluate_lines(cells, size, turn), None);
    }

    let mut best_score = -10_000;
    let mut best_move = None;
    for i in 0..cells.len() {
        if cells[i] != 0 {
            continue;
        }
        cells[i] = turn;
        let (sc, _) = negamax(cells, size, 3 - turn, depth - 1, ply + 1, -beta, -alpha);
        cells[i] = 0;
        let val = -sc;
        if val > best_score {
            best_score = val;
            best_move = Some(i);
        }
        if val > alpha {
            alpha = val;
        }
        if alpha >= beta {
            break;
        }
    }
    (best_score, best_move)
}

pub fn compute_best_move(state_json: &str, diff: Difficulty, seed: u64) -> String {
    let Ok(mut st) = serde_json::from_str::<TttAiState>(state_json) else {
        return serde_json::json!({ "error": "invalid tic-tac-toe state" }).to_string();
    };
    let mut rng = Rng::from_seed(seed);
    let empties: Vec<usize> = st
        .cells
        .iter()
        .enumerate()
        .filter_map(|(i, &v)| if v == 0 { Some(i) } else { None })
        .collect();
    if empties.is_empty() {
        return serde_json::json!({ "error": "no legal moves" }).to_string();
    }

    let (depth, mistake_prob) = match (st.size, diff) {
        (3, Difficulty::Easy) => (2, 0.45),
        (3, Difficulty::Normal) => (4, 0.16),
        (3, Difficulty::Hard) => (6, 0.04),
        (3, Difficulty::Expert) => (9, 0.0), // Exact full-tree unbeatable solve!
        (_, Difficulty::Easy) => (1, 0.45),
        (_, Difficulty::Normal) => (2, 0.15),
        (_, Difficulty::Hard) => (3, 0.0),
        (_, Difficulty::Expert) => (4, 0.0),
    };

    let (score, chosen) = if rng.gen_bool(mistake_prob) {
        (0, *rng.choose(&empties).unwrap())
    } else {
        let (sc, mv) = negamax(&mut st.cells, st.size, st.turn, depth, 0, -10_000, 10_000);
        (sc, mv.unwrap_or(empties[0]))
    };

    serde_json::json!({
        "cell": chosen,
        "depth_reached": depth,
        "score": score,
    })
    .to_string()
}

pub struct TicTacToeGame {
    mode: GameMode,
    difficulty: Difficulty,
    size: usize,
    cells: Vec<u8>,
    turn: u8,
    history: Vec<(Vec<u8>, u8)>,
    win_line: Vec<usize>,
    status: GameStatus,
    rng: Rng,
}

impl TicTacToeGame {
    pub fn new(config: &GameConfig, seed: u64) -> Self {
        let mut g = Self {
            mode: if config.mode == GameMode::Local2P {
                GameMode::Local2P
            } else {
                GameMode::VsComputer
            },
            difficulty: config.difficulty,
            size: 3,
            cells: vec![0; 9],
            turn: 1,
            history: Vec::new(),
            win_line: Vec::new(),
            status: GameStatus::Playing,
            rng: Rng::from_seed(seed),
        };
        g.reset(seed);
        g
    }

    fn reset(&mut self, seed: u64) {
        self.rng = Rng::from_seed(seed);
        self.cells = vec![0; self.size * self.size];
        self.turn = 1;
        self.history.clear();
        self.win_line.clear();
        self.status = GameStatus::Playing;
    }

    fn place(&mut self, idx: usize) -> TickOutcome {
        if !self.status.is_playing() || idx >= self.cells.len() || self.cells[idx] != 0 {
            return TickOutcome::clean();
        }
        self.history.push((self.cells.clone(), self.turn));
        self.cells[idx] = self.turn;
        let mut out = TickOutcome::dirty().with_sound(SoundCue::Move);
        if let Some((w, line)) = check_winner(&self.cells, self.size) {
            self.win_line = line;
            if w == 1 {
                self.status = GameStatus::Won {
                    summary: if self.mode == GameMode::Local2P {
                        "Player X wins!".into()
                    } else {
                        "You (X) beat the AI!".into()
                    },
                    score: Some(100),
                    time_ms: None,
                };
                out.sounds.push(SoundCue::Victory);
            } else if self.mode == GameMode::Local2P {
                self.status = GameStatus::Won {
                    summary: "Player O wins!".into(),
                    score: Some(100),
                    time_ms: None,
                };
                out.sounds.push(SoundCue::Victory);
            } else {
                self.status = GameStatus::Lost {
                    summary: "AI (O) won the round.".into(),
                    score: Some(0),
                };
                out.sounds.push(SoundCue::Defeat);
            }
            return out;
        }
        if self.cells.iter().all(|&v| v != 0) {
            self.status = GameStatus::Draw {
                summary: "Cat's game — clean draw!".into(),
            };
            out.sounds.push(SoundCue::Clear);
            return out;
        }
        self.turn = 3 - self.turn;
        out
    }
}

impl GameEngine for TicTacToeGame {
    fn metadata_id(&self) -> &'static str {
        "tic-tac-toe"
    }

    fn is_realtime(&self) -> bool {
        false
    }

    fn tick(&mut self, _dt_seconds: f64, input: &InputFrame) -> TickOutcome {
        if self.mode == GameMode::VsComputer && self.turn == 2 {
            return TickOutcome::clean();
        }
        if let Some((px, py, _)) = input.pointer_just_down {
            let pad = 28.0;
            let board = 360.0;
            let cell = board / self.size as f64;
            let c = ((px - pad) / cell).floor() as isize;
            let r = ((py - pad) / cell).floor() as isize;
            if c >= 0 && c < self.size as isize && r >= 0 && r < self.size as isize {
                return self.place(r as usize * self.size + c as usize);
            }
        }
        TickOutcome::clean()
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
            GameCommand::SetMode(m) => {
                self.mode = if m == GameMode::Local2P {
                    GameMode::Local2P
                } else {
                    GameMode::VsComputer
                };
                let s = self.rng.next_u64();
                self.reset(s);
                TickOutcome::dirty()
            }
            GameCommand::Undo => {
                let pops = if self.mode == GameMode::VsComputer
                    && self.history.len() >= 2
                    && self.turn == 1
                {
                    2
                } else {
                    1
                };
                let mut changed = false;
                for _ in 0..pops {
                    if let Some((cells, turn)) = self.history.pop() {
                        self.cells = cells;
                        self.turn = turn;
                        self.win_line.clear();
                        self.status = GameStatus::Playing;
                        changed = true;
                    }
                }
                if changed {
                    TickOutcome::dirty()
                } else {
                    TickOutcome::clean()
                }
            }
            GameCommand::Custom(s) => {
                if let Some(v) = s.strip_prefix("variant:") {
                    self.size = if v == "4" { 4 } else { 3 };
                    let seed = self.rng.next_u64();
                    self.reset(seed);
                }
                TickOutcome::dirty()
            }
            _ => TickOutcome::clean(),
        }
    }

    fn pending_ai_state(&self) -> Option<(Difficulty, String)> {
        if self.mode == GameMode::VsComputer && self.status.is_playing() && self.turn == 2 {
            let st = TttAiState {
                size: self.size,
                cells: self.cells.clone(),
                turn: self.turn,
            };
            serde_json::to_string(&st)
                .ok()
                .map(|j| (self.difficulty, j))
        } else {
            None
        }
    }

    fn apply_ai_action(&mut self, action_json: &str) -> TickOutcome {
        if let Ok(v) = serde_json::from_str::<serde_json::Value>(action_json)
            && let Some(cell) = v.get("cell").and_then(|c| c.as_u64())
        {
            return self.place(cell as usize);
        }
        TickOutcome::clean()
    }

    fn render(&self) -> SceneFrame {
        let board = 360.0;
        let pad = 28.0;
        let total = board + pad * 2.0;
        let mut frame = SceneFrame::new(total, total, "#121519");
        let cell = board / self.size as f64;

        frame.round_rect(
            pad - 6.0,
            pad - 6.0,
            board + 12.0,
            board + 12.0,
            10.0,
            Some("#171b22"),
            Some("#323a48"),
            1.5,
        );
        for i in 0..self.cells.len() {
            let r = i / self.size;
            let c = i % self.size;
            let x = pad + c as f64 * cell;
            let y = pad + r as f64 * cell;
            let won_cell = self.win_line.contains(&i);
            frame.round_rect(
                x + 4.0,
                y + 4.0,
                cell - 8.0,
                cell - 8.0,
                8.0,
                Some(if won_cell { "#253930" } else { "#1f252e" }),
                Some(if won_cell { "#2ac084" } else { "#2c3442" }),
                if won_cell { 2.4 } else { 1.0 },
            );
            let cx = x + cell * 0.5;
            let cy = y + cell * 0.5;
            let arm = cell * 0.27;
            match self.cells[i] {
                1 => {
                    frame.line(cx - arm, cy - arm, cx + arm, cy + arm, "#3aa9e8", 8.0);
                    frame.line(cx + arm, cy - arm, cx - arm, cy + arm, "#3aa9e8", 8.0);
                }
                2 => {
                    frame.circle(cx, cy, arm * 1.05, None, Some("#e65245"), 8.0);
                }
                _ => {}
            }
        }
        let _ = TextAlign::Center;
        frame.hud = HudSnapshot {
            metrics: vec![
                HudMetric {
                    label: "Grid".into(),
                    value: format!("{}×{}", self.size, self.size),
                    accent: None,
                },
                HudMetric {
                    label: "Turn".into(),
                    value: if self.turn == 1 {
                        "X".into()
                    } else {
                        "O".into()
                    },
                    accent: None,
                },
            ],
            turn_label: Some(if self.turn == 1 {
                if self.mode == GameMode::Local2P {
                    "Player X's turn"
                } else {
                    "Your turn (X)"
                }
                .into()
            } else if self.mode == GameMode::Local2P {
                "Player O's turn".into()
            } else {
                "AI (O) calculating optimal response...".into()
            }),
            ai_thinking: self.mode == GameMode::VsComputer
                && self.status.is_playing()
                && self.turn == 2,
            can_undo: !self.history.is_empty(),
            variant_label: Some("Grid".into()),
            variants: vec![
                ("3".into(), "3×3 Classic".into()),
                ("4".into(), "4×4 Tactical".into()),
            ],
            active_variant: Some(self.size.to_string()),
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
    fn expert_3x3_never_loses_against_center_or_corner_forks() {
        let mut cells = [0u8; 9];
        cells[0] = 1; // X corner
        let json = serde_json::to_string(&TttAiState {
            size: 3,
            cells: cells.to_vec(),
            turn: 2,
        })
        .unwrap();
        let resp: serde_json::Value =
            serde_json::from_str(&compute_best_move(&json, Difficulty::Expert, 1)).unwrap();
        assert_eq!(resp["cell"].as_u64(), Some(4)); // Must take center!
    }
}
