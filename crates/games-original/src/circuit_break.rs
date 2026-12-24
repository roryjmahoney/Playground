//! Circuit Break — original energy-routing & thermal-overload puzzle.
//! Generators inject power along rotatable conduits (Straight, Elbow, T-Split, Cross,
//! Dampener -1) to energize target receivers without exceeding any tile's max load.

use std::collections::VecDeque;

use serde::{Deserialize, Serialize};

use playground_core::{
    Difficulty, GameCommand, GameConfig, GameEngine, GameStatus, HudMetric, HudSnapshot,
    InputFrame, Rng, SceneFrame, SoundCue, TextAlign, TickOutcome,
};

// Bitmask ports: N=1, E=2, S=4, W=8
const N: u8 = 1;
const E: u8 = 2;
const S: u8 = 4;
const W: u8 = 8;

fn rotate_mask(m: u8, steps: u8) -> u8 {
    let mut out = m;
    for _ in 0..(steps % 4) {
        let mut n = 0;
        if out & N != 0 {
            n |= E;
        }
        if out & E != 0 {
            n |= S;
        }
        if out & S != 0 {
            n |= W;
        }
        if out & W != 0 {
            n |= N;
        }
        out = n;
    }
    out
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
enum TileKind {
    Empty,
    Generator,
    Receiver,
    Conduit,
    Dampener, // subtracts 1 from routed flow (min 1)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Tile {
    kind: TileKind,
    base_mask: u8,
    rot: u8,
    max_load: u8,
    source_power: u8,
    req_power: u8,
    locked: bool,
    flow: u8,
}

impl Tile {
    fn ports(&self) -> u8 {
        rotate_mask(self.base_mask, self.rot)
    }
    fn overloaded(&self) -> bool {
        self.kind != TileKind::Empty
            && self.kind != TileKind::Generator
            && self.flow > self.max_load
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct CircuitSave {
    level: usize,
    moves: u32,
    grid: Vec<Tile>,
}

fn build_stage(level: usize) -> (usize, Vec<Tile>) {
    let size = 6usize;
    let mut grid = vec![
        Tile {
            kind: TileKind::Empty,
            base_mask: 0,
            rot: 0,
            max_load: 4,
            source_power: 0,
            req_power: 0,
            locked: true,
            flow: 0
        };
        size * size
    ];
    let set = |g: &mut [Tile],
               r: usize,
               c: usize,
               kind: TileKind,
               mask: u8,
               load: u8,
               sp: u8,
               rp: u8,
               locked: bool| {
        g[r * size + c] = Tile {
            kind,
            base_mask: mask,
            rot: 0,
            max_load: load,
            source_power: sp,
            req_power: rp,
            locked,
            flow: 0,
        };
    };

    // Deterministic solvable-by-construction topologies across 12 stages (and cycling surge variants)
    let r_mid = 2 + (level % 2);
    let p_in = 1 + ((level / 3) % 2) as u8; // 1 or 2
    let use_damp = level >= 2;
    let split_row = (r_mid + 1).min(4);

    // Generator on left edge
    set(
        &mut grid,
        1,
        0,
        TileKind::Generator,
        E,
        4,
        if use_damp { p_in + 1 } else { p_in },
        0,
        true,
    );
    // Horizontal run with optional dampener and elbow/T-split
    set(&mut grid, 1, 1, TileKind::Conduit, E | W, 3, 0, 0, false);
    if use_damp {
        set(&mut grid, 1, 2, TileKind::Dampener, E | W, 3, 0, 0, false);
    } else {
        set(&mut grid, 1, 2, TileKind::Conduit, E | W, 3, 0, 0, false);
    }
    set(
        &mut grid,
        1,
        3,
        TileKind::Conduit,
        E | S | W,
        3,
        0,
        0,
        false,
    ); // T-junction
    set(&mut grid, 1, 4, TileKind::Conduit, E | W, 3, 0, 0, false);
    set(&mut grid, 1, 5, TileKind::Receiver, W, 3, 0, 1, true);

    // Lower branch down to second receiver
    set(&mut grid, 2, 3, TileKind::Conduit, N | S, 3, 0, 0, false);
    if split_row == 3 {
        set(
            &mut grid,
            3,
            3,
            TileKind::Conduit,
            N | E | S,
            3,
            0,
            0,
            false,
        );
        set(&mut grid, 3, 4, TileKind::Conduit, E | W, 3, 0, 0, false);
        set(&mut grid, 3, 5, TileKind::Receiver, W, 3, 0, 1, true);
        set(&mut grid, 4, 3, TileKind::Conduit, N | E, 3, 0, 0, false);
        set(&mut grid, 4, 4, TileKind::Conduit, E | W, 3, 0, 0, false);
        set(&mut grid, 4, 5, TileKind::Receiver, W, 3, 0, 1, true);
    } else {
        set(&mut grid, 3, 3, TileKind::Conduit, N | S, 3, 0, 0, false);
        set(&mut grid, 4, 3, TileKind::Conduit, N | E, 3, 0, 0, false);
        set(&mut grid, 4, 4, TileKind::Conduit, E | W, 3, 0, 0, false);
        set(&mut grid, 4, 5, TileKind::Receiver, W, 3, 0, 1, true);
    }

    // Extra second high-power trap line on later stages demonstrating overload protection
    if level >= 4 {
        set(&mut grid, 4, 0, TileKind::Generator, E, 4, 2, 0, true);
        set(&mut grid, 4, 1, TileKind::Conduit, E | W, 2, 0, 0, false);
        set(&mut grid, 4, 2, TileKind::Dampener, E | W, 2, 0, 0, false);
    }

    // Add decoy low-load fragile conduits that overload if wired incorrectly
    if grid[2 * size + 2].kind == TileKind::Empty {
        set(&mut grid, 2, 2, TileKind::Conduit, N | E, 1, 0, 0, false);
    }
    if grid[2 * size + 4].kind == TileKind::Empty {
        set(&mut grid, 2, 4, TileKind::Conduit, N | S, 2, 0, 0, false);
    }

    // Scramble unlocked conduits deterministically (never leaving all solved!)
    let mut rng = Rng::from_seed(0x0c17_c017 + level as u64 * 131);
    for t in &mut grid {
        if !t.locked && t.kind != TileKind::Empty {
            let turn = (rng.gen_range(3) + 1) as u8;
            t.rot = turn % 4;
        }
    }
    (size, grid)
}

fn recompute_flow(size: usize, grid: &mut [Tile]) -> (usize, usize, usize) {
    for t in grid.iter_mut() {
        t.flow = 0;
    }
    let mut q = VecDeque::new();
    for (i, t) in grid.iter().enumerate() {
        if t.kind == TileKind::Generator {
            q.push_back((i, t.source_power));
        }
    }
    let mut seen = vec![0u8; size * size];
    while let Some((idx, power)) = q.pop_front() {
        if power <= seen[idx] {
            continue;
        }
        seen[idx] = power;
        grid[idx].flow = power;
        let out_power = if grid[idx].kind == TileKind::Dampener {
            power.saturating_sub(1).max(1)
        } else {
            power
        };
        let ports = grid[idx].ports();
        let r = idx / size;
        let c = idx % size;
        let neighbors = [
            (N, r.checked_sub(1).map(|nr| (nr, c)), S),
            (E, if c + 1 < size { Some((r, c + 1)) } else { None }, W),
            (S, if r + 1 < size { Some((r + 1, c)) } else { None }, N),
            (W, c.checked_sub(1).map(|nc| (r, nc)), E),
        ];
        for (bit, next_opt, opp) in neighbors {
            if ports & bit != 0
                && let Some((nr, nc)) = next_opt
            {
                let ni = nr * size + nc;
                if grid[ni].ports() & opp != 0 && grid[ni].kind != TileKind::Generator {
                    q.push_back((ni, out_power));
                }
            }
        }
    }

    let total_rx = grid.iter().filter(|t| t.kind == TileKind::Receiver).count();
    let powered_rx = grid
        .iter()
        .filter(|t| t.kind == TileKind::Receiver && t.flow >= t.req_power)
        .count();
    let overloads = grid.iter().filter(|t| t.overloaded()).count();
    (powered_rx, total_rx, overloads)
}

pub struct CircuitBreakGame {
    difficulty: Difficulty,
    level: usize,
    size: usize,
    grid: Vec<Tile>,
    history: Vec<Vec<Tile>>,
    moves: u32,
    score: i64,
    status: GameStatus,
}

impl CircuitBreakGame {
    pub fn new(config: &GameConfig, _seed: u64) -> Self {
        let mut g = Self {
            difficulty: config.difficulty,
            level: 0,
            size: 6,
            grid: Vec::new(),
            history: Vec::new(),
            moves: 0,
            score: 0,
            status: GameStatus::Playing,
        };
        g.load_level(0);
        g
    }

    fn load_level(&mut self, level: usize) {
        self.level = level;
        let (sz, mut grid) = build_stage(level);
        recompute_flow(sz, &mut grid);
        self.size = sz;
        self.grid = grid;
        self.history.clear();
        self.moves = 0;
        self.status = GameStatus::Playing;
    }

    fn rotate_cell(&mut self, idx: usize) -> TickOutcome {
        if !self.status.is_playing() || idx >= self.grid.len() {
            return TickOutcome::clean();
        }
        if self.grid[idx].locked || self.grid[idx].kind == TileKind::Empty {
            return TickOutcome::clean().with_sound(SoundCue::Invalid);
        }
        self.history.push(self.grid.clone());
        self.grid[idx].rot = (self.grid[idx].rot + 1) % 4;
        self.moves += 1;
        let (powered, total, overloads) = recompute_flow(self.size, &mut self.grid);
        let mut out = TickOutcome::dirty().with_sound(SoundCue::Move).with_save();
        if overloads > 0 {
            out.sounds.push(SoundCue::Invalid);
        }
        if powered == total && total > 0 && overloads == 0 {
            let bonus = (300 - self.moves as i64 * 8).max(50);
            self.score += bonus;
            out.sounds.push(SoundCue::Victory);
            self.status = GameStatus::Won {
                summary: format!(
                    "Circuit {} balanced in {} rotations (+{bonus})!",
                    self.level + 1,
                    self.moves
                ),
                score: Some(self.score),
                time_ms: None,
            };
        }
        out
    }
}

impl GameEngine for CircuitBreakGame {
    fn metadata_id(&self) -> &'static str {
        "circuit-break"
    }
    fn is_realtime(&self) -> bool {
        false
    }

    fn tick(&mut self, _dt: f64, input: &InputFrame) -> TickOutcome {
        if input.key_pressed("r") {
            let lvl = self.level;
            self.load_level(lvl);
            return TickOutcome::dirty();
        }
        if input.key_pressed("u") {
            return self.apply_command(GameCommand::Undo);
        }
        if let Some((px, py, _)) = input.pointer_just_down {
            let pad = 20.0;
            let cell = 72.0;
            let c = ((px - pad) / cell).floor() as isize;
            let r = ((py - pad) / cell).floor() as isize;
            if c >= 0 && c < self.size as isize && r >= 0 && r < self.size as isize {
                return self.rotate_cell(r as usize * self.size + c as usize);
            }
        }
        TickOutcome::clean()
    }

    fn apply_command(&mut self, cmd: GameCommand) -> TickOutcome {
        match cmd {
            GameCommand::Restart(_) => {
                if matches!(self.status, GameStatus::Won { .. }) {
                    self.load_level((self.level + 1) % 12);
                } else {
                    let lvl = self.level;
                    self.load_level(lvl);
                }
                TickOutcome::dirty()
            }
            GameCommand::SetDifficulty(d) => {
                self.difficulty = d;
                let start = match d {
                    Difficulty::Easy => 0,
                    Difficulty::Normal => 2,
                    Difficulty::Hard => 4,
                    Difficulty::Expert => 6,
                };
                self.load_level(start);
                TickOutcome::dirty()
            }
            GameCommand::Undo => {
                if let Some(prev) = self.history.pop() {
                    self.grid = prev;
                    recompute_flow(self.size, &mut self.grid);
                    TickOutcome::dirty().with_sound(SoundCue::Tick)
                } else {
                    TickOutcome::clean()
                }
            }
            _ => TickOutcome::clean(),
        }
    }

    fn render(&self) -> SceneFrame {
        let pad = 20.0;
        let cell = 72.0;
        let total = self.size as f64 * cell + pad * 2.0;
        let mut frame = SceneFrame::new(total, total, "#111419");
        frame.round_rect(
            pad - 4.0,
            pad - 4.0,
            self.size as f64 * cell + 8.0,
            self.size as f64 * cell + 8.0,
            8.0,
            Some("#161a22"),
            Some("#2f3846"),
            1.5,
        );

        for r in 0..self.size {
            for c in 0..self.size {
                let t = &self.grid[r * self.size + c];
                let x = pad + c as f64 * cell;
                let y = pad + r as f64 * cell;
                let cx = x + cell * 0.5;
                let cy = y + cell * 0.5;
                let overload = t.overloaded();
                let bg = if overload {
                    "#3f1c1c"
                } else if t.flow > 0 {
                    "#1d2722"
                } else {
                    "#1a1f27"
                };
                let border = if overload {
                    "#e65245"
                } else if !t.locked && t.kind != TileKind::Empty {
                    "#3d4859"
                } else {
                    "#252b35"
                };
                frame.round_rect(
                    x + 3.0,
                    y + 3.0,
                    cell - 6.0,
                    cell - 6.0,
                    6.0,
                    Some(bg),
                    Some(border),
                    1.3,
                );

                let wire_col = if overload {
                    "#e65245"
                } else if t.flow > 0 {
                    "#f6a728"
                } else {
                    "#5e6a7c"
                };
                let ports = t.ports();
                if ports & N != 0 {
                    frame.line(cx, cy, cx, y + 4.0, wire_col, 7.0);
                }
                if ports & E != 0 {
                    frame.line(cx, cy, x + cell - 4.0, cy, wire_col, 7.0);
                }
                if ports & S != 0 {
                    frame.line(cx, cy, cx, y + cell - 4.0, wire_col, 7.0);
                }
                if ports & W != 0 {
                    frame.line(cx, cy, x + 4.0, cy, wire_col, 7.0);
                }

                match t.kind {
                    TileKind::Generator => {
                        frame.circle(cx, cy, 18.0, Some("#f6a728"), Some("#111316"), 2.0);
                        frame.text(
                            cx,
                            cy + 0.5,
                            format!("{}A", t.source_power),
                            "#111316",
                            12.0,
                            true,
                            TextAlign::Center,
                        );
                    }
                    TileKind::Receiver => {
                        let ok = t.flow >= t.req_power;
                        frame.round_rect(
                            cx - 17.0,
                            cy - 17.0,
                            34.0,
                            34.0,
                            6.0,
                            Some(if ok { "#2ac084" } else { "#2b3442" }),
                            Some("#eef1f4"),
                            1.6,
                        );
                        frame.text(
                            cx,
                            cy + 0.5,
                            if ok {
                                "OK".into()
                            } else {
                                format!("{}A", t.req_power)
                            },
                            if ok { "#111316" } else { "#eef1f4" },
                            11.0,
                            true,
                            TextAlign::Center,
                        );
                    }
                    TileKind::Dampener => {
                        frame.circle(cx, cy, 13.0, Some("#3aa9e8"), Some("#111316"), 1.5);
                        frame.text(cx, cy + 0.5, "-1", "#111316", 11.0, true, TextAlign::Center);
                    }
                    TileKind::Conduit => {
                        frame.circle(cx, cy, 6.0, Some(wire_col), None, 0.0);
                    }
                    TileKind::Empty => {}
                }
            }
        }

        let total_rx = self
            .grid
            .iter()
            .filter(|t| t.kind == TileKind::Receiver)
            .count();
        let powered_rx = self
            .grid
            .iter()
            .filter(|t| t.kind == TileKind::Receiver && t.flow >= t.req_power)
            .count();
        let overloads = self.grid.iter().filter(|t| t.overloaded()).count();

        frame.hud = HudSnapshot {
            metrics: vec![
                HudMetric {
                    label: "Stage".into(),
                    value: format!("{}/12", self.level + 1),
                    accent: None,
                },
                HudMetric {
                    label: "Powered".into(),
                    value: format!("{powered_rx}/{total_rx}"),
                    accent: None,
                },
                HudMetric {
                    label: "Overload".into(),
                    value: overloads.to_string(),
                    accent: None,
                },
                HudMetric {
                    label: "Score".into(),
                    value: self.score.to_string(),
                    accent: None,
                },
            ],
            can_undo: !self.history.is_empty(),
            status_banner: Some(if overloads > 0 {
                "Thermal overload detected! Reroute through a blue dampener (-1).".into()
            } else {
                "Tap conduits to rotate 90° and energize every receiver.".into()
            }),
            ..Default::default()
        };
        frame
    }

    fn status(&self) -> GameStatus {
        self.status.clone()
    }
    fn save_state(&self) -> Option<String> {
        serde_json::to_string(&CircuitSave {
            level: self.level,
            moves: self.moves,
            grid: self.grid.clone(),
        })
        .ok()
    }
    fn load_state(&mut self, json: &str) -> bool {
        let Ok(s) = serde_json::from_str::<CircuitSave>(json) else {
            return false;
        };
        if s.grid.len() != self.size * self.size {
            return false;
        }
        self.level = s.level;
        self.moves = s.moves;
        self.grid = s.grid;
        recompute_flow(self.size, &mut self.grid);
        self.status = GameStatus::Playing;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_twelve_stages_are_solvable_when_unscrambled() {
        for lvl in 0..12 {
            let (sz, mut grid) = build_stage(lvl);
            for t in &mut grid {
                t.rot = 0; // Restore base constructed orientation
            }
            let (powered, total, overloads) = recompute_flow(sz, &mut grid);
            assert_eq!(powered, total, "stage {lvl} not fully powered");
            assert_eq!(overloads, 0, "stage {lvl} overloaded");
        }
    }
}
