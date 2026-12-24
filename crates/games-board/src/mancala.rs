//! Mancala (Kalah 6 pits, 4 seeds) — documented sowing, free bonus turns,
//! opposite-pit capture, end sweep, Local 2P, and multi-turn alpha-beta AI.

use serde::{Deserialize, Serialize};

use playground_core::{
    Difficulty, GameCommand, GameConfig, GameEngine, GameMode, GameStatus, HudMetric, HudSnapshot,
    InputFrame, Rng, SceneFrame, SoundCue, TextAlign, TickOutcome,
};

const WIDTH: f64 = 680.0;
const HEIGHT: f64 = 300.0;

// Indices: 0..=5 = P1 bottom pits (left->right), 6 = P1 store (right),
//          7..=12 = P2 top pits (right->left), 13 = P2 store (left)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MancalaState {
    pub pits: [u8; 14],
    pub turn: u8, // 0=P1, 1=P2
}

impl Default for MancalaState {
    fn default() -> Self {
        Self {
            pits: [4, 4, 4, 4, 4, 4, 0, 4, 4, 4, 4, 4, 4, 0],
            turn: 0,
        }
    }
}

fn legal_pits(st: &MancalaState) -> Vec<usize> {
    let range = if st.turn == 0 { 0..6 } else { 7..13 };
    range.filter(|&i| st.pits[i] > 0).collect()
}

fn sow(st: &MancalaState, pit: usize) -> (MancalaState, bool, bool, bool) {
    let mut next = st.clone();
    let mut seeds = next.pits[pit];
    next.pits[pit] = 0;
    let my_store = if st.turn == 0 { 6 } else { 13 };
    let opp_store = if st.turn == 0 { 13 } else { 6 };
    let mut idx = pit;
    while seeds > 0 {
        idx = (idx + 1) % 14;
        if idx == opp_store {
            continue;
        }
        next.pits[idx] += 1;
        seeds -= 1;
    }

    let mut extra_turn = idx == my_store;
    let mut captured = false;

    // Opposite pit capture rule: last seed lands in own empty pit (now == 1) opposite non-empty enemy pit
    let on_own_side = if st.turn == 0 {
        idx < 6
    } else {
        (7..13).contains(&idx)
    };
    if on_own_side && next.pits[idx] == 1 {
        let opp = 12 - idx;
        if next.pits[opp] > 0 {
            let loot = next.pits[opp] + next.pits[idx];
            next.pits[opp] = 0;
            next.pits[idx] = 0;
            next.pits[my_store] += loot;
            captured = true;
        }
    }

    // Check game end sweep
    let p1_empty = next.pits[0..6].iter().all(|&s| s == 0);
    let p2_empty = next.pits[7..13].iter().all(|&s| s == 0);
    let game_over = p1_empty || p2_empty;
    if game_over {
        let s1: u8 = next.pits[0..6].iter().sum();
        let s2: u8 = next.pits[7..13].iter().sum();
        next.pits[6] += s1;
        next.pits[13] += s2;
        for i in 0..6 {
            next.pits[i] = 0;
            next.pits[7 + i] = 0;
        }
        extra_turn = false;
    } else if !extra_turn {
        next.turn = 1 - st.turn;
    }
    (next, extra_turn, captured, game_over)
}

fn eval(st: &MancalaState, root_turn: u8) -> i32 {
    let my_store = if root_turn == 0 { 6 } else { 13 };
    let op_store = if root_turn == 0 { 13 } else { 6 };
    let my_range = if root_turn == 0 { 0..6 } else { 7..13 };
    let op_range = if root_turn == 0 { 7..13 } else { 0..6 };
    let store_diff = st.pits[my_store] as i32 - st.pits[op_store] as i32;
    let side_diff = st.pits[my_range].iter().map(|&x| x as i32).sum::<i32>()
        - st.pits[op_range].iter().map(|&x| x as i32).sum::<i32>();
    store_diff * 10 + side_diff * 2
}

fn search(
    st: &MancalaState,
    depth: i8,
    mut alpha: i32,
    mut beta: i32,
    root_turn: u8,
) -> (i32, Option<usize>) {
    let legal = legal_pits(st);
    if depth <= 0 || legal.is_empty() {
        return (eval(st, root_turn), None);
    }
    let maximizing = st.turn == root_turn;
    let mut best_mv = Some(legal[0]);
    if maximizing {
        let mut best = -10_000;
        for p in legal {
            let (next, extra, _, over) = sow(st, p);
            let nd = if extra && !over { depth } else { depth - 1 };
            let (sc, _) = if over {
                (eval(&next, root_turn) * 5, None)
            } else {
                search(&next, nd, alpha, beta, root_turn)
            };
            if sc > best {
                best = sc;
                best_mv = Some(p);
            }
            alpha = alpha.max(best);
            if alpha >= beta {
                break;
            }
        }
        (best, best_mv)
    } else {
        let mut best = 10_000;
        for p in legal {
            let (next, extra, _, over) = sow(st, p);
            let nd = if extra && !over { depth } else { depth - 1 };
            let (sc, _) = if over {
                (eval(&next, root_turn) * 5, None)
            } else {
                search(&next, nd, alpha, beta, root_turn)
            };
            if sc < best {
                best = sc;
                best_mv = Some(p);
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
    let Ok(st) = serde_json::from_str::<MancalaState>(state_json) else {
        return serde_json::json!({ "error": "invalid mancala state" }).to_string();
    };
    let legal = legal_pits(&st);
    if legal.is_empty() {
        return serde_json::json!({ "error": "no legal pits" }).to_string();
    }
    let mut rng = Rng::from_seed(seed);
    let (depth, noise) = match diff {
        Difficulty::Easy => (1, 0.35),
        Difficulty::Normal => (3, 0.08),
        Difficulty::Hard => (5, 0.0),
        Difficulty::Expert => (7, 0.0),
    };
    if rng.gen_bool(noise) {
        return serde_json::json!({ "pit": *rng.choose(&legal).unwrap() }).to_string();
    }
    let (sc, mv) = search(&st, depth, -10_000, 10_000, st.turn);
    serde_json::json!({ "pit": mv.unwrap_or(legal[0]), "depth_reached": depth, "score": sc })
        .to_string()
}

pub struct MancalaGame {
    mode: GameMode,
    difficulty: Difficulty,
    state: MancalaState,
    history: Vec<MancalaState>,
    notice: Option<String>,
    status: GameStatus,
    rng: Rng,
}

impl MancalaGame {
    pub fn new(config: &GameConfig, seed: u64) -> Self {
        Self {
            mode: if config.mode == GameMode::Local2P {
                GameMode::Local2P
            } else {
                GameMode::VsComputer
            },
            difficulty: config.difficulty,
            state: MancalaState::default(),
            history: Vec::new(),
            notice: None,
            status: GameStatus::Playing,
            rng: Rng::from_seed(seed),
        }
    }

    fn reset(&mut self, seed: u64) {
        self.rng = Rng::from_seed(seed);
        self.state = MancalaState::default();
        self.history.clear();
        self.notice = None;
        self.status = GameStatus::Playing;
    }

    fn play_pit(&mut self, pit: usize) -> TickOutcome {
        if !self.status.is_playing() || !legal_pits(&self.state).contains(&pit) {
            return TickOutcome::clean().with_sound(SoundCue::Invalid);
        }
        self.history.push(self.state.clone());
        let actor = self.state.turn;
        let (next, extra, captured, over) = sow(&self.state, pit);
        self.state = next;
        let mut out = TickOutcome::dirty().with_save();
        out.sounds.push(if captured {
            SoundCue::Capture
        } else if extra {
            SoundCue::PowerUp
        } else {
            SoundCue::Move
        });

        if over {
            let s1 = self.state.pits[6];
            let s2 = self.state.pits[13];
            if s1 == s2 {
                self.status = GameStatus::Draw {
                    summary: format!("Tied {s1}–{s2}!"),
                };
            } else if s1 > s2 || self.mode == GameMode::Local2P {
                self.status = GameStatus::Won {
                    summary: if self.mode == GameMode::Local2P {
                        format!(
                            "Player {} wins {}–{}!",
                            if s1 > s2 { 1 } else { 2 },
                            s1.max(s2),
                            s1.min(s2)
                        )
                    } else {
                        format!("You win {s1}–{s2}!")
                    },
                    score: Some(s1 as i64 * 10),
                    time_ms: None,
                };
                out.sounds.push(SoundCue::Victory);
            } else {
                self.status = GameStatus::Lost {
                    summary: format!("AI wins {s2}–{s1}."),
                    score: Some(s1 as i64 * 10),
                };
                out.sounds.push(SoundCue::Defeat);
            }
            return out;
        }

        self.notice = if extra {
            Some(format!(
                "{} earned a bonus turn!",
                if actor == 0 {
                    "P1"
                } else if self.mode == GameMode::Local2P {
                    "P2"
                } else {
                    "AI"
                }
            ))
        } else if captured {
            Some("Opposite pit captured!".into())
        } else {
            None
        };
        out
    }

    fn pit_rect(pit: usize) -> (f64, f64, f64, f64) {
        let pw = 74.0;
        let ph = 92.0;
        let gap = 10.0;
        let start_x = 100.0;
        if pit < 6 {
            (start_x + pit as f64 * (pw + gap), 160.0, pw, ph)
        } else {
            // Top row runs right-to-left: pit 7 is rightmost
            let col = 12 - pit;
            (start_x + col as f64 * (pw + gap), 48.0, pw, ph)
        }
    }
}

impl GameEngine for MancalaGame {
    fn metadata_id(&self) -> &'static str {
        "mancala"
    }
    fn is_realtime(&self) -> bool {
        false
    }

    fn tick(&mut self, _dt: f64, input: &InputFrame) -> TickOutcome {
        if self.mode == GameMode::VsComputer && self.state.turn == 1 {
            return TickOutcome::clean();
        }
        if let Some((px, py, _)) = input.pointer_just_down {
            for pit in legal_pits(&self.state) {
                let (x, y, w, h) = Self::pit_rect(pit);
                if px >= x && px <= x + w && py >= y && py <= y + h {
                    return self.play_pit(pit);
                }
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
                if let Some(prev) = self.history.pop() {
                    self.state = prev;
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
        if self.mode == GameMode::VsComputer && self.status.is_playing() && self.state.turn == 1 {
            serde_json::to_string(&self.state)
                .ok()
                .map(|s| (self.difficulty, s))
        } else {
            None
        }
    }

    fn apply_ai_action(&mut self, action_json: &str) -> TickOutcome {
        if let Ok(v) = serde_json::from_str::<serde_json::Value>(action_json)
            && let Some(p) = v.get("pit").and_then(|c| c.as_u64())
        {
            return self.play_pit(p as usize);
        }
        TickOutcome::clean()
    }

    fn render(&self) -> SceneFrame {
        let mut frame = SceneFrame::new(WIDTH, HEIGHT, "#121519");
        // Timber tray
        frame.round_rect(
            16.0,
            26.0,
            WIDTH - 32.0,
            HEIGHT - 52.0,
            16.0,
            Some("#2c241d"),
            Some("#5c4a38"),
            2.0,
        );
        // P2 store (left) & P1 store (right)
        frame.round_rect(
            30.0,
            48.0,
            56.0,
            204.0,
            24.0,
            Some("#1b1612"),
            Some("#e65245"),
            1.6,
        );
        frame.text(
            58.0,
            150.0,
            self.state.pits[13].to_string(),
            "#eef1f4",
            26.0,
            true,
            TextAlign::Center,
        );
        frame.round_rect(
            WIDTH - 86.0,
            48.0,
            56.0,
            204.0,
            24.0,
            Some("#1b1612"),
            Some("#f6a728"),
            1.6,
        );
        frame.text(
            WIDTH - 58.0,
            150.0,
            self.state.pits[6].to_string(),
            "#eef1f4",
            26.0,
            true,
            TextAlign::Center,
        );

        let legal = legal_pits(&self.state);
        for pit in (0..6).chain(7..13) {
            let (x, y, w, h) = Self::pit_rect(pit);
            let active = self.status.is_playing()
                && legal.contains(&pit)
                && !(self.mode == GameMode::VsComputer && self.state.turn == 1);
            let border = if active {
                if pit < 6 { "#f6a728" } else { "#e65245" }
            } else {
                "#46392d"
            };
            frame.round_rect(
                x,
                y,
                w,
                h,
                14.0,
                Some("#1b1612"),
                Some(border),
                if active { 2.0 } else { 1.0 },
            );
            let seeds = self.state.pits[pit];
            frame.text(
                x + w * 0.5,
                y + h * 0.5,
                seeds.to_string(),
                if seeds > 0 { "#eef1f4" } else { "#5e544b" },
                24.0,
                true,
                TextAlign::Center,
            );
        }

        frame.hud = HudSnapshot {
            metrics: vec![
                HudMetric {
                    label: "P1 Store".into(),
                    value: self.state.pits[6].to_string(),
                    accent: None,
                },
                HudMetric {
                    label: if self.mode == GameMode::Local2P {
                        "P2 Store"
                    } else {
                        "AI Store"
                    }
                    .into(),
                    value: self.state.pits[13].to_string(),
                    accent: None,
                },
            ],
            turn_label: Some(self.notice.clone().unwrap_or_else(|| {
                if self.state.turn == 0 {
                    if self.mode == GameMode::Local2P {
                        "Player 1 (Bottom row)"
                    } else {
                        "Your turn (Bottom row)"
                    }
                    .into()
                } else if self.mode == GameMode::Local2P {
                    "Player 2 (Top row)".into()
                } else {
                    "AI (Top row) calculating...".into()
                }
            })),
            ai_thinking: self.mode == GameMode::VsComputer
                && self.status.is_playing()
                && self.state.turn == 1,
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
        let Ok(st) = serde_json::from_str::<MancalaState>(json) else {
            return false;
        };
        self.state = st;
        self.status = GameStatus::Playing;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pit_2_grants_bonus_turn_on_opening() {
        let st = MancalaState::default();
        let (next, extra, _, _) = sow(&st, 2);
        assert!(extra);
        assert_eq!(next.pits[6], 1);
        assert_eq!(next.turn, 0);
    }

    #[test]
    fn capture_rule_takes_opposite_seeds() {
        let st = MancalaState {
            pits: [1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 5, 0, 0],
            ..Default::default()
        };
        let (next, _, captured, _) = sow(&st, 0);
        assert!(captured);
        assert_eq!(next.pits[6], 6);
    }
}
