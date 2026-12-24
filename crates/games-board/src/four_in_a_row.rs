//! Four in a Row — 7x6 bitboard engine with O(1) win checks, iterative-deepening
//! Negamax + Alpha-Beta + Zobrist Transposition Table + center/threat ordering.

use serde::{Deserialize, Serialize};

use playground_core::{
    Difficulty, GameCommand, GameConfig, GameEngine, GameMode, GameStatus, HudMetric, HudSnapshot,
    InputFrame, Rng, SceneFrame, ScoreBound, SoundCue, TextAlign, TickOutcome, TranspositionTable,
};

const COLS: usize = 7;
const ROWS: usize = 6;
const WIDTH: f64 = 530.0;
const HEIGHT: f64 = 472.0;
const CELL: f64 = 68.0;
const OX: f64 = 27.0;
const OY: f64 = 46.0;
const COL_ORDER: [usize; 7] = [3, 2, 4, 1, 5, 0, 6];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FiarState {
    pub grid: Vec<u8>, // row 0 = bottom, row 5 = top; 0=empty, 1=P1(amber), 2=P2(vermilion)
    pub turn: u8,
}

#[derive(Debug, Clone, Copy)]
struct BitPos {
    pos: u64,  // current player's discs
    mask: u64, // all discs
    moves: u8,
}

impl BitPos {
    fn from_grid(grid: &[u8], turn: u8) -> Self {
        let mut pos = 0u64;
        let mut mask = 0u64;
        let mut moves = 0u8;
        for c in 0..COLS {
            for r in 0..ROWS {
                let v = grid[r * COLS + c];
                if v != 0 {
                    let bit = 1u64 << (c * 7 + r);
                    mask |= bit;
                    if v == turn {
                        pos |= bit;
                    }
                    moves += 1;
                }
            }
        }
        Self { pos, mask, moves }
    }

    #[inline]
    fn can_play(self, col: usize) -> bool {
        (self.mask & (1u64 << (col * 7 + (ROWS - 1)))) == 0
    }

    #[inline]
    fn play(self, col: usize) -> Self {
        let col_mask = 0x7fu64 << (col * 7);
        let new_mask = self.mask | ((self.mask + (1u64 << (col * 7))) & col_mask);
        let next_pos = self.pos ^ self.mask;
        Self {
            pos: next_pos,
            mask: new_mask,
            moves: self.moves + 1,
        }
    }

    #[inline]
    fn is_win(bits: u64) -> bool {
        let m = bits & (bits >> 7); // horiz
        if (m & (m >> 14)) != 0 {
            return true;
        }
        let m = bits & (bits >> 6); // diag /
        if (m & (m >> 12)) != 0 {
            return true;
        }
        let m = bits & (bits >> 8); // diag \
        if (m & (m >> 16)) != 0 {
            return true;
        }
        let m = bits & (bits >> 1); // vert
        (m & (m >> 2)) != 0
    }

    #[inline]
    fn key(self) -> u64 {
        self.pos.wrapping_add(self.mask) ^ self.pos.rotate_left(17) ^ self.mask.rotate_right(11)
    }

    fn eval(self) -> i32 {
        let opp = self.mask ^ self.pos;
        let mut score = 0i32;
        // Center column preference
        let center_col = 0x3fu64 << (3 * 7);
        score += (self.pos & center_col).count_ones() as i32 * 6;
        score -= (opp & center_col).count_ones() as i32 * 6;

        let score_window = |bits: [u64; 4]| -> i32 {
            let mut my = 0;
            let mut op = 0;
            for b in bits {
                if (self.pos & b) != 0 {
                    my += 1;
                } else if (opp & b) != 0 {
                    op += 1;
                }
            }
            if my > 0 && op == 0 {
                match my {
                    3 => 28,
                    2 => 6,
                    _ => 1,
                }
            } else if op > 0 && my == 0 {
                match op {
                    3 => -30,
                    2 => -6,
                    _ => -1,
                }
            } else {
                0
            }
        };

        let bit = |c: usize, r: usize| 1u64 << (c * 7 + r);
        for r in 0..ROWS {
            for c in 0..COLS - 3 {
                score += score_window([bit(c, r), bit(c + 1, r), bit(c + 2, r), bit(c + 3, r)]);
            }
        }
        for c in 0..COLS {
            for r in 0..ROWS - 3 {
                score += score_window([bit(c, r), bit(c, r + 1), bit(c, r + 2), bit(c, r + 3)]);
            }
        }
        for c in 0..COLS - 3 {
            for r in 0..ROWS - 3 {
                score += score_window([
                    bit(c, r),
                    bit(c + 1, r + 1),
                    bit(c + 2, r + 2),
                    bit(c + 3, r + 3),
                ]);
                score += score_window([
                    bit(c, r + 3),
                    bit(c + 1, r + 2),
                    bit(c + 2, r + 1),
                    bit(c + 3, r),
                ]);
            }
        }
        score
    }
}

fn negamax(
    bp: BitPos,
    depth: i8,
    mut alpha: i32,
    beta: i32,
    tt: &mut TranspositionTable<u8>,
    nodes: &mut u32,
) -> (i32, Option<u8>) {
    *nodes += 1;
    let opp = bp.mask ^ bp.pos;
    if BitPos::is_win(opp) {
        return (-100_000 + bp.moves as i32 * 10, None);
    }
    if bp.moves >= 42 {
        return (0, None);
    }
    if depth == 0 {
        return (bp.eval(), None);
    }

    let key = bp.key();
    let orig_alpha = alpha;
    let mut tt_move = None;
    if let Some(hit) = tt.probe(key) {
        tt_move = hit.best_move;
        if hit.depth >= depth {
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
    }

    // Immediate winning check first
    for &c in &COL_ORDER {
        if bp.can_play(c) {
            let child = bp.play(c);
            let just_played = child.mask ^ child.pos;
            if BitPos::is_win(just_played) {
                let sc = 100_000 - child.moves as i32 * 10;
                tt.store(key, depth, sc, ScoreBound::Exact, Some(c as u8));
                return (sc, Some(c as u8));
            }
        }
    }

    let mut order = COL_ORDER;
    if let Some(tm) = tt_move
        && let Some(pos) = order.iter().position(|&x| x == tm as usize)
    {
        order.swap(0, pos);
    }

    let mut best_score = -200_000;
    let mut best_col = None;
    for c in order {
        if !bp.can_play(c) {
            continue;
        }
        let child = bp.play(c);
        let (sc, _) = negamax(child, depth - 1, -beta, -alpha, tt, nodes);
        let val = -sc;
        if val > best_score {
            best_score = val;
            best_col = Some(c as u8);
        }
        if val > alpha {
            alpha = val;
        }
        if alpha >= beta {
            break;
        }
    }

    let bound = if best_score <= orig_alpha {
        ScoreBound::Upper
    } else if best_score >= beta {
        ScoreBound::Lower
    } else {
        ScoreBound::Exact
    };
    tt.store(key, depth, best_score, bound, best_col);
    (best_score, best_col)
}

pub fn compute_best_move(state_json: &str, diff: Difficulty, seed: u64) -> String {
    let Ok(st) = serde_json::from_str::<FiarState>(state_json) else {
        return serde_json::json!({ "error": "invalid state" }).to_string();
    };
    let bp = BitPos::from_grid(&st.grid, st.turn);
    let mut rng = Rng::from_seed(seed);
    let legal: Vec<usize> = COL_ORDER
        .iter()
        .copied()
        .filter(|&c| bp.can_play(c))
        .collect();
    if legal.is_empty() {
        return serde_json::json!({ "error": "board full" }).to_string();
    }

    let (max_depth, noise) = match diff {
        Difficulty::Easy => (2, 0.35),
        Difficulty::Normal => (4, 0.08),
        Difficulty::Hard => (7, 0.0),
        Difficulty::Expert => (10, 0.0),
    };

    if rng.gen_bool(noise) {
        let col = *rng.choose(&legal).unwrap();
        return serde_json::json!({ "col": col, "depth_reached": 1, "nodes_searched": 1 })
            .to_string();
    }

    let mut tt = TranspositionTable::with_power_of_two(15);
    let mut nodes = 0u32;
    let mut best_col = legal[0];
    let mut best_score = 0;
    let mut reached = 1i8;
    for d in 1..=max_depth {
        let (sc, mv) = negamax(bp, d, -200_000, 200_000, &mut tt, &mut nodes);
        if let Some(c) = mv {
            best_col = c as usize;
            best_score = sc;
            reached = d;
        }
        if sc > 90_000 || nodes > 250_000 {
            break;
        }
    }

    serde_json::json!({
        "col": best_col,
        "depth_reached": reached,
        "nodes_searched": nodes,
        "score": best_score,
    })
    .to_string()
}

fn find_win_four(grid: &[u8]) -> Option<(u8, Vec<(usize, usize)>)> {
    let dirs = [(1i32, 0i32), (0, 1), (1, 1), (1, -1)];
    for r in 0..ROWS {
        for c in 0..COLS {
            let p = grid[r * COLS + c];
            if p == 0 {
                continue;
            }
            for (dc, dr) in dirs {
                let mut cells = vec![(c, r)];
                let mut ok = true;
                for k in 1..4 {
                    let nc = c as i32 + dc * k;
                    let nr = r as i32 + dr * k;
                    if nc < 0
                        || nc >= COLS as i32
                        || nr < 0
                        || nr >= ROWS as i32
                        || grid[nr as usize * COLS + nc as usize] != p
                    {
                        ok = false;
                        break;
                    }
                    cells.push((nc as usize, nr as usize));
                }
                if ok {
                    return Some((p, cells));
                }
            }
        }
    }
    None
}

type FiarHistoryEntry = (Vec<u8>, u8, Option<(usize, usize)>);

pub struct FourInARowGame {
    mode: GameMode,
    difficulty: Difficulty,
    grid: Vec<u8>,
    turn: u8,
    history: Vec<FiarHistoryEntry>,
    last_cell: Option<(usize, usize)>,
    win_cells: Vec<(usize, usize)>,
    status: GameStatus,
    rng: Rng,
}

impl FourInARowGame {
    pub fn new(config: &GameConfig, seed: u64) -> Self {
        Self {
            mode: if config.mode == GameMode::Local2P {
                GameMode::Local2P
            } else {
                GameMode::VsComputer
            },
            difficulty: config.difficulty,
            grid: vec![0; COLS * ROWS],
            turn: 1,
            history: Vec::new(),
            last_cell: None,
            win_cells: Vec::new(),
            status: GameStatus::Playing,
            rng: Rng::from_seed(seed),
        }
    }

    fn reset(&mut self, seed: u64) {
        self.rng = Rng::from_seed(seed);
        self.grid = vec![0; COLS * ROWS];
        self.turn = 1;
        self.history.clear();
        self.last_cell = None;
        self.win_cells.clear();
        self.status = GameStatus::Playing;
    }

    fn drop_col(&mut self, col: usize) -> TickOutcome {
        if !self.status.is_playing() || col >= COLS {
            return TickOutcome::clean();
        }
        let Some(row) = (0..ROWS).find(|&r| self.grid[r * COLS + col] == 0) else {
            return TickOutcome::clean().with_sound(SoundCue::Invalid);
        };
        self.history
            .push((self.grid.clone(), self.turn, self.last_cell));
        self.grid[row * COLS + col] = self.turn;
        self.last_cell = Some((col, row));
        let mut out = TickOutcome::dirty().with_sound(SoundCue::Move).with_save();

        if let Some((w, cells)) = find_win_four(&self.grid) {
            self.win_cells = cells;
            if w == 1 || self.mode == GameMode::Local2P {
                self.status = GameStatus::Won {
                    summary: if self.mode == GameMode::Local2P {
                        format!("Player {} connects four!", w)
                    } else {
                        "You connected four against the AI!".into()
                    },
                    score: Some(250),
                    time_ms: None,
                };
                out.sounds.push(SoundCue::Victory);
            } else {
                self.status = GameStatus::Lost {
                    summary: "AI connected four.".into(),
                    score: Some(0),
                };
                out.sounds.push(SoundCue::Defeat);
            }
            return out;
        }
        if self.grid.iter().all(|&v| v != 0) {
            self.status = GameStatus::Draw {
                summary: "Board full — draw!".into(),
            };
            out.sounds.push(SoundCue::Clear);
            return out;
        }
        self.turn = 3 - self.turn;
        out
    }
}

impl GameEngine for FourInARowGame {
    fn metadata_id(&self) -> &'static str {
        "four-in-a-row"
    }
    fn is_realtime(&self) -> bool {
        false
    }

    fn tick(&mut self, _dt: f64, input: &InputFrame) -> TickOutcome {
        if self.mode == GameMode::VsComputer && self.turn == 2 {
            return TickOutcome::clean();
        }
        if let Some((px, _, _)) = input.pointer_just_down {
            let col = ((px - OX) / CELL).floor() as isize;
            if (0..COLS as isize).contains(&col) {
                return self.drop_col(col as usize);
            }
        }
        for c in 1..=7 {
            if input.key_pressed(&c.to_string()) {
                return self.drop_col(c - 1);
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
                    if let Some((g, t, l)) = self.history.pop() {
                        self.grid = g;
                        self.turn = t;
                        self.last_cell = l;
                        self.win_cells.clear();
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
            _ => TickOutcome::clean(),
        }
    }

    fn pending_ai_state(&self) -> Option<(Difficulty, String)> {
        if self.mode == GameMode::VsComputer && self.status.is_playing() && self.turn == 2 {
            serde_json::to_string(&FiarState {
                grid: self.grid.clone(),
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
            && let Some(c) = v.get("col").and_then(|c| c.as_u64())
        {
            return self.drop_col(c as usize);
        }
        TickOutcome::clean()
    }

    fn render(&self) -> SceneFrame {
        let mut frame = SceneFrame::new(WIDTH, HEIGHT, "#121519");
        // Column indices across top
        for c in 0..COLS {
            frame.text(
                OX + c as f64 * CELL + CELL * 0.5,
                24.0,
                (c + 1).to_string(),
                "#7b8798",
                13.0,
                true,
                TextAlign::Center,
            );
        }
        frame.round_rect(
            OX - 6.0,
            OY - 6.0,
            COLS as f64 * CELL + 12.0,
            ROWS as f64 * CELL + 12.0,
            12.0,
            Some("#1b3453"),
            Some("#335c8f"),
            2.0,
        );
        for r in 0..ROWS {
            for c in 0..COLS {
                let cx = OX + c as f64 * CELL + CELL * 0.5;
                let cy = OY + (ROWS - 1 - r) as f64 * CELL + CELL * 0.5;
                let v = self.grid[r * COLS + c];
                let is_win = self.win_cells.contains(&(c, r));
                let is_last = self.last_cell == Some((c, r));
                let fill = match v {
                    1 => "#f6a728",
                    2 => "#e65245",
                    _ => "#0f141c",
                };
                let stroke = if is_win {
                    "#2ac084"
                } else if is_last {
                    "#eef1f4"
                } else {
                    "#132338"
                };
                frame.circle(
                    cx,
                    cy,
                    CELL * 0.4,
                    Some(fill),
                    Some(stroke),
                    if is_win {
                        4.0
                    } else if is_last {
                        2.5
                    } else {
                        1.5
                    },
                );
                if v == 1 {
                    frame.circle(cx, cy, CELL * 0.21, None, Some("rgba(17,19,22,0.45)"), 2.4);
                } else if v == 2 {
                    frame.commands.push(playground_core::DrawCmd::Polygon {
                        points: vec![
                            (cx, cy - 10.0),
                            (cx + 10.0, cy),
                            (cx, cy + 10.0),
                            (cx - 10.0, cy),
                        ],
                        fill: Some("rgba(17,19,22,0.42)".into()),
                        stroke: None,
                        stroke_width: 0.0,
                    });
                }
            }
        }
        frame.hud = HudSnapshot {
            metrics: vec![
                HudMetric {
                    label: "Discs".into(),
                    value: self.grid.iter().filter(|&&v| v != 0).count().to_string(),
                    accent: None,
                },
                HudMetric {
                    label: "Turn".into(),
                    value: if self.turn == 1 {
                        "Amber".into()
                    } else {
                        "Red".into()
                    },
                    accent: None,
                },
            ],
            turn_label: Some(if self.turn == 1 {
                if self.mode == GameMode::Local2P {
                    "Player 1 (Amber)"
                } else {
                    "Your turn (Amber)"
                }
                .into()
            } else if self.mode == GameMode::Local2P {
                "Player 2 (Red)".into()
            } else {
                "AI (Red) searching bitboard...".into()
            }),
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
        serde_json::to_string(&FiarState {
            grid: self.grid.clone(),
            turn: self.turn,
        })
        .ok()
    }
    fn load_state(&mut self, json: &str) -> bool {
        let Ok(st) = serde_json::from_str::<FiarState>(json) else {
            return false;
        };
        if st.grid.len() != COLS * ROWS {
            return false;
        }
        self.grid = st.grid;
        self.turn = st.turn;
        self.win_cells.clear();
        self.status = GameStatus::Playing;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ai_blocks_immediate_vertical_threat() {
        let mut grid = vec![0u8; COLS * ROWS];
        grid[3] = 1;
        grid[COLS + 3] = 1;
        grid[2 * COLS + 3] = 1;
        let json = serde_json::to_string(&FiarState { grid, turn: 2 }).unwrap();
        let resp: serde_json::Value =
            serde_json::from_str(&compute_best_move(&json, Difficulty::Hard, 1)).unwrap();
        assert_eq!(resp["col"].as_u64(), Some(3));
    }
}
