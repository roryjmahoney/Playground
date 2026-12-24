//! Gravity Shift — original 4-way vector-gravity chamber puzzle-action game.
//! Flip gravity in any cardinal direction to harvest key shards, trip laser switches,
//! collect mid-air Flux Orbs (refilling shift charges), and enter the Exit Singularity.

use serde::{Deserialize, Serialize};

use playground_core::{
    CardinalDir, Difficulty, DrawCmd, GameCommand, GameConfig, GameEngine, GameStatus, HudMetric,
    HudSnapshot, InputFrame, Rng, SceneFrame, SoundCue, TextAlign, TickOutcome,
};

const COLS: usize = 12;
const ROWS: usize = 9;
const TILE: f64 = 46.0;
const PAD: f64 = 18.0;
const WIDTH: f64 = COLS as f64 * TILE + PAD * 2.0;
const HEIGHT: f64 = ROWS as f64 * TILE + PAD * 2.0;

// # wall, S start, E exit, K key shard, X spike, F flux orb, W switch, L laser barrier (toggleable)
const CHAMBERS: [&[&str]; 12] = [
    &[
        "############",
        "#S   K    E#",
        "####   #####",
        "#          #",
        "#   ####   #",
        "#      K   #",
        "#  ##      #",
        "#       X  #",
        "############",
    ],
    &[
        "############",
        "#S  #   K E#",
        "#   #   ####",
        "# K #      #",
        "#   ###  F #",
        "#         X#",
        "#  X   ##  #",
        "#      #   #",
        "############",
    ],
    &[
        "############",
        "#S  W  L  E#",
        "#####  L   #",
        "#   K  L   #",
        "#  ##  ### #",
        "#  #     K #",
        "#  F   X   #",
        "#          #",
        "############",
    ],
    &[
        "############",
        "#S    X   K#",
        "#  ##      #",
        "#   #   #  #",
        "# K # F #  #",
        "#   #   # L#",
        "#   W     E#",
        "#   X   X  #",
        "############",
    ],
    &[
        "############",
        "#S #  K  #E#",
        "#  # ### #L#",
        "#  F  W    #",
        "# ###   ## #",
        "#  X  K  X #",
        "#     #    #",
        "#          #",
        "############",
    ],
    &[
        "############",
        "#S   X    E#",
        "#  #####  L#",
        "#  # K #  ##",
        "#  #   F   #",
        "#  W   # K #",
        "#      #   #",
        "# X   X    #",
        "############",
    ],
    &[
        "############",
        "#S  # K # E#",
        "#   #   #  #",
        "# # # # # ##",
        "# # F # W L#",
        "# #   #   ##",
        "#   X # K  #",
        "#          #",
        "############",
    ],
    &[
        "############",
        "#S  K   X  #",
        "###  ####  #",
        "#   F   #  #",
        "#  ###  #  #",
        "# W L   K E#",
        "#   L   ####",
        "# X        #",
        "############",
    ],
    &[
        "############",
        "#S #  X   K#",
        "#  #   ##  #",
        "#  F       #",
        "#  ##  # W #",
        "#  K   # L #",
        "#   X    #E#",
        "#          #",
        "############",
    ],
    &[
        "############",
        "#S K  #   E#",
        "#     #   L#",
        "#  #  #  ###",
        "#  #  F    #",
        "#  W  ## K #",
        "#   X    X #",
        "#          #",
        "############",
    ],
    &[
        "############",
        "#S   # K  X#",
        "#  # #     #",
        "#  # F ##  #",
        "#  #   #   #",
        "# K# W L  E#",
        "#  ### L####",
        "#      X   #",
        "############",
    ],
    &[
        "############",
        "#S K   X  K#",
        "###  ###   #",
        "#    F   # #",
        "#  W #   # #",
        "#  L # K # #",
        "#  L   X  E#",
        "#          #",
        "############",
    ],
];

#[derive(Debug, Clone, Serialize, Deserialize)]
struct GravitySave {
    level: usize,
    score: i64,
    total_shifts: u32,
}

pub struct GravityShiftGame {
    difficulty: Difficulty,
    rng: Rng,
    status: GameStatus,
    level: usize,
    tiles: Vec<char>,
    px: f64,
    py: f64,
    vx: f64,
    vy: f64,
    gravity: CardinalDir,
    charges: u32,
    max_charges: u32,
    keys_left: usize,
    laser_open: bool,
    score: i64,
    total_shifts: u32,
    deaths: u32,
    grounded: bool,
    pulse: f64,
}

impl GravityShiftGame {
    pub fn new(config: &GameConfig, seed: u64) -> Self {
        let max_charges = match config.difficulty {
            Difficulty::Easy => 3,
            Difficulty::Normal => 2,
            Difficulty::Hard | Difficulty::Expert => 1,
        };
        let mut g = Self {
            difficulty: config.difficulty,
            rng: Rng::from_seed(seed),
            status: GameStatus::Ready,
            level: 0,
            tiles: Vec::new(),
            px: 1.5,
            py: 1.5,
            vx: 0.0,
            vy: 0.0,
            gravity: CardinalDir::Down,
            charges: max_charges,
            max_charges,
            keys_left: 0,
            laser_open: false,
            score: 0,
            total_shifts: 0,
            deaths: 0,
            grounded: false,
            pulse: 0.0,
        };
        g.load_level(0);
        g
    }

    fn load_level(&mut self, level: usize) {
        self.level = level;
        self.tiles = vec![' '; COLS * ROWS];
        self.keys_left = 0;
        self.laser_open = false;
        self.vx = 0.0;
        self.vy = 0.0;
        self.gravity = CardinalDir::Down;
        self.charges = self.max_charges;
        self.grounded = false;

        if level < CHAMBERS.len() {
            for (y, row) in CHAMBERS[level].iter().enumerate() {
                for (x, ch) in row.chars().enumerate() {
                    if x >= COLS {
                        continue;
                    }
                    let id = y * COLS + x;
                    match ch {
                        'S' => {
                            self.px = x as f64 + 0.5;
                            self.py = y as f64 + 0.5;
                        }
                        'K' => {
                            self.tiles[id] = 'K';
                            self.keys_left += 1;
                        }
                        c => self.tiles[id] = c,
                    }
                }
            }
        } else {
            // Procedural Endless Vault chamber
            let mut r = Rng::from_seed(0x67a7_1777 + level as u64 * 97);
            for y in 0..ROWS {
                for x in 0..COLS {
                    if x == 0 || y == 0 || x == COLS - 1 || y == ROWS - 1 {
                        self.tiles[y * COLS + x] = '#';
                    }
                }
            }
            self.px = 1.5;
            self.py = 1.5;
            self.tiles[(ROWS - 2) * COLS + (COLS - 2)] = 'E';
            for _ in 0..8 {
                let x = r.gen_range(COLS - 4) + 2;
                let y = r.gen_range(ROWS - 4) + 2;
                if self.tiles[y * COLS + x] == ' ' {
                    self.tiles[y * COLS + x] = '#';
                }
            }
            let mut placed_k = 0;
            for _ in 0..40 {
                if placed_k >= 2 {
                    break;
                }
                let x = r.gen_range(COLS - 2) + 1;
                let y = r.gen_range(ROWS - 2) + 1;
                if self.tiles[y * COLS + x] == ' ' && (x, y) != (1, 1) {
                    self.tiles[y * COLS + x] = 'K';
                    placed_k += 1;
                    self.keys_left += 1;
                }
            }
            self.tiles[4 * COLS + 6] = 'F';
            self.tiles[(ROWS - 2) * COLS + 4] = 'X';
        }
    }

    fn is_solid(&self, tx: i32, ty: i32) -> bool {
        if tx < 0 || ty < 0 || tx >= COLS as i32 || ty >= ROWS as i32 {
            return true;
        }
        let ch = self.tiles[ty as usize * COLS + tx as usize];
        ch == '#' || (ch == 'L' && !self.laser_open)
    }

    fn shift_gravity(&mut self, dir: CardinalDir) -> bool {
        if dir == self.gravity {
            return false;
        }
        if !self.grounded && self.charges == 0 {
            return false;
        }
        if !self.grounded {
            self.charges -= 1;
        }
        self.gravity = dir;
        self.grounded = false;
        self.total_shifts += 1;
        true
    }
}

impl GameEngine for GravityShiftGame {
    fn metadata_id(&self) -> &'static str {
        "gravity-shift"
    }

    fn is_realtime(&self) -> bool {
        true
    }

    fn tick(&mut self, dt_seconds: f64, input: &InputFrame) -> TickOutcome {
        if let Some(dir) = input.pressed_dir() {
            if matches!(self.status, GameStatus::Ready) {
                self.status = GameStatus::Playing;
            }
            if self.status.is_playing() {
                let mut out = TickOutcome::dirty();
                if self.shift_gravity(dir) {
                    out.sounds.push(SoundCue::Move);
                } else {
                    out.sounds.push(SoundCue::Invalid);
                }
                return out;
            }
        }
        if input.key_pressed("r") {
            let lvl = self.level;
            self.load_level(lvl);
            return TickOutcome::dirty();
        }
        if !self.status.is_playing() {
            return TickOutcome::clean();
        }

        let dt = dt_seconds.clamp(0.0, 0.05);
        self.pulse += dt * 4.0;
        let (gx, gy) = self.gravity.delta();
        let accel = 18.0;
        self.vx = (self.vx + gx as f64 * accel * dt).clamp(-10.5, 10.5);
        self.vy = (self.vy + gy as f64 * accel * dt).clamp(-10.5, 10.5);
        if gx == 0 {
            self.vx *= 0.72;
        }
        if gy == 0 {
            self.vy *= 0.72;
        }

        let r = 0.34;
        // X axis
        let nx = self.px + self.vx * dt;
        let check_x = if self.vx > 0.0 {
            (nx + r).floor() as i32
        } else {
            (nx - r).floor() as i32
        };
        let top_y = (self.py - r + 0.05).floor() as i32;
        let bot_y = (self.py + r - 0.05).floor() as i32;
        let mut hit_x = false;
        if self.vx.abs() > 0.01 && (self.is_solid(check_x, top_y) || self.is_solid(check_x, bot_y))
        {
            hit_x = true;
            if self.vx > 0.0 {
                self.px = check_x as f64 - r;
            } else {
                self.px = (check_x + 1) as f64 + r;
            }
            self.vx = 0.0;
        } else {
            self.px = nx;
        }

        // Y axis
        let ny = self.py + self.vy * dt;
        let check_y = if self.vy > 0.0 {
            (ny + r).floor() as i32
        } else {
            (ny - r).floor() as i32
        };
        let left_x = (self.px - r + 0.05).floor() as i32;
        let right_x = (self.px + r - 0.05).floor() as i32;
        let mut hit_y = false;
        if self.vy.abs() > 0.01
            && (self.is_solid(left_x, check_y) || self.is_solid(right_x, check_y))
        {
            hit_y = true;
            if self.vy > 0.0 {
                self.py = check_y as f64 - r;
            } else {
                self.py = (check_y + 1) as f64 + r;
            }
            self.vy = 0.0;
        } else {
            self.py = ny;
        }

        if (gx != 0 && hit_x) || (gy != 0 && hit_y) {
            self.grounded = true;
            self.charges = self.max_charges;
        }

        let tx = (self.px.floor() as usize).min(COLS - 1);
        let ty = (self.py.floor() as usize).min(ROWS - 1);
        let id = ty * COLS + tx;
        let mut out = TickOutcome::dirty();

        match self.tiles[id] {
            'K' => {
                self.tiles[id] = ' ';
                self.keys_left = self.keys_left.saturating_sub(1);
                self.score += 100;
                out.sounds.push(SoundCue::Score);
            }
            'F' => {
                self.tiles[id] = ' ';
                self.charges = self.max_charges;
                self.score += 40;
                out.sounds.push(SoundCue::PowerUp);
            }
            'W' => {
                if !self.laser_open {
                    self.laser_open = true;
                    out.sounds.push(SoundCue::Clear);
                }
            }
            'X' => {
                self.deaths += 1;
                let lvl = self.level;
                self.load_level(lvl);
                out.sounds.push(SoundCue::Invalid);
            }
            'E' if self.keys_left == 0 => {
                self.score += 250;
                self.load_level(self.level + 1);
                out.sounds.push(SoundCue::Victory);
                out.request_save = true;
            }
            _ => {}
        }
        out
    }

    fn apply_command(&mut self, cmd: GameCommand) -> TickOutcome {
        match cmd {
            GameCommand::Start | GameCommand::Resume => {
                if matches!(self.status, GameStatus::Ready | GameStatus::Paused) {
                    self.status = GameStatus::Playing;
                }
                TickOutcome::dirty()
            }
            GameCommand::Pause => {
                if self.status.is_playing() {
                    self.status = GameStatus::Paused;
                }
                TickOutcome::dirty()
            }
            GameCommand::TogglePause => {
                if self.status.is_playing() {
                    self.status = GameStatus::Paused;
                } else if matches!(self.status, GameStatus::Paused) {
                    self.status = GameStatus::Playing;
                }
                TickOutcome::dirty()
            }
            GameCommand::Restart(seed) => {
                self.rng = Rng::from_seed(seed);
                self.score = 0;
                self.total_shifts = 0;
                self.deaths = 0;
                self.load_level(0);
                self.status = GameStatus::Playing;
                TickOutcome::dirty()
            }
            GameCommand::SetDifficulty(d) => {
                self.difficulty = d;
                self.max_charges = match d {
                    Difficulty::Easy => 3,
                    Difficulty::Normal => 2,
                    Difficulty::Hard | Difficulty::Expert => 1,
                };
                let lvl = self.level;
                self.load_level(lvl);
                TickOutcome::dirty()
            }
            _ => TickOutcome::clean(),
        }
    }

    fn render(&self) -> SceneFrame {
        let mut frame = SceneFrame::new(WIDTH, HEIGHT, "#101318");
        frame.round_rect(
            PAD - 2.0,
            PAD - 2.0,
            COLS as f64 * TILE + 4.0,
            ROWS as f64 * TILE + 4.0,
            6.0,
            Some("#151921"),
            Some("#2f3846"),
            1.5,
        );

        for y in 0..ROWS {
            for x in 0..COLS {
                let px = PAD + x as f64 * TILE;
                let py = PAD + y as f64 * TILE;
                let cx = px + TILE * 0.5;
                let cy = py + TILE * 0.5;
                match self.tiles[y * COLS + x] {
                    '#' => frame.round_rect(
                        px + 1.0,
                        py + 1.0,
                        TILE - 2.0,
                        TILE - 2.0,
                        4.0,
                        Some("#2d3644"),
                        Some("#445166"),
                        1.0,
                    ),
                    'K' => {
                        let r = 10.0 + self.pulse.sin() * 1.5;
                        frame.commands.push(DrawCmd::Polygon {
                            points: vec![(cx, cy - r), (cx + r, cy), (cx, cy + r), (cx - r, cy)],
                            fill: Some("#f6a728".into()),
                            stroke: Some("#fff0cf".into()),
                            stroke_width: 1.4,
                        });
                    }
                    'F' => frame.circle(cx, cy, 9.0, Some("#3aa9e8"), Some("#d6f1ff"), 1.4),
                    'W' => {
                        frame.round_rect(
                            px + 8.0,
                            py + 8.0,
                            TILE - 16.0,
                            TILE - 16.0,
                            5.0,
                            Some(if self.laser_open {
                                "#2ac084"
                            } else {
                                "#5e6878"
                            }),
                            Some("#eef1f4"),
                            1.4,
                        );
                        frame.text(cx, cy + 0.5, "S", "#111316", 12.0, true, TextAlign::Center);
                    }
                    'L' if !self.laser_open => {
                        frame.fill_rect(cx - 4.0, py + 2.0, 8.0, TILE - 4.0, "#e65245");
                    }
                    'X' => {
                        frame.commands.push(DrawCmd::Polygon {
                            points: vec![
                                (cx, py + 8.0),
                                (px + TILE - 8.0, py + TILE - 6.0),
                                (px + 8.0, py + TILE - 6.0),
                            ],
                            fill: Some("#e65245".into()),
                            stroke: Some("#ffcfc9".into()),
                            stroke_width: 1.0,
                        });
                    }
                    'E' => {
                        let open = self.keys_left == 0;
                        frame.circle(
                            cx,
                            cy,
                            16.0,
                            Some(if open { "#1b4536" } else { "#20242c" }),
                            Some(if open { "#2ac084" } else { "#6c7685" }),
                            3.0,
                        );
                        frame.circle(
                            cx,
                            cy,
                            7.0,
                            Some(if open { "#2ac084" } else { "#4a5260" }),
                            None,
                            0.0,
                        );
                    }
                    _ => {}
                }
            }
        }

        // Player core with directional gravity indicator arrow
        let pcx = PAD + self.px * TILE;
        let pcy = PAD + self.py * TILE;
        let (gx, gy) = self.gravity.delta();
        frame.circle(pcx, pcy, 15.0, Some("#eef1f4"), Some("#111316"), 1.8);
        frame.circle(
            pcx + gx as f64 * 6.0,
            pcy + gy as f64 * 6.0,
            5.0,
            Some("#f6a728"),
            None,
            0.0,
        );

        let chamber_name = if self.level < CHAMBERS.len() {
            format!("{}/12", self.level + 1)
        } else {
            format!("Vault {}", self.level + 1)
        };
        frame.hud = HudSnapshot {
            metrics: vec![
                HudMetric {
                    label: "Chamber".into(),
                    value: chamber_name,
                    accent: None,
                },
                HudMetric {
                    label: "Score".into(),
                    value: self.score.to_string(),
                    accent: None,
                },
                HudMetric {
                    label: "Charges".into(),
                    value: format!("{}/{}", self.charges, self.max_charges),
                    accent: None,
                },
                HudMetric {
                    label: "Keys".into(),
                    value: self.keys_left.to_string(),
                    accent: None,
                },
            ],
            status_banner: Some(if self.keys_left > 0 {
                "Shift gravity (WASD / Arrows / Swipe) to collect all Key Shards.".into()
            } else {
                "Exit Singularity unlocked! Fall into the green portal.".into()
            }),
            ..Default::default()
        };
        frame
    }

    fn status(&self) -> GameStatus {
        self.status.clone()
    }
    fn save_state(&self) -> Option<String> {
        serde_json::to_string(&GravitySave {
            level: self.level,
            score: self.score,
            total_shifts: self.total_shifts,
        })
        .ok()
    }
    fn load_state(&mut self, json: &str) -> bool {
        let Ok(s) = serde_json::from_str::<GravitySave>(json) else {
            return false;
        };
        self.score = s.score;
        self.total_shifts = s.total_shifts;
        self.load_level(s.level);
        self.status = GameStatus::Playing;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_twelve_chambers_load_with_exit_and_keys() {
        let mut g = GravityShiftGame::new(&GameConfig::default(), 1);
        for lvl in 0..12 {
            g.load_level(lvl);
            assert!(g.tiles.contains(&'E'), "level {lvl} missing exit");
            assert!(g.keys_left >= 1, "level {lvl} missing key shard");
        }
    }

    #[test]
    fn airborne_shift_consumes_charge() {
        let mut g = GravityShiftGame::new(&GameConfig::default(), 2);
        g.grounded = false;
        let before = g.charges;
        assert!(g.shift_gravity(CardinalDir::Right));
        assert_eq!(g.charges, before - 1);
    }
}
