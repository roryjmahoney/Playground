//! PrismPulse — original chromatic laser optics puzzle using 3-bit additive RGB color mixing.
//! Rotate mirrors (`/` & `\`) and 50/50 splitters to blend primary R/G/B emitters into
//! Yellow, Magenta, Cyan, or White beams powering every wavelength sensor simultaneously.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use playground_core::{
    Difficulty, DrawCmd, GameCommand, GameConfig, GameEngine, GameStatus, HudMetric, HudSnapshot,
    InputFrame, Rng, SceneFrame, SoundCue, TextAlign, TickOutcome,
};

const SIZE: usize = 8;
const CELL: f64 = 56.0;
const PAD: f64 = 24.0;
const WIDTH: f64 = SIZE as f64 * CELL + PAD * 2.0;
const HEIGHT: f64 = SIZE as f64 * CELL + PAD * 2.0;

// 3-bit RGB mask
const R: u8 = 1;
const G: u8 = 2;
const B: u8 = 4;

fn color_hex(mask: u8) -> &'static str {
    match mask & 7 {
        1 => "#e65245",
        2 => "#2ac084",
        4 => "#3aa9e8",
        3 => "#f6c93b", // Yellow (R+G)
        5 => "#e066c0", // Magenta (R+B)
        6 => "#3ad4d4", // Cyan (G+B)
        7 => "#f4f6f9", // White (R+G+B)
        _ => "#4c5563",
    }
}

fn color_code(mask: u8) -> &'static str {
    match mask & 7 {
        1 => "R",
        2 => "G",
        4 => "B",
        3 => "Y",
        5 => "M",
        6 => "C",
        7 => "W",
        _ => "·",
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
enum Dir {
    N,
    E,
    S,
    W,
}

impl Dir {
    fn delta(self) -> (i32, i32) {
        match self {
            Self::N => (0, -1),
            Self::E => (1, 0),
            Self::S => (0, 1),
            Self::W => (-1, 0),
        }
    }
    fn rot_cw(self) -> Self {
        match self {
            Self::N => Self::E,
            Self::E => Self::S,
            Self::S => Self::W,
            Self::W => Self::N,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
enum Optic {
    Empty,
    Emitter { dir: Dir, mask: u8 },
    Sensor { req_mask: u8 },
    Absorber,
    MirrorSlash,     // `/`
    MirrorBackslash, // `\`
    Splitter,        // 50/50 split perpendicular to entry axis
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct CellItem {
    optic: Optic,
    locked: bool,
}

#[derive(Debug, Clone)]
struct BeamSeg {
    r1: usize,
    c1: usize,
    r2: usize,
    c2: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct PrismSave {
    level: usize,
    moves: u32,
    grid: Vec<CellItem>,
}

fn build_level(level: usize) -> Vec<CellItem> {
    let mut grid = vec![
        CellItem {
            optic: Optic::Empty,
            locked: true
        };
        SIZE * SIZE
    ];
    let put = |g: &mut [CellItem], r: usize, c: usize, optic: Optic, locked: bool| {
        g[r * SIZE + c] = CellItem { optic, locked };
    };

    match level % 10 {
        0 => {
            // Intro bounce: Red -> mirror -> sensor
            put(
                &mut grid,
                1,
                0,
                Optic::Emitter {
                    dir: Dir::E,
                    mask: R,
                },
                true,
            );
            put(&mut grid, 1, 5, Optic::MirrorBackslash, false);
            put(&mut grid, 6, 5, Optic::Sensor { req_mask: R }, true);
            put(&mut grid, 3, 2, Optic::Absorber, true);
        }
        1 => {
            // Dual primary additive mix -> Magenta (R+B)
            put(
                &mut grid,
                2,
                0,
                Optic::Emitter {
                    dir: Dir::E,
                    mask: R,
                },
                true,
            );
            put(
                &mut grid,
                0,
                4,
                Optic::Emitter {
                    dir: Dir::S,
                    mask: B,
                },
                true,
            );
            put(&mut grid, 2, 4, Optic::Splitter, false);
            put(&mut grid, 2, 7, Optic::Sensor { req_mask: R }, true);
            put(&mut grid, 6, 4, Optic::Sensor { req_mask: B | R }, true);
        }
        2 => {
            // Yellow mix (R+G)
            put(
                &mut grid,
                0,
                2,
                Optic::Emitter {
                    dir: Dir::S,
                    mask: R,
                },
                true,
            );
            put(
                &mut grid,
                4,
                0,
                Optic::Emitter {
                    dir: Dir::E,
                    mask: G,
                },
                true,
            );
            put(&mut grid, 4, 2, Optic::Splitter, false);
            put(&mut grid, 4, 6, Optic::Sensor { req_mask: R | G }, true);
        }
        _ => {
            // Solvable-by-construction optical lab using deterministic variations
            let mut rng = Rng::from_seed(0x9157_0000 + level as u64 * 73);
            let er = 1 + (level % 3);
            let ec = 5 - (level % 2);
            let m1 = [R, G, B][level % 3];
            let m2 = [B, R, G][level % 3];
            put(
                &mut grid,
                er,
                0,
                Optic::Emitter {
                    dir: Dir::E,
                    mask: m1,
                },
                true,
            );
            put(
                &mut grid,
                0,
                ec,
                Optic::Emitter {
                    dir: Dir::S,
                    mask: m2,
                },
                true,
            );
            put(&mut grid, er, ec, Optic::Splitter, false);
            put(&mut grid, 6, ec, Optic::MirrorSlash, false);
            put(&mut grid, 6, 2, Optic::Sensor { req_mask: m1 | m2 }, true);
            let obs_r = (er + 3).min(7);
            let obs_c = rng.gen_range(2) + 1;
            if grid[obs_r * SIZE + obs_c].optic == Optic::Empty {
                put(&mut grid, obs_r, obs_c, Optic::Absorber, true);
            }
            if level >= 5 {
                let m3 = [G, B, R][level % 3];
                put(
                    &mut grid,
                    7,
                    3,
                    Optic::Emitter {
                        dir: Dir::N,
                        mask: m3,
                    },
                    true,
                );
                put(&mut grid, er, 7, Optic::Sensor { req_mask: m1 | m2 }, true);
            }
        }
    }

    // Trace solution first to verify exact sensor requirements, then scramble rotatable optics
    let (_, sensor_hits) = trace_beams(&grid);
    for (i, item) in grid.iter_mut().enumerate() {
        if let Optic::Sensor { ref mut req_mask } = item.optic
            && sensor_hits[i] > 0
        {
            *req_mask = sensor_hits[i];
        }
    }
    // Scramble rotatable mirror directions cleanly
    for (i, item) in grid.iter_mut().enumerate() {
        if !item.locked && i % 2 == 0 {
            if item.optic == Optic::MirrorBackslash {
                item.optic = Optic::MirrorSlash;
            } else if item.optic == Optic::MirrorSlash {
                item.optic = Optic::MirrorBackslash;
            }
        }
    }
    grid
}

fn reflect_slash(dir: Dir) -> Dir {
    // `/` reflects E->N, N->E, W->S, S->W
    match dir {
        Dir::E => Dir::N,
        Dir::N => Dir::E,
        Dir::W => Dir::S,
        Dir::S => Dir::W,
    }
}

fn reflect_backslash(dir: Dir) -> Dir {
    // `\` reflects E->S, S->E, W->N, N->W
    match dir {
        Dir::E => Dir::S,
        Dir::S => Dir::E,
        Dir::W => Dir::N,
        Dir::N => Dir::W,
    }
}

fn trace_beams(grid: &[CellItem]) -> (Vec<BeamSeg>, [u8; SIZE * SIZE]) {
    let mut segs = Vec::new();
    let mut hits = [0u8; SIZE * SIZE];
    let mut visited: HashSet<(usize, usize, Dir, u8)> = HashSet::new();
    let mut queue = Vec::new();

    for (i, item) in grid.iter().enumerate() {
        if let Optic::Emitter { dir, mask } = item.optic {
            queue.push((i / SIZE, i % SIZE, dir, mask));
        }
    }

    while let Some((sr, sc, dir, mask)) = queue.pop() {
        if !visited.insert((sr, sc, dir, mask)) {
            continue;
        }
        let (dc, dr) = dir.delta();
        let mut nr = sr as i32 + dr;
        let mut nc = sc as i32 + dc;
        let mut cur_r = sr;
        let mut cur_c = sc;
        while (0..SIZE as i32).contains(&nr) && (0..SIZE as i32).contains(&nc) {
            let ur = nr as usize;
            let uc = nc as usize;
            let idx = ur * SIZE + uc;
            segs.push(BeamSeg {
                r1: cur_r,
                c1: cur_c,
                r2: ur,
                c2: uc,
            });
            hits[idx] |= mask;
            match grid[idx].optic {
                Optic::Empty => {
                    cur_r = ur;
                    cur_c = uc;
                    nr += dr;
                    nc += dc;
                }
                Optic::MirrorSlash => {
                    queue.push((ur, uc, reflect_slash(dir), mask));
                    break;
                }
                Optic::MirrorBackslash => {
                    queue.push((ur, uc, reflect_backslash(dir), mask));
                    break;
                }
                Optic::Splitter => {
                    queue.push((ur, uc, dir, mask));
                    queue.push((ur, uc, dir.rot_cw(), mask));
                    queue.push((ur, uc, dir.rot_cw().rot_cw().rot_cw(), mask));
                    break;
                }
                Optic::Sensor { .. } | Optic::Absorber | Optic::Emitter { .. } => {
                    break;
                }
            }
        }
    }
    (segs, hits)
}

pub struct PrismPulseGame {
    level: usize,
    grid: Vec<CellItem>,
    history: Vec<Vec<CellItem>>,
    moves: u32,
    score: i64,
    status: GameStatus,
    segs: Vec<BeamSeg>,
    hits: [u8; SIZE * SIZE],
}

impl PrismPulseGame {
    pub fn new(config: &GameConfig, _seed: u64) -> Self {
        let start_lvl = match config.difficulty {
            Difficulty::Easy => 0,
            Difficulty::Normal => 1,
            Difficulty::Hard => 4,
            Difficulty::Expert => 7,
        };
        let mut g = Self {
            level: start_lvl,
            grid: Vec::new(),
            history: Vec::new(),
            moves: 0,
            score: 0,
            status: GameStatus::Playing,
            segs: Vec::new(),
            hits: [0; SIZE * SIZE],
        };
        g.load_level(start_lvl);
        g
    }

    fn load_level(&mut self, level: usize) {
        self.level = level;
        self.grid = build_level(level);
        self.history.clear();
        self.moves = 0;
        self.status = GameStatus::Playing;
        let (s, h) = trace_beams(&self.grid);
        self.segs = s;
        self.hits = h;
    }

    fn click_cell(&mut self, r: usize, c: usize) -> TickOutcome {
        if !self.status.is_playing() {
            return TickOutcome::clean();
        }
        let idx = r * SIZE + c;
        if self.grid[idx].locked {
            return TickOutcome::clean().with_sound(SoundCue::Invalid);
        }
        self.history.push(self.grid.clone());
        match self.grid[idx].optic {
            Optic::MirrorSlash => self.grid[idx].optic = Optic::MirrorBackslash,
            Optic::MirrorBackslash => self.grid[idx].optic = Optic::Splitter,
            Optic::Splitter => self.grid[idx].optic = Optic::MirrorSlash,
            _ => {
                self.history.pop();
                return TickOutcome::clean();
            }
        }
        self.moves += 1;
        let (s, h) = trace_beams(&self.grid);
        self.segs = s;
        self.hits = h;

        let mut out = TickOutcome::dirty().with_sound(SoundCue::Tick).with_save();
        let all_sensors = self.grid.iter().enumerate().all(|(i, item)| {
            if let Optic::Sensor { req_mask } = item.optic {
                (self.hits[i] & 7) == (req_mask & 7)
            } else {
                true
            }
        });
        if all_sensors {
            let bonus = (350 - self.moves as i64 * 12).max(60);
            self.score += bonus;
            out.sounds.push(SoundCue::Victory);
            self.status = GameStatus::Won {
                summary: format!(
                    "Lab {} calibrated in {} flips (+{bonus})!",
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

impl GameEngine for PrismPulseGame {
    fn metadata_id(&self) -> &'static str {
        "prism-pulse"
    }
    fn is_realtime(&self) -> bool {
        false
    }

    fn tick(&mut self, _dt: f64, input: &InputFrame) -> TickOutcome {
        if input.key_pressed("r") {
            let l = self.level;
            self.load_level(l);
            return TickOutcome::dirty();
        }
        if input.key_pressed("u") {
            return self.apply_command(GameCommand::Undo);
        }
        if let Some((px, py, _)) = input.pointer_just_down {
            let c = ((px - PAD) / CELL).floor() as isize;
            let r = ((py - PAD) / CELL).floor() as isize;
            if (0..SIZE as isize).contains(&c) && (0..SIZE as isize).contains(&r) {
                return self.click_cell(r as usize, c as usize);
            }
        }
        TickOutcome::clean()
    }

    fn apply_command(&mut self, cmd: GameCommand) -> TickOutcome {
        match cmd {
            GameCommand::Restart(_) => {
                if matches!(self.status, GameStatus::Won { .. }) {
                    self.load_level((self.level + 1) % 10);
                } else {
                    let l = self.level;
                    self.load_level(l);
                }
                TickOutcome::dirty()
            }
            GameCommand::SetDifficulty(d) => {
                let start_lvl = match d {
                    Difficulty::Easy => 0,
                    Difficulty::Normal => 1,
                    Difficulty::Hard => 4,
                    Difficulty::Expert => 7,
                };
                self.load_level(start_lvl);
                TickOutcome::dirty()
            }
            GameCommand::Undo => {
                if let Some(prev) = self.history.pop() {
                    self.grid = prev;
                    let (s, h) = trace_beams(&self.grid);
                    self.segs = s;
                    self.hits = h;
                    TickOutcome::dirty().with_sound(SoundCue::Tick)
                } else {
                    TickOutcome::clean()
                }
            }
            _ => TickOutcome::clean(),
        }
    }

    fn render(&self) -> SceneFrame {
        let mut frame = SceneFrame::new(WIDTH, HEIGHT, "#0f1217");
        frame.round_rect(
            PAD - 2.0,
            PAD - 2.0,
            SIZE as f64 * CELL + 4.0,
            SIZE as f64 * CELL + 4.0,
            6.0,
            Some("#141920"),
            Some("#2d3645"),
            1.5,
        );
        frame.commands.push(DrawCmd::GridLines {
            x: PAD,
            y: PAD,
            w: SIZE as f64 * CELL,
            h: SIZE as f64 * CELL,
            cols: SIZE as u32,
            rows: SIZE as u32,
            color: "rgba(255,255,255,0.05)".into(),
            line_width: 1.0,
        });

        // Beams drawn using combined cell color for crisp visual additive mixing
        for seg in &self.segs {
            let x1 = PAD + seg.c1 as f64 * CELL + CELL * 0.5;
            let y1 = PAD + seg.r1 as f64 * CELL + CELL * 0.5;
            let x2 = PAD + seg.c2 as f64 * CELL + CELL * 0.5;
            let y2 = PAD + seg.r2 as f64 * CELL + CELL * 0.5;
            let col = color_hex(self.hits[seg.r2 * SIZE + seg.c2]);
            frame.commands.push(DrawCmd::GlowLine {
                x1,
                y1,
                x2,
                y2,
                color: col.into(),
                core_width: 3.5,
                halo_width: 9.0,
            });
        }

        // Optics
        for (i, item) in self.grid.iter().enumerate() {
            let r = i / SIZE;
            let c = i % SIZE;
            let x = PAD + c as f64 * CELL;
            let y = PAD + r as f64 * CELL;
            let cx = x + CELL * 0.5;
            let cy = y + CELL * 0.5;
            match item.optic {
                Optic::Emitter { dir, mask } => {
                    let col = color_hex(mask);
                    frame.round_rect(
                        x + 8.0,
                        y + 8.0,
                        CELL - 16.0,
                        CELL - 16.0,
                        8.0,
                        Some("#1f2631"),
                        Some(col),
                        2.2,
                    );
                    let (dx, dy) = dir.delta();
                    frame.circle(
                        cx + dx as f64 * 12.0,
                        cy + dy as f64 * 12.0,
                        5.0,
                        Some(col),
                        None,
                        0.0,
                    );
                    frame.text(
                        cx,
                        cy + 0.5,
                        color_code(mask),
                        col,
                        13.0,
                        true,
                        TextAlign::Center,
                    );
                }
                Optic::Sensor { req_mask } => {
                    let matched = (self.hits[i] & 7) == (req_mask & 7);
                    let col = color_hex(req_mask);
                    frame.circle(
                        cx,
                        cy,
                        18.0,
                        Some(if matched { col } else { "#1a2029" }),
                        Some(col),
                        2.6,
                    );
                    frame.text(
                        cx,
                        cy + 0.5,
                        color_code(req_mask),
                        if matched { "#111316" } else { col },
                        13.0,
                        true,
                        TextAlign::Center,
                    );
                }
                Optic::Absorber => {
                    frame.round_rect(
                        x + 12.0,
                        y + 12.0,
                        CELL - 24.0,
                        CELL - 24.0,
                        4.0,
                        Some("#252a32"),
                        Some("#5a6475"),
                        1.5,
                    );
                    frame.line(
                        x + 16.0,
                        y + 16.0,
                        x + CELL - 16.0,
                        y + CELL - 16.0,
                        "#687385",
                        2.0,
                    );
                }
                Optic::MirrorSlash => {
                    frame.round_rect(
                        x + 4.0,
                        y + 4.0,
                        CELL - 8.0,
                        CELL - 8.0,
                        6.0,
                        Some("rgba(255,255,255,0.03)"),
                        Some(if item.locked { "#394250" } else { "#f6a728" }),
                        1.2,
                    );
                    frame.line(
                        x + 12.0,
                        y + CELL - 12.0,
                        x + CELL - 12.0,
                        y + 12.0,
                        "#eef1f4",
                        5.0,
                    );
                }
                Optic::MirrorBackslash => {
                    frame.round_rect(
                        x + 4.0,
                        y + 4.0,
                        CELL - 8.0,
                        CELL - 8.0,
                        6.0,
                        Some("rgba(255,255,255,0.03)"),
                        Some(if item.locked { "#394250" } else { "#f6a728" }),
                        1.2,
                    );
                    frame.line(
                        x + 12.0,
                        y + 12.0,
                        x + CELL - 12.0,
                        y + CELL - 12.0,
                        "#eef1f4",
                        5.0,
                    );
                }
                Optic::Splitter => {
                    frame.commands.push(DrawCmd::Polygon {
                        points: vec![
                            (cx, y + 10.0),
                            (x + CELL - 10.0, cy),
                            (cx, y + CELL - 10.0),
                            (x + 10.0, cy),
                        ],
                        fill: Some("rgba(58,169,232,0.2)".into()),
                        stroke: Some("#3aa9e8".into()),
                        stroke_width: 2.0,
                    });
                }
                Optic::Empty => {}
            }
        }

        let total_s = self
            .grid
            .iter()
            .filter(|it| matches!(it.optic, Optic::Sensor { .. }))
            .count();
        let lit_s = self
            .grid
            .iter()
            .enumerate()
            .filter(|&(i, it)| matches!(it.optic, Optic::Sensor { req_mask } if (self.hits[i] & 7) == (req_mask & 7)))
            .count();

        frame.hud = HudSnapshot {
            metrics: vec![
                HudMetric { label: "Lab".into(), value: format!("{}/10", self.level + 1), accent: None },
                HudMetric { label: "Sensors".into(), value: format!("{lit_s}/{total_s}"), accent: None },
                HudMetric { label: "Moves".into(), value: self.moves.to_string(), accent: None },
                HudMetric { label: "Score".into(), value: self.score.to_string(), accent: None },
            ],
            can_undo: !self.history.is_empty(),
            status_banner: Some("Tap amber-framed mirrors to flip angles and match RGB sensor codes (R/G/B/Y/M/C/W).".into()),
            ..Default::default()
        };
        frame
    }

    fn status(&self) -> GameStatus {
        self.status.clone()
    }
    fn save_state(&self) -> Option<String> {
        serde_json::to_string(&PrismSave {
            level: self.level,
            moves: self.moves,
            grid: self.grid.clone(),
        })
        .ok()
    }
    fn load_state(&mut self, json: &str) -> bool {
        let Ok(s) = serde_json::from_str::<PrismSave>(json) else {
            return false;
        };
        if s.grid.len() != SIZE * SIZE {
            return false;
        }
        self.level = s.level;
        self.moves = s.moves;
        self.grid = s.grid;
        let (sg, ht) = trace_beams(&self.grid);
        self.segs = sg;
        self.hits = ht;
        self.status = GameStatus::Playing;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn additive_rgb_mixing_and_raycaster_termination() {
        let grid = build_level(1);
        let (segs, _) = trace_beams(&grid);
        assert!(!segs.is_empty());
        assert_eq!(color_code(R | B), "M");
        assert_eq!(color_code(R | G | B), "W");
    }

    #[test]
    fn mirror_rotation_flips_beam_path() {
        let mut g = PrismPulseGame::new(&GameConfig::default(), 1);
        g.load_level(0);
        assert!(g.click_cell(1, 5).dirty);
    }
}
