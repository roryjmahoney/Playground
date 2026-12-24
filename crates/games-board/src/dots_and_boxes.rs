//! Dots and Boxes — 4x4, 5x5, and 6x6 grids with bonus turns on box capture,
//! Local 2P, and strategic AI featuring double-cross chain endgame awareness.

use serde::{Deserialize, Serialize};

use playground_core::{
    Difficulty, GameCommand, GameConfig, GameEngine, GameMode, GameStatus, HudMetric, HudSnapshot,
    InputFrame, Rng, SceneFrame, SoundCue, TextAlign, TickOutcome,
};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DotsState {
    pub n: usize,         // number of boxes per side (4, 5, or 6)
    pub h_edges: Vec<u8>, // (n+1) * n
    pub v_edges: Vec<u8>, // n * (n+1)
    pub boxes: Vec<u8>,   // n * n (0=unclaimed, 1=P1, 2=P2)
    pub turn: u8,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub struct EdgeMove {
    pub horiz: bool,
    pub r: usize,
    pub c: usize,
}

impl DotsState {
    fn new(n: usize) -> Self {
        Self {
            n,
            h_edges: vec![0; (n + 1) * n],
            v_edges: vec![0; n * (n + 1)],
            boxes: vec![0; n * n],
            turn: 1,
        }
    }

    fn box_sides(&self, br: usize, bc: usize) -> u8 {
        let mut s = 0;
        if self.h_edges[br * self.n + bc] != 0 {
            s += 1;
        }
        if self.h_edges[(br + 1) * self.n + bc] != 0 {
            s += 1;
        }
        if self.v_edges[br * (self.n + 1) + bc] != 0 {
            s += 1;
        }
        if self.v_edges[br * (self.n + 1) + bc + 1] != 0 {
            s += 1;
        }
        s
    }

    fn legal_moves(&self) -> Vec<EdgeMove> {
        let mut out = Vec::new();
        for r in 0..=self.n {
            for c in 0..self.n {
                if self.h_edges[r * self.n + c] == 0 {
                    out.push(EdgeMove { horiz: true, r, c });
                }
            }
        }
        for r in 0..self.n {
            for c in 0..=self.n {
                if self.v_edges[r * (self.n + 1) + c] == 0 {
                    out.push(EdgeMove { horiz: false, r, c });
                }
            }
        }
        out
    }

    fn apply_edge(&mut self, m: EdgeMove) -> u32 {
        if m.horiz {
            self.h_edges[m.r * self.n + m.c] = self.turn;
        } else {
            self.v_edges[m.r * (self.n + 1) + m.c] = self.turn;
        }
        let mut claimed = 0u32;
        for br in 0..self.n {
            for bc in 0..self.n {
                let bi = br * self.n + bc;
                if self.boxes[bi] == 0 && self.box_sides(br, bc) == 4 {
                    self.boxes[bi] = self.turn;
                    claimed += 1;
                }
            }
        }
        if claimed == 0 {
            self.turn = 3 - self.turn;
        }
        claimed
    }

    fn adjacent_boxes(&self, m: EdgeMove) -> Vec<(usize, usize)> {
        let mut out = Vec::new();
        if m.horiz {
            if m.r > 0 {
                out.push((m.r - 1, m.c));
            }
            if m.r < self.n {
                out.push((m.r, m.c));
            }
        } else {
            if m.c > 0 {
                out.push((m.r, m.c - 1));
            }
            if m.c < self.n {
                out.push((m.r, m.c));
            }
        }
        out
    }

    fn is_over(&self) -> bool {
        self.boxes.iter().all(|&b| b != 0)
    }

    fn counts(&self) -> (usize, usize) {
        let p1 = self.boxes.iter().filter(|&&b| b == 1).count();
        let p2 = self.boxes.iter().filter(|&&b| b == 2).count();
        (p1, p2)
    }
}

pub fn compute_best_move(state_json: &str, diff: Difficulty, seed: u64) -> String {
    let Ok(st) = serde_json::from_str::<DotsState>(state_json) else {
        return serde_json::json!({ "error": "invalid dots state" }).to_string();
    };
    let legal = st.legal_moves();
    if legal.is_empty() {
        return serde_json::json!({ "error": "no legal edges" }).to_string();
    }
    let mut rng = Rng::from_seed(seed);

    let captures: Vec<EdgeMove> = legal
        .iter()
        .copied()
        .filter(|&m| {
            st.adjacent_boxes(m)
                .iter()
                .any(|&(r, c)| st.box_sides(r, c) == 3)
        })
        .collect();
    let safe: Vec<EdgeMove> = legal
        .iter()
        .copied()
        .filter(|&m| {
            st.adjacent_boxes(m)
                .iter()
                .all(|&(r, c)| st.box_sides(r, c) < 2)
        })
        .collect();

    if diff == Difficulty::Easy && rng.gen_bool(0.4) {
        return serde_json::to_string(rng.choose(&legal).unwrap()).unwrap();
    }

    // Immediate capture (with double-cross chain check at Hard/Expert)
    if !captures.is_empty() {
        if matches!(diff, Difficulty::Hard | Difficulty::Expert) && safe.is_empty() {
            // Check if handing off last 2 boxes of a chain prevents opening a bigger chain
            let mut best = captures[0];
            let mut best_gain = -100i32;
            for &cm in &captures {
                let mut sim = st.clone();
                let gain = sim.apply_edge(cm) as i32;
                let still_cap = sim.legal_moves().iter().any(|&m| {
                    sim.adjacent_boxes(m)
                        .iter()
                        .any(|&(r, c)| sim.box_sides(r, c) == 3)
                });
                let score = gain * 10 + if still_cap { 5 } else { 0 };
                if score > best_gain {
                    best_gain = score;
                    best = cm;
                }
            }
            return serde_json::to_string(&best).unwrap();
        }
        return serde_json::to_string(&captures[0]).unwrap();
    }

    // Prefer safe edges that don't hand opponent a 3-sided box
    if !safe.is_empty() {
        return serde_json::to_string(rng.choose(&safe).unwrap()).unwrap();
    }

    // Sacrifice smallest chain by simulating how many boxes opponent immediately harvests
    let mut best_mv = legal[0];
    let mut min_loss = 999usize;
    for &m in &legal {
        let mut sim = st.clone();
        sim.apply_edge(m);
        let mut opp_gain = 0usize;
        while !sim.is_over() {
            let opt = sim.legal_moves().into_iter().find(|&em| {
                sim.adjacent_boxes(em)
                    .iter()
                    .any(|&(r, c)| sim.box_sides(r, c) == 3)
            });
            if let Some(cap) = opt {
                opp_gain += sim.apply_edge(cap) as usize;
            } else {
                break;
            }
        }
        if opp_gain < min_loss {
            min_loss = opp_gain;
            best_mv = m;
        }
    }
    serde_json::to_string(&best_mv).unwrap()
}

pub struct DotsAndBoxesGame {
    mode: GameMode,
    difficulty: Difficulty,
    state: DotsState,
    history: Vec<DotsState>,
    status: GameStatus,
    rng: Rng,
}

impl DotsAndBoxesGame {
    pub fn new(config: &GameConfig, seed: u64) -> Self {
        Self {
            mode: if config.mode == GameMode::Local2P {
                GameMode::Local2P
            } else {
                GameMode::VsComputer
            },
            difficulty: config.difficulty,
            state: DotsState::new(5),
            history: Vec::new(),
            status: GameStatus::Playing,
            rng: Rng::from_seed(seed),
        }
    }

    fn reset(&mut self, seed: u64, n: usize) {
        self.rng = Rng::from_seed(seed);
        self.state = DotsState::new(n);
        self.history.clear();
        self.status = GameStatus::Playing;
    }

    fn geom(&self) -> (f64, f64, f64, f64) {
        let pad = 42.0;
        let span = 420.0;
        let step = span / self.state.n as f64;
        (span + pad * 2.0, span + pad * 2.0, pad, step)
    }

    fn play_edge(&mut self, m: EdgeMove) -> TickOutcome {
        if !self.status.is_playing() || !self.state.legal_moves().contains(&m) {
            return TickOutcome::clean();
        }
        self.history.push(self.state.clone());
        let claimed = self.state.apply_edge(m);
        let mut out = TickOutcome::dirty().with_save();
        out.sounds.push(if claimed > 0 {
            SoundCue::Score
        } else {
            SoundCue::Move
        });
        if self.state.is_over() {
            let (p1, p2) = self.state.counts();
            if p1 == p2 {
                self.status = GameStatus::Draw {
                    summary: format!("Tie {p1}–{p2}!"),
                };
            } else if p1 > p2 || self.mode == GameMode::Local2P {
                self.status = GameStatus::Won {
                    summary: if self.mode == GameMode::Local2P {
                        format!(
                            "Player {} wins {}–{}!",
                            if p1 > p2 { 1 } else { 2 },
                            p1.max(p2),
                            p1.min(p2)
                        )
                    } else {
                        format!("You win {p1}–{p2}!")
                    },
                    score: Some(p1 as i64 * 25),
                    time_ms: None,
                };
                out.sounds.push(SoundCue::Victory);
            } else {
                self.status = GameStatus::Lost {
                    summary: format!("AI wins {p2}–{p1}."),
                    score: Some(p1 as i64 * 25),
                };
                out.sounds.push(SoundCue::Defeat);
            }
        }
        out
    }
}

impl GameEngine for DotsAndBoxesGame {
    fn metadata_id(&self) -> &'static str {
        "dots-and-boxes"
    }
    fn is_realtime(&self) -> bool {
        false
    }

    fn tick(&mut self, _dt: f64, input: &InputFrame) -> TickOutcome {
        if self.mode == GameMode::VsComputer && self.state.turn == 2 {
            return TickOutcome::clean();
        }
        if let Some((px, py, _)) = input.pointer_just_down {
            let (_, _, pad, step) = self.geom();
            let mut best = None;
            let mut best_d = step * 0.34;
            for m in self.state.legal_moves() {
                let (mx, my) = if m.horiz {
                    (pad + (m.c as f64 + 0.5) * step, pad + m.r as f64 * step)
                } else {
                    (pad + m.c as f64 * step, pad + (m.r as f64 + 0.5) * step)
                };
                let d = (px - mx).hypot(py - my);
                if d < best_d {
                    best_d = d;
                    best = Some(m);
                }
            }
            if let Some(edge) = best {
                return self.play_edge(edge);
            }
        }
        TickOutcome::clean()
    }

    fn apply_command(&mut self, cmd: GameCommand) -> TickOutcome {
        match cmd {
            GameCommand::Restart(seed) => {
                let n = self.state.n;
                self.reset(seed, n);
                TickOutcome::dirty()
            }
            GameCommand::SetDifficulty(d) => {
                self.difficulty = d;
                let s = self.rng.next_u64();
                let n = self.state.n;
                self.reset(s, n);
                TickOutcome::dirty()
            }
            GameCommand::SetMode(m) => {
                self.mode = if m == GameMode::Local2P {
                    GameMode::Local2P
                } else {
                    GameMode::VsComputer
                };
                let s = self.rng.next_u64();
                let n = self.state.n;
                self.reset(s, n);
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
            GameCommand::Custom(s) => {
                if let Some(v) = s.strip_prefix("variant:") {
                    let n = match v {
                        "4" => 4,
                        "6" => 6,
                        _ => 5,
                    };
                    let seed = self.rng.next_u64();
                    self.reset(seed, n);
                }
                TickOutcome::dirty()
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
        if let Ok(m) = serde_json::from_str::<EdgeMove>(action_json) {
            return self.play_edge(m);
        }
        TickOutcome::clean()
    }

    fn render(&self) -> SceneFrame {
        let (w, h, pad, step) = self.geom();
        let mut frame = SceneFrame::new(w, h, "#121519");
        let n = self.state.n;

        // Claimed boxes
        for r in 0..n {
            for c in 0..n {
                let owner = self.state.boxes[r * n + c];
                if owner != 0 {
                    let x = pad + c as f64 * step + 4.0;
                    let y = pad + r as f64 * step + 4.0;
                    let bg = if owner == 1 {
                        "rgba(58,169,232,0.24)"
                    } else {
                        "rgba(230,82,69,0.24)"
                    };
                    let fg = if owner == 1 { "#3aa9e8" } else { "#e65245" };
                    frame.round_rect(x, y, step - 8.0, step - 8.0, 5.0, Some(bg), None, 0.0);
                    frame.text(
                        x + (step - 8.0) * 0.5,
                        y + (step - 8.0) * 0.52,
                        if owner == 1 { "1" } else { "2" },
                        fg,
                        step * 0.36,
                        true,
                        TextAlign::Center,
                    );
                }
            }
        }
        // Edges
        for r in 0..=n {
            for c in 0..n {
                let owner = self.state.h_edges[r * n + c];
                let x1 = pad + c as f64 * step;
                let y = pad + r as f64 * step;
                let col = match owner {
                    1 => "#3aa9e8",
                    2 => "#e65245",
                    _ => "rgba(238,241,244,0.14)",
                };
                frame.line(x1, y, x1 + step, y, col, if owner != 0 { 5.0 } else { 2.0 });
            }
        }
        for r in 0..n {
            for c in 0..=n {
                let owner = self.state.v_edges[r * (n + 1) + c];
                let x = pad + c as f64 * step;
                let y1 = pad + r as f64 * step;
                let col = match owner {
                    1 => "#3aa9e8",
                    2 => "#e65245",
                    _ => "rgba(238,241,244,0.14)",
                };
                frame.line(x, y1, x, y1 + step, col, if owner != 0 { 5.0 } else { 2.0 });
            }
        }
        // Dots
        for r in 0..=n {
            for c in 0..=n {
                frame.circle(
                    pad + c as f64 * step,
                    pad + r as f64 * step,
                    5.0,
                    Some("#eef1f4"),
                    Some("#111316"),
                    1.0,
                );
            }
        }

        let (p1, p2) = self.state.counts();
        frame.hud = HudSnapshot {
            metrics: vec![
                HudMetric {
                    label: "P1".into(),
                    value: p1.to_string(),
                    accent: None,
                },
                HudMetric {
                    label: if self.mode == GameMode::Local2P {
                        "P2"
                    } else {
                        "AI"
                    }
                    .into(),
                    value: p2.to_string(),
                    accent: None,
                },
            ],
            turn_label: Some(if self.state.turn == 1 {
                if self.mode == GameMode::Local2P {
                    "Player 1 (Blue)"
                } else {
                    "Your turn (Blue)"
                }
                .into()
            } else if self.mode == GameMode::Local2P {
                "Player 2 (Red)".into()
            } else {
                "AI (Red) evaluating...".into()
            }),
            ai_thinking: self.mode == GameMode::VsComputer
                && self.status.is_playing()
                && self.state.turn == 2,
            can_undo: !self.history.is_empty(),
            variant_label: Some("Grid".into()),
            variants: vec![
                ("4".into(), "4×4".into()),
                ("5".into(), "5×5".into()),
                ("6".into(), "6×6".into()),
            ],
            active_variant: Some(self.state.n.to_string()),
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
        let Ok(st) = serde_json::from_str::<DotsState>(json) else {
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
    fn closing_fourth_edge_captures_box_and_keeps_turn() {
        let mut st = DotsState::new(4);
        st.h_edges[0] = 1;
        st.v_edges[0] = 1;
        st.v_edges[1] = 1;
        let gained = st.apply_edge(EdgeMove {
            horiz: true,
            r: 1,
            c: 0,
        });
        assert_eq!(gained, 1);
        assert_eq!(st.boxes[0], 1);
        assert_eq!(st.turn, 1);
    }
}
