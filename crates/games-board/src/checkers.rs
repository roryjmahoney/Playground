//! Checkers (8x8 American Draughts) — mandatory captures, multi-jump chain continuation,
//! promotion ending turn immediately per American rules, 40-ply quiet draw rule,
//! Local 2P, and iterative alpha-beta AI with king/back-rank/center heuristics.

use serde::{Deserialize, Serialize};

use playground_core::{
    Difficulty, GameCommand, GameConfig, GameEngine, GameMode, GameStatus, HudMetric, HudSnapshot,
    InputFrame, Rng, SceneFrame, SoundCue, TextAlign, TickOutcome,
};

const WIDTH: f64 = 520.0;
const HEIGHT: f64 = 520.0;
const PAD: f64 = 24.0;
const CELL: f64 = (WIDTH - PAD * 2.0) / 8.0;

// Piece encoding: 0=empty, 1=P1 Man (bottom->top), 2=P1 King, 3=P2 Man (top->bottom), 4=P2 King
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CheckersState {
    pub board: Vec<u8>,
    pub turn: u8, // 1=P1(Amber/bottom), 2=P2(Red/top)
    pub chain_sq: Option<usize>,
    pub quiet_plies: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct MoveStep {
    pub from: usize,
    pub to: usize,
    pub capture: Option<usize>,
}

fn piece_owner(p: u8) -> u8 {
    match p {
        1 | 2 => 1,
        3 | 4 => 2,
        _ => 0,
    }
}

fn is_king(p: u8) -> bool {
    p == 2 || p == 4
}

fn dirs_for(p: u8) -> &'static [(i32, i32)] {
    if is_king(p) {
        &[(-1, -1), (1, -1), (-1, 1), (1, 1)]
    } else if p == 1 {
        &[(-1, -1), (1, -1)]
    } else {
        &[(-1, 1), (1, 1)]
    }
}

fn captures_from(board: &[u8], sq: usize) -> Vec<MoveStep> {
    let p = board[sq];
    let owner = piece_owner(p);
    if owner == 0 {
        return Vec::new();
    }
    let r = (sq / 8) as i32;
    let c = (sq % 8) as i32;
    let mut out = Vec::new();
    for &(dc, dr) in dirs_for(p) {
        let mr = r + dr;
        let mc = c + dc;
        let tr = r + dr * 2;
        let tc = c + dc * 2;
        if (0..8).contains(&tr) && (0..8).contains(&tc) {
            let mid = (mr * 8 + mc) as usize;
            let dst = (tr * 8 + tc) as usize;
            if piece_owner(board[mid]) == 3 - owner && board[dst] == 0 {
                out.push(MoveStep {
                    from: sq,
                    to: dst,
                    capture: Some(mid),
                });
            }
        }
    }
    out
}

pub fn legal_steps(st: &CheckersState) -> Vec<MoveStep> {
    if let Some(csq) = st.chain_sq {
        return captures_from(&st.board, csq);
    }
    let mut caps = Vec::new();
    let mut quiet = Vec::new();
    for sq in 0..64 {
        let p = st.board[sq];
        if piece_owner(p) != st.turn {
            continue;
        }
        caps.extend(captures_from(&st.board, sq));
        if caps.is_empty() {
            let r = (sq / 8) as i32;
            let c = (sq % 8) as i32;
            for &(dc, dr) in dirs_for(p) {
                let nr = r + dr;
                let nc = c + dc;
                if (0..8).contains(&nr) && (0..8).contains(&nc) {
                    let dst = (nr * 8 + nc) as usize;
                    if st.board[dst] == 0 {
                        quiet.push(MoveStep {
                            from: sq,
                            to: dst,
                            capture: None,
                        });
                    }
                }
            }
        }
    }
    if !caps.is_empty() { caps } else { quiet }
}

fn apply_step(st: &CheckersState, mv: MoveStep) -> CheckersState {
    let mut next = st.clone();
    let mut p = next.board[mv.from];
    next.board[mv.from] = 0;
    next.board[mv.to] = p;
    let dst_r = mv.to / 8;
    let mut promoted = false;
    if p == 1 && dst_r == 0 {
        p = 2;
        next.board[mv.to] = p;
        promoted = true;
    } else if p == 3 && dst_r == 7 {
        p = 4;
        next.board[mv.to] = p;
        promoted = true;
    }
    if let Some(mid) = mv.capture {
        next.board[mid] = 0;
        next.quiet_plies = 0;
        // Per American Draughts tournament rules, promotion ends the turn immediately.
        if !promoted && !captures_from(&next.board, mv.to).is_empty() {
            next.chain_sq = Some(mv.to);
            return next;
        }
    } else {
        next.quiet_plies += 1;
    }
    next.chain_sq = None;
    next.turn = 3 - st.turn;
    next
}

fn eval_state(st: &CheckersState, player: u8) -> i32 {
    let mut sc = 0i32;
    for (sq, &p) in st.board.iter().enumerate() {
        if p == 0 {
            continue;
        }
        let owner = piece_owner(p);
        let r = sq / 8;
        let c = sq % 8;
        let center_bonus = if (2..=5).contains(&c) && (2..=5).contains(&r) {
            4
        } else {
            0
        };
        let val = match p {
            1 => 100 + (7 - r) as i32 * 4 + center_bonus + if r == 7 { 8 } else { 0 },
            2 => 175 + center_bonus,
            3 => 100 + r as i32 * 4 + center_bonus + if r == 0 { 8 } else { 0 },
            4 => 175 + center_bonus,
            _ => 0,
        };
        if owner == player {
            sc += val;
        } else {
            sc -= val;
        }
    }
    sc
}

fn alphabeta(
    st: &CheckersState,
    depth: i8,
    mut alpha: i32,
    mut beta: i32,
    root_turn: u8,
) -> (i32, Option<MoveStep>) {
    let moves = legal_steps(st);
    if moves.is_empty() {
        return (
            if st.turn == root_turn {
                -10_000
            } else {
                10_000
            },
            None,
        );
    }
    if st.quiet_plies >= 40 {
        return (0, None);
    }
    if depth <= 0 {
        return (eval_state(st, root_turn), None);
    }
    let maximizing = st.turn == root_turn;
    let mut best_mv = Some(moves[0]);
    if maximizing {
        let mut best = -20_000;
        for mv in moves {
            let next = apply_step(st, mv);
            let nd = if next.chain_sq.is_some() {
                depth
            } else {
                depth - 1
            };
            let (sc, _) = alphabeta(&next, nd, alpha, beta, root_turn);
            if sc > best {
                best = sc;
                best_mv = Some(mv);
            }
            alpha = alpha.max(best);
            if alpha >= beta {
                break;
            }
        }
        (best, best_mv)
    } else {
        let mut best = 20_000;
        for mv in moves {
            let next = apply_step(st, mv);
            let nd = if next.chain_sq.is_some() {
                depth
            } else {
                depth - 1
            };
            let (sc, _) = alphabeta(&next, nd, alpha, beta, root_turn);
            if sc < best {
                best = sc;
                best_mv = Some(mv);
            }
            beta = beta.min(best);
            if alpha >= beta {
                break;
            }
        }
        (best, best_mv)
    }
}

pub fn compute_best_move(state_json: &str, diff: Difficulty, seed: u64) -> String {
    let Ok(st) = serde_json::from_str::<CheckersState>(state_json) else {
        return serde_json::json!({ "error": "invalid checkers state" }).to_string();
    };
    let moves = legal_steps(&st);
    if moves.is_empty() {
        return serde_json::json!({ "error": "no legal moves" }).to_string();
    }
    let mut rng = Rng::from_seed(seed);
    let (depth, noise) = match diff {
        Difficulty::Easy => (1, 0.35),
        Difficulty::Normal => (3, 0.08),
        Difficulty::Hard => (5, 0.0),
        Difficulty::Expert => (7, 0.0),
    };
    let chosen = if rng.gen_bool(noise) {
        *rng.choose(&moves).unwrap()
    } else {
        alphabeta(&st, depth, -20_000, 20_000, st.turn)
            .1
            .unwrap_or(moves[0])
    };
    serde_json::to_string(&chosen).unwrap_or_else(|_| "{}".into())
}

fn initial_board() -> Vec<u8> {
    let mut b = vec![0u8; 64];
    for r in 0..8 {
        for c in 0..8 {
            if (r + c) % 2 == 1 {
                if r < 3 {
                    b[r * 8 + c] = 3;
                } else if r > 4 {
                    b[r * 8 + c] = 1;
                }
            }
        }
    }
    b
}

pub struct CheckersGame {
    mode: GameMode,
    difficulty: Difficulty,
    state: CheckersState,
    selected: Option<usize>,
    history: Vec<CheckersState>,
    status: GameStatus,
    rng: Rng,
}

impl CheckersGame {
    pub fn new(config: &GameConfig, seed: u64) -> Self {
        Self {
            mode: if config.mode == GameMode::Local2P {
                GameMode::Local2P
            } else {
                GameMode::VsComputer
            },
            difficulty: config.difficulty,
            state: CheckersState {
                board: initial_board(),
                turn: 1,
                chain_sq: None,
                quiet_plies: 0,
            },
            selected: None,
            history: Vec::new(),
            status: GameStatus::Playing,
            rng: Rng::from_seed(seed),
        }
    }

    fn reset(&mut self, seed: u64) {
        self.rng = Rng::from_seed(seed);
        self.state = CheckersState {
            board: initial_board(),
            turn: 1,
            chain_sq: None,
            quiet_plies: 0,
        };
        self.selected = None;
        self.history.clear();
        self.status = GameStatus::Playing;
    }

    fn exec_step(&mut self, mv: MoveStep) -> TickOutcome {
        self.history.push(self.state.clone());
        let was_cap = mv.capture.is_some();
        self.state = apply_step(&self.state, mv);
        self.selected = self.state.chain_sq;
        let mut out = TickOutcome::dirty()
            .with_sound(if was_cap {
                SoundCue::Capture
            } else {
                SoundCue::Move
            })
            .with_save();

        if self.state.quiet_plies >= 40 {
            self.status = GameStatus::Draw {
                summary: "Draw by 40 quiet plies.".into(),
            };
            return out;
        }
        if legal_steps(&self.state).is_empty() {
            let winner = 3 - self.state.turn;
            if winner == 1 || self.mode == GameMode::Local2P {
                self.status = GameStatus::Won {
                    summary: if self.mode == GameMode::Local2P {
                        format!("Player {winner} wins!")
                    } else {
                        "You win Checkers!".into()
                    },
                    score: Some(300),
                    time_ms: None,
                };
                out.sounds.push(SoundCue::Victory);
            } else {
                self.status = GameStatus::Lost {
                    summary: "AI captured or blocked all pieces.".into(),
                    score: Some(0),
                };
                out.sounds.push(SoundCue::Defeat);
            }
        }
        out
    }
}

impl GameEngine for CheckersGame {
    fn metadata_id(&self) -> &'static str {
        "checkers"
    }
    fn is_realtime(&self) -> bool {
        false
    }

    fn tick(&mut self, _dt: f64, input: &InputFrame) -> TickOutcome {
        if self.mode == GameMode::VsComputer && self.state.turn == 2 {
            return TickOutcome::clean();
        }
        if let Some((px, py, _)) = input.pointer_just_down {
            let c = ((px - PAD) / CELL).floor() as isize;
            let r = ((py - PAD) / CELL).floor() as isize;
            if !(0..8).contains(&c) || !(0..8).contains(&r) {
                return TickOutcome::clean();
            }
            let sq = r as usize * 8 + c as usize;
            let legal = legal_steps(&self.state);
            if let Some(sel) = self.selected
                && let Some(&mv) = legal.iter().find(|m| m.from == sel && m.to == sq)
            {
                return self.exec_step(mv);
            }
            if legal.iter().any(|m| m.from == sq) {
                self.selected = Some(sq);
                return TickOutcome::dirty();
            }
            self.selected = self.state.chain_sq;
            return TickOutcome::dirty();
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
                if let Some(prev) = self.history.pop() {
                    self.state = prev;
                    self.selected = self.state.chain_sq;
                    self.status = GameStatus::Playing;
                    TickOutcome::dirty()
                } else {
                    TickOutcome::clean()
                }
            }
            _ => TickOutcome::clean(),
        }
    }

    fn pending_ai_state(&self) -> Option<(Difficulty, String)> {
        if self.mode == GameMode::VsComputer && self.status.is_playing() && self.state.turn == 2 {
            serde_json::to_string(&self.state)
                .ok()
                .map(|s| (self.difficulty, s))
        } else {
            None
        }
    }

    fn apply_ai_action(&mut self, action_json: &str) -> TickOutcome {
        if let Ok(mv) = serde_json::from_str::<MoveStep>(action_json)
            && legal_steps(&self.state).contains(&mv)
        {
            return self.exec_step(mv);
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
            6.0,
            Some("#181c23"),
            Some("#3c4657"),
            2.0,
        );
        let legal = if self.status.is_playing()
            && !(self.mode == GameMode::VsComputer && self.state.turn == 2)
        {
            legal_steps(&self.state)
        } else {
            Vec::new()
        };
        let must_cap = legal.iter().any(|m| m.capture.is_some());

        for r in 0..8 {
            for c in 0..8 {
                let sq = r * 8 + c;
                let x = PAD + c as f64 * CELL;
                let y = PAD + r as f64 * CELL;
                let dark = (r + c) % 2 == 1;
                let is_sel = self.selected == Some(sq);
                let is_target = self
                    .selected
                    .is_some_and(|sel| legal.iter().any(|m| m.from == sel && m.to == sq));
                frame.fill_rect(
                    x,
                    y,
                    CELL,
                    CELL,
                    if is_sel {
                        "#473c22"
                    } else if dark {
                        "#2c343f"
                    } else {
                        "#d9d4c7"
                    },
                );
                if is_target {
                    frame.circle(
                        x + CELL * 0.5,
                        y + CELL * 0.5,
                        9.0,
                        Some("rgba(42,192,132,0.8)"),
                        None,
                        0.0,
                    );
                }
                let p = self.state.board[sq];
                if p > 0 {
                    let cx = x + CELL * 0.5;
                    let cy = y + CELL * 0.5;
                    let col = if piece_owner(p) == 1 {
                        "#f6a728"
                    } else {
                        "#e65245"
                    };
                    let movable = legal.iter().any(|m| m.from == sq);
                    frame.circle(
                        cx,
                        cy,
                        CELL * 0.37,
                        Some(col),
                        Some(if movable && must_cap {
                            "#2ac084"
                        } else {
                            "#111316"
                        }),
                        if movable && must_cap { 3.0 } else { 1.8 },
                    );
                    if is_king(p) {
                        frame.text(cx, cy + 1.0, "♛", "#111316", 20.0, true, TextAlign::Center);
                    } else if piece_owner(p) == 1 {
                        frame.circle(cx, cy, CELL * 0.2, None, Some("rgba(17,19,22,0.42)"), 2.0);
                    } else {
                        frame.circle(cx, cy, 4.5, Some("rgba(17,19,22,0.48)"), None, 0.0);
                    }
                }
            }
        }
        let p1_cnt = self
            .state
            .board
            .iter()
            .filter(|&&p| piece_owner(p) == 1)
            .count();
        let p2_cnt = self
            .state
            .board
            .iter()
            .filter(|&&p| piece_owner(p) == 2)
            .count();
        frame.hud = HudSnapshot {
            metrics: vec![
                HudMetric {
                    label: "Amber".into(),
                    value: p1_cnt.to_string(),
                    accent: None,
                },
                HudMetric {
                    label: "Red".into(),
                    value: p2_cnt.to_string(),
                    accent: None,
                },
            ],
            turn_label: Some(if self.state.chain_sq.is_some() {
                "Multi-jump required — continue capturing!".into()
            } else if must_cap && self.state.turn == 1 {
                "Mandatory capture available (green ring).".into()
            } else if self.state.turn == 1 {
                if self.mode == GameMode::Local2P {
                    "Player 1 (Amber)"
                } else {
                    "Your turn (Amber)"
                }
                .into()
            } else if self.mode == GameMode::Local2P {
                "Player 2 (Red)".into()
            } else {
                "AI (Red) calculating...".into()
            }),
            ai_thinking: self.mode == GameMode::VsComputer
                && self.status.is_playing()
                && self.state.turn == 2,
            can_undo: !self.history.is_empty(),
            ..Default::default()
        };
        frame
    }

    fn status(&self) -> GameStatus {
        self.status.clone()
    }
    fn save_state(&self) -> Option<String> {
        serde_json::to_string(&self.state).ok()
    }
    fn load_state(&mut self, json: &str) -> bool {
        let Ok(st) = serde_json::from_str::<CheckersState>(json) else {
            return false;
        };
        if st.board.len() != 64 {
            return false;
        }
        self.state = st;
        self.selected = self.state.chain_sq;
        self.status = GameStatus::Playing;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mandatory_capture_filters_out_quiet_moves() {
        let mut board = vec![0u8; 64];
        board[4 * 8 + 3] = 1;
        board[3 * 8 + 4] = 3;
        let st = CheckersState {
            board,
            turn: 1,
            chain_sq: None,
            quiet_plies: 0,
        };
        let legal = legal_steps(&st);
        assert_eq!(legal.len(), 1);
        assert_eq!(legal[0].to, 2 * 8 + 5);
        assert!(legal[0].capture.is_some());
    }

    #[test]
    fn promotion_ends_turn_immediately() {
        let mut board = vec![0u8; 64];
        board[2 * 8 + 3] = 1;
        board[8 + 4] = 3;
        board[8 + 6] = 3; // Potential second capture if King were allowed to continue
        let st = CheckersState {
            board,
            turn: 1,
            chain_sq: None,
            quiet_plies: 0,
        };
        let mv = MoveStep {
            from: 2 * 8 + 3,
            to: 5,
            capture: Some(12),
        };
        let next = apply_step(&st, mv);
        assert_eq!(next.board[5], 2); // Crowned
        assert_eq!(next.chain_sq, None);
        assert_eq!(next.turn, 2);
    }
}
