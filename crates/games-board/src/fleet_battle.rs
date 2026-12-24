//! Fleet Battle — original 10x10 naval grid strategy featuring interactive fleet
//! deployment, Pass-Device 2P curtain, and Expert AI computing live remaining-fleet
//! configuration probability density heatmaps across unsunk vessel lengths.

use serde::{Deserialize, Serialize};

use playground_core::{
    Difficulty, DrawCmd, GameCommand, GameConfig, GameEngine, GameMode, GameStatus, HudMetric,
    HudSnapshot, InputFrame, Rng, SceneFrame, SoundCue, TextAlign, TickOutcome, UiActionButton,
};

const SHIP_LENGTHS: [usize; 5] = [5, 4, 3, 3, 2];
const SHIP_NAMES: [&str; 5] = ["Carrier", "Dreadnought", "Cruiser", "Submarine", "Corvette"];
const WIDTH: f64 = 720.0;
const HEIGHT: f64 = 380.0;
const CELL: f64 = 31.0;
const LEFT_X: f64 = 24.0;
const RIGHT_X: f64 = 386.0;
const GRID_Y: f64 = 48.0;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Ship {
    pub len: usize,
    pub r: usize,
    pub c: usize,
    pub horiz: bool,
    pub hits: usize,
}

impl Ship {
    fn cells(&self) -> Vec<(usize, usize)> {
        (0..self.len)
            .map(|k| {
                if self.horiz {
                    (self.r, self.c + k)
                } else {
                    (self.r + k, self.c)
                }
            })
            .collect()
    }
    fn sunk(&self) -> bool {
        self.hits >= self.len
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FleetAiState {
    /// 0=unknown, 1=miss, 2=hit (unsunk ship), 3=sunk
    pub shots: Vec<u8>,
    pub remaining_lens: Vec<usize>,
}

fn can_place(grid: &[u8; 100], r: usize, c: usize, len: usize, horiz: bool) -> bool {
    for k in 0..len {
        let nr = if horiz { r } else { r + k };
        let nc = if horiz { c + k } else { c };
        if nr >= 10 || nc >= 10 || grid[nr * 10 + nc] != 0 {
            return false;
        }
    }
    true
}

fn place_random_fleet(rng: &mut Rng) -> (Vec<Ship>, [u8; 100]) {
    let mut grid = [0u8; 100];
    let mut ships = Vec::new();
    for (idx, &len) in SHIP_LENGTHS.iter().enumerate() {
        for _ in 0..400 {
            let horiz = rng.gen_bool(0.5);
            let r = rng.gen_range(10);
            let c = rng.gen_range(10);
            if can_place(&grid, r, c, len, horiz) {
                let s = Ship {
                    len,
                    r,
                    c,
                    horiz,
                    hits: 0,
                };
                for (sr, sc) in s.cells() {
                    grid[sr * 10 + sc] = (idx + 1) as u8;
                }
                ships.push(s);
                break;
            }
        }
    }
    (ships, grid)
}

pub fn compute_best_shot(state_json: &str, diff: Difficulty, seed: u64) -> String {
    let Ok(st) = serde_json::from_str::<FleetAiState>(state_json) else {
        return serde_json::json!({ "error": "invalid fleet state" }).to_string();
    };
    let mut rng = Rng::from_seed(seed);
    let unknown: Vec<usize> = (0..100).filter(|&i| st.shots[i] == 0).collect();
    if unknown.is_empty() {
        return serde_json::json!({ "error": "no targets" }).to_string();
    }

    if diff == Difficulty::Easy {
        // Basic patrol + adjacent check on hits
        for i in 0..100 {
            if st.shots[i] == 2 {
                let r = i / 10;
                let c = i % 10;
                for (nr, nc) in [
                    (r.wrapping_sub(1), c),
                    (r + 1, c),
                    (r, c.wrapping_sub(1)),
                    (r, c + 1),
                ] {
                    if nr < 10 && nc < 10 && st.shots[nr * 10 + nc] == 0 {
                        return serde_json::json!({ "cell": nr * 10 + nc }).to_string();
                    }
                }
            }
        }
        return serde_json::json!({ "cell": *rng.choose(&unknown).unwrap() }).to_string();
    }

    // Probability density map across all legal placements of unsunk ships!
    let mut heat = [0u32; 100];
    let min_ship = st.remaining_lens.iter().copied().min().unwrap_or(2);
    let active_hits: Vec<usize> = (0..100).filter(|&i| st.shots[i] == 2).collect();

    for &len in &st.remaining_lens {
        for r in 0..10 {
            for c in 0..10 {
                for horiz in [true, false] {
                    if (horiz && c + len > 10) || (!horiz && r + len > 10) {
                        continue;
                    }
                    let mut blocked = false;
                    let mut hits_covered = 0u32;
                    for k in 0..len {
                        let nr = if horiz { r } else { r + k };
                        let nc = if horiz { c + k } else { c };
                        let v = st.shots[nr * 10 + nc];
                        if v == 1 || v == 3 {
                            blocked = true;
                            break;
                        }
                        if v == 2 {
                            hits_covered += 1;
                        }
                    }
                    if blocked {
                        continue;
                    }
                    if !active_hits.is_empty() && hits_covered == 0 {
                        continue;
                    }
                    let weight = if hits_covered > 0 {
                        1 + hits_covered * 20
                    } else {
                        1
                    };
                    for k in 0..len {
                        let nr = if horiz { r } else { r + k };
                        let nc = if horiz { c + k } else { c };
                        let id = nr * 10 + nc;
                        if st.shots[id] == 0 {
                            heat[id] += weight;
                        }
                    }
                }
            }
        }
    }

    // Parity filter bonus when hunting in Hard/Expert
    if active_hits.is_empty() && matches!(diff, Difficulty::Hard | Difficulty::Expert) {
        for &id in &unknown {
            let r = id / 10;
            let c = id % 10;
            if (r + c) % min_ship == 0 {
                heat[id] += 2;
            }
        }
    }

    let max_h = unknown.iter().map(|&i| heat[i]).max().unwrap_or(0);
    let best: Vec<usize> = unknown.into_iter().filter(|&i| heat[i] == max_h).collect();
    let pick = *rng.choose(&best).unwrap();
    serde_json::json!({ "cell": pick, "score": max_h }).to_string()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Phase {
    DeployP1,
    DeployP2,
    Battle,
    PassCurtain(u8), // Next player to reveal
}

pub struct FleetBattleGame {
    mode: GameMode,
    difficulty: Difficulty,
    rng: Rng,
    phase: Phase,
    turn: u8, // 1 or 2
    deploy_idx: usize,
    deploy_horiz: bool,
    p1_ships: Vec<Ship>,
    p1_grid: [u8; 100],
    p1_shots: [u8; 100], // shots fired BY P1 against P2
    p2_ships: Vec<Ship>,
    p2_grid: [u8; 100],
    p2_shots: [u8; 100], // shots fired BY P2/AI against P1
    last_note: String,
    status: GameStatus,
}

impl FleetBattleGame {
    pub fn new(config: &GameConfig, seed: u64) -> Self {
        let mut g = Self {
            mode: if config.mode == GameMode::Local2P {
                GameMode::Local2P
            } else {
                GameMode::VsComputer
            },
            difficulty: config.difficulty,
            rng: Rng::from_seed(seed),
            phase: Phase::DeployP1,
            turn: 1,
            deploy_idx: 0,
            deploy_horiz: true,
            p1_ships: Vec::new(),
            p1_grid: [0; 100],
            p1_shots: [0; 100],
            p2_ships: Vec::new(),
            p2_grid: [0; 100],
            p2_shots: [0; 100],
            last_note: "Deploy your 5 ships on the left grid (click Rotate / Randomize).".into(),
            status: GameStatus::Playing,
        };
        g.reset(seed);
        g
    }

    fn reset(&mut self, seed: u64) {
        self.rng = Rng::from_seed(seed);
        self.p1_ships.clear();
        self.p1_grid = [0; 100];
        self.p1_shots = [0; 100];
        let (ai_ships, ai_grid) = place_random_fleet(&mut self.rng);
        self.p2_ships = ai_ships;
        self.p2_grid = ai_grid;
        self.p2_shots = [0; 100];
        self.deploy_idx = 0;
        self.deploy_horiz = true;
        self.turn = 1;
        self.phase = Phase::DeployP1;
        self.status = GameStatus::Playing;
        self.last_note = "Place Carrier (5) on left grid, or click Randomize Fleet.".into();
    }

    fn fire(&mut self, attacker: u8, cell: usize) -> TickOutcome {
        let (shots, target_grid, target_ships) = if attacker == 1 {
            (&mut self.p1_shots, &self.p2_grid, &mut self.p2_ships)
        } else {
            (&mut self.p2_shots, &self.p1_grid, &mut self.p1_ships)
        };
        if shots[cell] != 0 {
            return TickOutcome::clean();
        }
        let val = target_grid[cell];
        let mut out = TickOutcome::dirty();
        if val == 0 {
            shots[cell] = 1;
            self.last_note = format!("Player {} missed.", attacker);
            out.sounds.push(SoundCue::Move);
            self.turn = 3 - attacker;
            if self.mode == GameMode::Local2P {
                self.phase = Phase::PassCurtain(self.turn);
            }
        } else {
            shots[cell] = 2;
            let ship_i = (val - 1) as usize;
            target_ships[ship_i].hits += 1;
            if target_ships[ship_i].sunk() {
                for (sr, sc) in target_ships[ship_i].cells() {
                    shots[sr * 10 + sc] = 3;
                }
                self.last_note = format!("{} sunk!", SHIP_NAMES[ship_i]);
                out.sounds.push(SoundCue::Clear);
            } else {
                self.last_note = format!("Direct hit by Player {attacker}!");
                out.sounds.push(SoundCue::Capture);
            }
            if target_ships.iter().all(|s| s.sunk()) {
                if attacker == 1 || self.mode == GameMode::Local2P {
                    self.status = GameStatus::Won {
                        summary: if self.mode == GameMode::Local2P {
                            format!("Player {attacker} sank the entire enemy fleet!")
                        } else {
                            "All enemy vessels sunk!".into()
                        },
                        score: Some(500),
                        time_ms: None,
                    };
                    out.sounds.push(SoundCue::Victory);
                } else {
                    self.status = GameStatus::Lost {
                        summary: "Enemy AI sank your fleet.".into(),
                        score: Some(0),
                    };
                    out.sounds.push(SoundCue::Defeat);
                }
            }
        }
        out
    }

    fn draw_grid(
        &self,
        frame: &mut SceneFrame,
        ox: f64,
        title: &str,
        ships: &[Ship],
        shots: &[u8],
        show_ships: bool,
    ) {
        frame.text(
            ox + CELL * 5.0,
            26.0,
            title,
            "#cfd6e0",
            13.0,
            true,
            TextAlign::Center,
        );
        frame.round_rect(
            ox - 2.0,
            GRID_Y - 2.0,
            CELL * 10.0 + 4.0,
            CELL * 10.0 + 4.0,
            4.0,
            Some("#142230"),
            Some("#2f4a66"),
            1.4,
        );
        frame.commands.push(DrawCmd::GridLines {
            x: ox,
            y: GRID_Y,
            w: CELL * 10.0,
            h: CELL * 10.0,
            cols: 10,
            rows: 10,
            color: "rgba(180,210,240,0.12)".into(),
            line_width: 1.0,
        });

        if show_ships {
            for s in ships {
                let x = ox + s.c as f64 * CELL + 3.0;
                let y = GRID_Y + s.r as f64 * CELL + 3.0;
                let w = if s.horiz {
                    s.len as f64 * CELL - 6.0
                } else {
                    CELL - 6.0
                };
                let h = if s.horiz {
                    CELL - 6.0
                } else {
                    s.len as f64 * CELL - 6.0
                };
                frame.round_rect(
                    x,
                    y,
                    w,
                    h,
                    5.0,
                    Some(if s.sunk() { "#612c2a" } else { "#5e6f84" }),
                    Some("#a3b3c6"),
                    1.2,
                );
            }
        }

        for r in 0..10 {
            for c in 0..10 {
                let v = shots[r * 10 + c];
                let cx = ox + c as f64 * CELL + CELL * 0.5;
                let cy = GRID_Y + r as f64 * CELL + CELL * 0.5;
                match v {
                    1 => frame.circle(cx, cy, 4.5, Some("rgba(220,230,240,0.45)"), None, 0.0),
                    2 => {
                        frame.circle(cx, cy, 7.5, Some("#f6a728"), Some("#111316"), 1.0);
                        frame.text(cx, cy + 0.5, "×", "#111316", 12.0, true, TextAlign::Center);
                    }
                    3 => {
                        frame.circle(cx, cy, 8.5, Some("#e65245"), Some("#ffd6d1"), 1.2);
                        frame.text(cx, cy + 0.5, "!", "#111316", 11.0, true, TextAlign::Center);
                    }
                    _ => {}
                }
            }
        }
    }
}

impl GameEngine for FleetBattleGame {
    fn metadata_id(&self) -> &'static str {
        "fleet-battle"
    }
    fn is_realtime(&self) -> bool {
        false
    }

    fn tick(&mut self, _dt: f64, input: &InputFrame) -> TickOutcome {
        if input.key_pressed("r") && matches!(self.phase, Phase::DeployP1 | Phase::DeployP2) {
            self.deploy_horiz = !self.deploy_horiz;
            return TickOutcome::dirty();
        }
        let Some((px, py, _)) = input.pointer_just_down else {
            return TickOutcome::clean();
        };

        if let Phase::PassCurtain(next) = self.phase {
            self.phase = Phase::Battle;
            self.turn = next;
            return TickOutcome::dirty();
        }

        match self.phase {
            Phase::DeployP1 | Phase::DeployP2 => {
                let c = ((px - LEFT_X) / CELL).floor() as isize;
                let r = ((py - GRID_Y) / CELL).floor() as isize;
                if (0..10).contains(&c) && (0..10).contains(&r) {
                    let len = SHIP_LENGTHS[self.deploy_idx];
                    let (grid, ships) = if self.phase == Phase::DeployP1 {
                        (&mut self.p1_grid, &mut self.p1_ships)
                    } else {
                        (&mut self.p2_grid, &mut self.p2_ships)
                    };
                    if can_place(grid, r as usize, c as usize, len, self.deploy_horiz) {
                        let s = Ship {
                            len,
                            r: r as usize,
                            c: c as usize,
                            horiz: self.deploy_horiz,
                            hits: 0,
                        };
                        for (sr, sc) in s.cells() {
                            grid[sr * 10 + sc] = (self.deploy_idx + 1) as u8;
                        }
                        ships.push(s);
                        self.deploy_idx += 1;
                        if self.deploy_idx >= 5 {
                            if self.phase == Phase::DeployP1 && self.mode == GameMode::Local2P {
                                self.p2_ships.clear();
                                self.p2_grid = [0; 100];
                                self.deploy_idx = 0;
                                self.phase = Phase::DeployP2;
                                self.last_note = "Player 2: Deploy your fleet!".into();
                            } else {
                                self.phase = Phase::Battle;
                                self.last_note =
                                    "Fleet deployed! Fire on Enemy Radar (right grid).".into();
                            }
                        } else {
                            self.last_note = format!(
                                "Place {} ({}).",
                                SHIP_NAMES[self.deploy_idx], SHIP_LENGTHS[self.deploy_idx]
                            );
                        }
                        return TickOutcome::dirty().with_sound(SoundCue::Move);
                    }
                    return TickOutcome::clean().with_sound(SoundCue::Invalid);
                }
            }
            Phase::Battle => {
                if self.mode == GameMode::VsComputer && self.turn == 2 {
                    return TickOutcome::clean();
                }
                let c = ((px - RIGHT_X) / CELL).floor() as isize;
                let r = ((py - GRID_Y) / CELL).floor() as isize;
                if (0..10).contains(&c) && (0..10).contains(&r) {
                    return self.fire(self.turn, r as usize * 10 + c as usize);
                }
            }
            Phase::PassCurtain(_) => {}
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
            GameCommand::Custom(s) => {
                if s == "rotate" {
                    self.deploy_horiz = !self.deploy_horiz;
                } else if s == "randomize"
                    && matches!(self.phase, Phase::DeployP1 | Phase::DeployP2)
                {
                    let (sh, gr) = place_random_fleet(&mut self.rng);
                    if self.phase == Phase::DeployP1 {
                        self.p1_ships = sh;
                        self.p1_grid = gr;
                        if self.mode == GameMode::Local2P {
                            self.p2_ships.clear();
                            self.p2_grid = [0; 100];
                            self.deploy_idx = 0;
                            self.phase = Phase::DeployP2;
                            self.last_note = "Player 2: Deploy or randomize fleet.".into();
                        } else {
                            self.phase = Phase::Battle;
                            self.last_note = "Fleet ready! Tap Enemy Radar to fire.".into();
                        }
                    } else {
                        self.p2_ships = sh;
                        self.p2_grid = gr;
                        self.phase = Phase::Battle;
                        self.last_note = "Both fleets deployed! Player 1 fires first.".into();
                    }
                }
                TickOutcome::dirty()
            }
            _ => TickOutcome::clean(),
        }
    }

    fn pending_ai_state(&self) -> Option<(Difficulty, String)> {
        if self.mode == GameMode::VsComputer
            && self.phase == Phase::Battle
            && self.status.is_playing()
            && self.turn == 2
        {
            let rem: Vec<usize> = self
                .p1_ships
                .iter()
                .filter(|s| !s.sunk())
                .map(|s| s.len)
                .collect();
            serde_json::to_string(&FleetAiState {
                shots: self.p2_shots.to_vec(),
                remaining_lens: rem,
            })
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
            return self.fire(2, cell as usize);
        }
        TickOutcome::clean()
    }

    fn render(&self) -> SceneFrame {
        let mut frame = SceneFrame::new(WIDTH, HEIGHT, "#10141a");

        if let Phase::PassCurtain(next_p) = self.phase {
            frame.round_rect(
                80.0,
                70.0,
                WIDTH - 160.0,
                HEIGHT - 140.0,
                12.0,
                Some("#18202b"),
                Some("#f6a728"),
                2.0,
            );
            frame.text(
                WIDTH * 0.5,
                HEIGHT * 0.42,
                format!("Pass Device to Player {next_p}"),
                "#eef1f4",
                26.0,
                true,
                TextAlign::Center,
            );
            frame.text(
                WIDTH * 0.5,
                HEIGHT * 0.56,
                "Click anywhere to reveal your fleet & radar",
                "#9aa4b2",
                15.0,
                false,
                TextAlign::Center,
            );
        } else {
            let (own_ships, own_shots, enemy_shots, title_l, title_r) = if self.phase
                == Phase::DeployP2
                || (self.mode == GameMode::Local2P && self.turn == 2)
            {
                (
                    &self.p2_ships,
                    &self.p1_shots,
                    &self.p2_shots,
                    "PLAYER 2 FLEET",
                    "ENEMY RADAR",
                )
            } else {
                (
                    &self.p1_ships,
                    &self.p2_shots,
                    &self.p1_shots,
                    "YOUR FLEET",
                    "ENEMY RADAR",
                )
            };
            self.draw_grid(&mut frame, LEFT_X, title_l, own_ships, own_shots, true);
            self.draw_grid(&mut frame, RIGHT_X, title_r, &[], enemy_shots, false);
        }

        let mut actions = Vec::new();
        if matches!(self.phase, Phase::DeployP1 | Phase::DeployP2) {
            actions.push(UiActionButton {
                id: "rotate".into(),
                label: if self.deploy_horiz {
                    "Orient: Horiz"
                } else {
                    "Orient: Vert"
                }
                .into(),
                active: false,
                disabled: false,
            });
            actions.push(UiActionButton {
                id: "randomize".into(),
                label: "Randomize Fleet".into(),
                active: true,
                disabled: false,
            });
        }

        let enemy_alive = if self.turn == 1 {
            self.p2_ships.iter().filter(|s| !s.sunk()).count()
        } else {
            self.p1_ships.iter().filter(|s| !s.sunk()).count()
        };

        frame.hud = HudSnapshot {
            metrics: vec![
                HudMetric {
                    label: "Phase".into(),
                    value: if self.phase == Phase::Battle {
                        "Battle"
                    } else {
                        "Deploy"
                    }
                    .into(),
                    accent: None,
                },
                HudMetric {
                    label: "Enemy Left".into(),
                    value: enemy_alive.to_string(),
                    accent: None,
                },
            ],
            turn_label: Some(self.last_note.clone()),
            ai_thinking: self.mode == GameMode::VsComputer
                && self.phase == Phase::Battle
                && self.status.is_playing()
                && self.turn == 2,
            extra_actions: actions,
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
    fn probability_ai_targets_adjacent_to_unsunk_hit() {
        let mut shots = vec![0u8; 100];
        shots[44] = 2; // Hit in center
        let st = FleetAiState {
            shots,
            remaining_lens: vec![3, 2],
        };
        let resp: serde_json::Value = serde_json::from_str(&compute_best_shot(
            &serde_json::to_string(&st).unwrap(),
            Difficulty::Expert,
            1,
        ))
        .unwrap();
        let target = resp["cell"].as_u64().unwrap() as usize;
        assert!([34, 54, 43, 45].contains(&target));
    }
}
