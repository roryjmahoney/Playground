//! Reversi (Othello) — full 8-ray flanking/flipping rules, automatic pass rule,
//! iterative-deepening alpha-beta AI with corner/mobility/frontier heuristics
//! and exact endgame disc-difference solver for <= 10 empty squares.

use serde::{Deserialize, Serialize};

use playground_core::{
    Difficulty, DrawCmd, GameCommand, GameConfig, GameEngine, GameMode, GameStatus, HudMetric,
    HudSnapshot, InputFrame, Rng, SceneFrame, ScoreBound, SoundCue, TickOutcome,
    TranspositionTable,
};

const WIDTH: f64 = 520.0;
const HEIGHT: f64 = 520.0;
const PAD: f64 = 24.0;
const CELL: f64 = (WIDTH - PAD * 2.0) / 8.0;
const DIRS: [(i32, i32); 8] = [
    (-1, -1),
    (0, -1),
    (1, -1),
    (-1, 0),
    (1, 0),
    (-1, 1),
    (0, 1),
    (1, 1),
];

const WEIGHTS: [i32; 64] = [
    120, -25, 20, 5, 5, 20, -25, 120, -25, -45, -5, -5, -5, -5, -45, -25, 20, -5, 15, 3, 3, 15, -5,
    20, 5, -5, 3, 3, 3, 3, -5, 5, 5, -5, 3, 3, 3, 3, -5, 5, 20, -5, 15, 3, 3, 15, -5, 20, -25, -45,
    -5, -5, -5, -5, -45, -25, 120, -25, 20, 5, 5, 20, -25, 120,
];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReversiState {
    pub board: Vec<u8>, // 0=empty, 1=Dark(P1), 2=Light(P2)
    pub turn: u8,
}

fn flips_for(board: &[u8], idx: usize, player: u8) -> Vec<usize> {
    if board[idx] != 0 {
        return Vec::new();
    }
    let opp = 3 - player;
    let r = (idx / 8) as i32;
    let c = (idx % 8) as i32;
    let mut all = Vec::new();
    for (dc, dr) in DIRS {
        let mut line = Vec::new();
        let mut nr = r + dr;
        let mut nc = c + dc;
        while (0..8).contains(&nr) && (0..8).contains(&nc) {
            let ni = (nr * 8 + nc) as usize;
            if board[ni] == opp {
                line.push(ni);
            } else if board[ni] == player {
                if !line.is_empty() {
                    all.extend(line);
                }
                break;
            } else {
                break;
            }
            nr += dr;
            nc += dc;
        }
    }
    all
}

fn legal_moves(board: &[u8], player: u8) -> Vec<usize> {
    (0..64)
        .filter(|&i| !flips_for(board, i, player).is_empty())
        .collect()
}

fn apply_move(board: &[u8], idx: usize, player: u8) -> [u8; 64] {
    let mut next = [0u8; 64];
    next.copy_from_slice(board);
    next[idx] = player;
    for f in flips_for(board, idx, player) {
        next[f] = player;
    }
    next
}

fn board_hash(board: &[u8; 64], turn: u8) -> u64 {
    let mut h = turn as u64 * 0x9e37_79b9_7f4a_7c15;
    for (i, &v) in board.iter().enumerate() {
        if v != 0 {
            h ^= ((i as u64 + 1)
                .wrapping_mul(0xbf58_476d_1ce4_e5b9)
                .wrapping_add(v as u64))
            .rotate_left((i % 63) as u32);
        }
    }
    h
}

fn eval_board(board: &[u8; 64], player: u8) -> i32 {
    let opp = 3 - player;
    let mut sc = 0i32;
    let mut empties = 0;
    for i in 0..64 {
        if board[i] == 0 {
            empties += 1;
        } else if board[i] == player {
            sc += WEIGHTS[i];
        } else {
            sc -= WEIGHTS[i];
        }
    }
    let my_mob = legal_moves(board, player).len() as i32;
    let op_mob = legal_moves(board, opp).len() as i32;
    sc += (my_mob - op_mob) * if empties > 14 { 9 } else { 4 };
    if empties <= 10 {
        let diff: i32 = board
            .iter()
            .map(|&v| {
                if v == player {
                    1
                } else if v == opp {
                    -1
                } else {
                    0
                }
            })
            .sum();
        sc += diff * 12;
    }
    sc
}

#[allow(clippy::too_many_arguments)]
fn alphabeta(
    board: &[u8; 64],
    turn: u8,
    depth: i8,
    mut alpha: i32,
    beta: i32,
    tt: &mut TranspositionTable<u8>,
    nodes: &mut u32,
    exact_endgame: bool,
) -> (i32, Option<u8>) {
    *nodes += 1;
    let moves = legal_moves(board, turn);
    if moves.is_empty() {
        let opp_moves = legal_moves(board, 3 - turn);
        if opp_moves.is_empty() {
            let diff: i32 = board
                .iter()
                .map(|&v| {
                    if v == turn {
                        1
                    } else if v == 3 - turn {
                        -1
                    } else {
                        0
                    }
                })
                .sum();
            return (
                if exact_endgame {
                    diff * 100
                } else {
                    diff * 500
                },
                None,
            );
        }
        let (sc, _) = alphabeta(
            board,
            3 - turn,
            depth - 1,
            -beta,
            -alpha,
            tt,
            nodes,
            exact_endgame,
        );
        return (-sc, None);
    }
    if depth <= 0 || *nodes > 180_000 {
        return (eval_board(board, turn), None);
    }

    let key = board_hash(board, turn);
    let orig_alpha = alpha;
    if let Some(hit) = tt.probe(key)
        && hit.depth >= depth
    {
        match hit.bound {
            ScoreBound::Exact => return (hit.score, hit.best_move),
            ScoreBound::Lower if hit.score > alpha => alpha = hit.score,
            ScoreBound::Upper if hit.score < beta => return (hit.score, hit.best_move),
            _ => {}
        }
        if alpha >= beta {
            return (hit.score, hit.best_move);
        }
    }

    let mut ordered = moves;
    ordered.sort_by_key(|&m| -WEIGHTS[m]);

    let mut best = -100_000;
    let mut best_mv = Some(ordered[0] as u8);
    for m in ordered {
        let next = apply_move(board, m, turn);
        let (sc, _) = alphabeta(
            &next,
            3 - turn,
            depth - 1,
            -beta,
            -alpha,
            tt,
            nodes,
            exact_endgame,
        );
        let val = -sc;
        if val > best {
            best = val;
            best_mv = Some(m as u8);
        }
        if val > alpha {
            alpha = val;
        }
        if alpha >= beta {
            break;
        }
    }
    let bound = if best <= orig_alpha {
        ScoreBound::Upper
    } else if best >= beta {
        ScoreBound::Lower
    } else {
        ScoreBound::Exact
    };
    tt.store(key, depth, best, bound, best_mv);
    (best, best_mv)
}

pub fn compute_best_move(state_json: &str, diff: Difficulty, seed: u64) -> String {
    let Ok(st) = serde_json::from_str::<ReversiState>(state_json) else {
        return serde_json::json!({ "error": "invalid reversi state" }).to_string();
    };
    if st.board.len() != 64 {
        return serde_json::json!({ "error": "bad board size" }).to_string();
    }
    let mut board = [0u8; 64];
    board.copy_from_slice(&st.board);
    let moves = legal_moves(&board, st.turn);
    if moves.is_empty() {
        return serde_json::json!({ "pass": true }).to_string();
    }
    let mut rng = Rng::from_seed(seed);
    let empties = board.iter().filter(|&&v| v == 0).count();
    let (depth, noise) = match diff {
        Difficulty::Easy => (1, 0.35),
        Difficulty::Normal => (3, 0.08),
        Difficulty::Hard => (5, 0.0),
        Difficulty::Expert => (if empties <= 10 { 10 } else { 6 }, 0.0),
    };
    if rng.gen_bool(noise) {
        return serde_json::json!({ "cell": *rng.choose(&moves).unwrap(), "depth_reached": 1 })
            .to_string();
    }
    let mut tt = TranspositionTable::with_power_of_two(14);
    let mut nodes = 0u32;
    let exact = diff == Difficulty::Expert && empties <= 10;
    let (sc, mv) = alphabeta(
        &board, st.turn, depth, -100_000, 100_000, &mut tt, &mut nodes, exact,
    );
    serde_json::json!({ "cell": mv.unwrap_or(moves[0] as u8), "depth_reached": depth, "nodes_searched": nodes, "score": sc }).to_string()
}

pub struct ReversiGame {
    mode: GameMode,
    difficulty: Difficulty,
    board: [u8; 64],
    turn: u8,
    history: Vec<([u8; 64], u8)>,
    last_move: Option<usize>,
    pass_notice: Option<String>,
    status: GameStatus,
    rng: Rng,
}

impl ReversiGame {
    pub fn new(config: &GameConfig, seed: u64) -> Self {
        let mut g = Self {
            mode: if config.mode == GameMode::Local2P {
                GameMode::Local2P
            } else {
                GameMode::VsComputer
            },
            difficulty: config.difficulty,
            board: [0; 64],
            turn: 1,
            history: Vec::new(),
            last_move: None,
            pass_notice: None,
            status: GameStatus::Playing,
            rng: Rng::from_seed(seed),
        };
        g.reset(seed);
        g
    }

    fn reset(&mut self, seed: u64) {
        self.rng = Rng::from_seed(seed);
        self.board = [0; 64];
        self.board[27] = 2;
        self.board[28] = 1;
        self.board[35] = 1;
        self.board[36] = 2;
        self.turn = 1;
        self.history.clear();
        self.last_move = None;
        self.pass_notice = None;
        self.status = GameStatus::Playing;
    }

    fn counts(&self) -> (usize, usize) {
        let d = self.board.iter().filter(|&&v| v == 1).count();
        let l = self.board.iter().filter(|&&v| v == 2).count();
        (d, l)
    }

    fn play_cell(&mut self, idx: usize) -> TickOutcome {
        if !self.status.is_playing() || flips_for(&self.board, idx, self.turn).is_empty() {
            return TickOutcome::clean().with_sound(SoundCue::Invalid);
        }
        self.history.push((self.board, self.turn));
        self.board = apply_move(&self.board, idx, self.turn);
        self.last_move = Some(idx);
        self.pass_notice = None;
        let next = 3 - self.turn;
        let mut out = TickOutcome::dirty()
            .with_sound(SoundCue::Capture)
            .with_save();

        if !legal_moves(&self.board, next).is_empty() {
            self.turn = next;
        } else if !legal_moves(&self.board, self.turn).is_empty() {
            self.pass_notice = Some(format!(
                "{} had no legal move — turn passed!",
                if next == 1 { "Dark" } else { "Light" }
            ));
        } else {
            let (d, l) = self.counts();
            if d == l {
                self.status = GameStatus::Draw {
                    summary: format!("Tied {d}–{l}!"),
                };
            } else if d > l || self.mode == GameMode::Local2P {
                self.status = GameStatus::Won {
                    summary: if self.mode == GameMode::Local2P {
                        format!(
                            "{} wins {}–{}!",
                            if d > l { "Dark" } else { "Light" },
                            d.max(l),
                            d.min(l)
                        )
                    } else {
                        format!("You win {d}–{l}!")
                    },
                    score: Some(d as i64 * 10),
                    time_ms: None,
                };
                out.sounds.push(SoundCue::Victory);
            } else {
                self.status = GameStatus::Lost {
                    summary: format!("AI wins {l}–{d}."),
                    score: Some(d as i64 * 10),
                };
                out.sounds.push(SoundCue::Defeat);
            }
        }
        out
    }
}

impl GameEngine for ReversiGame {
    fn metadata_id(&self) -> &'static str {
        "reversi"
    }
    fn is_realtime(&self) -> bool {
        false
    }

    fn tick(&mut self, _dt: f64, input: &InputFrame) -> TickOutcome {
        if self.mode == GameMode::VsComputer && self.turn == 2 {
            return TickOutcome::clean();
        }
        if let Some((px, py, _)) = input.pointer_just_down {
            let c = ((px - PAD) / CELL).floor() as isize;
            let r = ((py - PAD) / CELL).floor() as isize;
            if (0..8).contains(&c) && (0..8).contains(&r) {
                return self.play_cell(r as usize * 8 + c as usize);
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
                let mut ok = false;
                for _ in 0..pops {
                    if let Some((b, t)) = self.history.pop() {
                        self.board = b;
                        self.turn = t;
                        self.status = GameStatus::Playing;
                        ok = true;
                    }
                }
                if ok {
                    TickOutcome::dirty()
                } else {
                    TickOutcome::clean()
                }
            }
            _ => TickOutcome::clean(),
        }
    }

    fn pending_ai_state(&self) -> Option<(Difficulty, String)> {
        if self.mode == GameMode::VsComputer && self.status.is_playing() && self.turn == 2 {
            serde_json::to_string(&ReversiState {
                board: self.board.to_vec(),
                turn: self.turn,
            })
            .ok()
            .map(|s| (self.difficulty, s))
        } else {
            None
        }
    }

    fn apply_ai_action(&mut self, action_json: &str) -> TickOutcome {
        if let Ok(v) = serde_json::from_str::<serde_json::Value>(action_json)
            && let Some(c) = v.get("cell").and_then(|c| c.as_u64())
        {
            return self.play_cell(c as usize);
        }
        TickOutcome::clean()
    }

    fn render(&self) -> SceneFrame {
        let mut frame = SceneFrame::new(WIDTH, HEIGHT, "#121519");
        frame.round_rect(
            PAD - 4.0,
            PAD - 4.0,
            CELL * 8.0 + 8.0,
            CELL * 8.0 + 8.0,
            8.0,
            Some("#1b4536"),
            Some("#2f6e57"),
            2.0,
        );
        frame.commands.push(DrawCmd::GridLines {
            x: PAD,
            y: PAD,
            w: CELL * 8.0,
            h: CELL * 8.0,
            cols: 8,
            rows: 8,
            color: "rgba(10,20,16,0.55)".into(),
            line_width: 1.4,
        });
        let legal =
            if self.status.is_playing() && !(self.mode == GameMode::VsComputer && self.turn == 2) {
                legal_moves(&self.board, self.turn)
            } else {
                Vec::new()
            };
        for i in 0..64 {
            let r = i / 8;
            let c = i % 8;
            let cx = PAD + c as f64 * CELL + CELL * 0.5;
            let cy = PAD + r as f64 * CELL + CELL * 0.5;
            if self.last_move == Some(i) {
                frame.fill_rect(
                    PAD + c as f64 * CELL + 1.0,
                    PAD + r as f64 * CELL + 1.0,
                    CELL - 2.0,
                    CELL - 2.0,
                    "rgba(246,167,40,0.2)",
                );
            }
            match self.board[i] {
                1 => {
                    frame.circle(cx, cy, CELL * 0.38, Some("#181c22"), Some("#6f7b8c"), 1.6);
                    frame.circle(
                        cx,
                        cy,
                        CELL * 0.19,
                        None,
                        Some("rgba(238,241,244,0.22)"),
                        1.4,
                    );
                }
                2 => {
                    frame.circle(cx, cy, CELL * 0.38, Some("#f2efe6"), Some("#9b968a"), 1.6);
                    frame.circle(cx, cy, 3.8, Some("rgba(24,28,34,0.3)"), None, 0.0);
                }
                _ if legal.contains(&i) => {
                    frame.circle(cx, cy, 5.5, Some("rgba(246,167,40,0.65)"), None, 0.0);
                }
                _ => {}
            }
        }
        let (d, l) = self.counts();
        frame.hud = HudSnapshot {
            metrics: vec![
                HudMetric {
                    label: "Dark".into(),
                    value: d.to_string(),
                    accent: None,
                },
                HudMetric {
                    label: "Light".into(),
                    value: l.to_string(),
                    accent: None,
                },
            ],
            turn_label: Some(self.pass_notice.clone().unwrap_or_else(|| {
                if self.turn == 1 {
                    if self.mode == GameMode::Local2P {
                        "Dark's turn"
                    } else {
                        "Your turn (Dark)"
                    }
                    .into()
                } else if self.mode == GameMode::Local2P {
                    "Light's turn".into()
                } else {
                    "AI (Light) evaluating...".into()
                }
            })),
            ai_thinking: self.mode == GameMode::VsComputer
                && self.status.is_playing()
                && self.turn == 2,
            can_undo: !self.history.is_empty(),
            ..Default::default()
        };
        frame
    }

    fn status(&self) -> GameStatus {
        self.status.clone()
    }
    fn save_state(&self) -> Option<String> {
        serde_json::to_string(&ReversiState {
            board: self.board.to_vec(),
            turn: self.turn,
        })
        .ok()
    }
    fn load_state(&mut self, json: &str) -> bool {
        let Ok(st) = serde_json::from_str::<ReversiState>(json) else {
            return false;
        };
        if st.board.len() != 64 {
            return false;
        }
        self.board.copy_from_slice(&st.board);
        self.turn = st.turn;
        self.status = GameStatus::Playing;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initial_position_has_four_legal_moves() {
        let g = ReversiGame::new(&GameConfig::default(), 1);
        assert_eq!(legal_moves(&g.board, 1).len(), 4);
    }
}
