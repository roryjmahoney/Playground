//! Maze Chase — original circuit-maze runner where a Spark Drone harvests energy
//! cores across 4 original symmetric layouts while evading 4 distinct AI hunter drones
//! (Direct Pursuit, Ahead Interceptor, Vector Flanker, Zone Sweeper).

use playground_core::{
    CardinalDir, Difficulty, DrawCmd, GameCommand, GameConfig, GameEngine, GameStatus, HudMetric,
    HudSnapshot, InputFrame, Rng, SceneFrame, SoundCue, TickOutcome,
};

const COLS: usize = 19;
const ROWS: usize = 15;
const TILE: f64 = 30.0;
const PAD: f64 = 16.0;
const WIDTH: f64 = COLS as f64 * TILE + PAD * 2.0;
const HEIGHT: f64 = ROWS as f64 * TILE + PAD * 2.0;

// # wall, . core, o overcharge node, ' ' open, P spawn, H hunter bay
const MAPS: [&[&str]; 4] = [
    &[
        "###################",
        "#o..#.........#..o#",
        "#.#.#.#######.#.#.#",
        "#.#.............#.#",
        "#.#.### #.# ###.#.#",
        "#...#   H H   #...#",
        "###.# ### ### #.###",
        "    . #     # .    ",
        "###.# ####### #.###",
        "#.....#..P..#.....#",
        "#.###.#.###.#.###.#",
        "#..#...........#..#",
        "##.#.### # ###.#.##",
        "#o.......#.......o#",
        "###################",
    ],
    &[
        "###################",
        "#o.......#.......o#",
        "#.###.##.#.##.###.#",
        "#.#...#.....#...#.#",
        "#.#.#.### ###.#.#.#",
        "#...#.. H H ..#...#",
        "###.## ## ## ##.###",
        "    ...  P  ...    ",
        "###.## ##### ##.###",
        "#...#...#.#...#...#",
        "#.#.###.#.#.###.#.#",
        "#.#...#.....#...#.#",
        "#.###.#.###.#.###.#",
        "#o...............o#",
        "###################",
    ],
    &[
        "###################",
        "#o..##.......##..o#",
        "#.#.##.#####.##.#.#",
        "#.#......#......#.#",
        "#.##.###.#.###.##.#",
        "#....#  H H  #....#",
        "####.# ## ## #.####",
        "    .#   P   #.    ",
        "####.# ##### #.####",
        "#....#...#...#....#",
        "#.######.#.######.#",
        "#...#.........#...#",
        "#.#.#.###.###.#.#.#",
        "#o..#....#....#..o#",
        "###################",
    ],
    &[
        "###################",
        "#o...............o#",
        "#.###.#######.###.#",
        "#.#...#..#..#...#.#",
        "#...#.#.###.#.#...#",
        "###.#...H H...#.###",
        "#...### ## ## ###.#",
        "  .    ..P..    .  ",
        "#.###.#######.###.#",
        "#.#.....#.#.....#.#",
        "#.#.###.#.#.###.#.#",
        "#.#...#.....#...#.#",
        "#.###.#.###.#.###.#",
        "#o..#....#....#..o#",
        "###################",
    ],
];

#[derive(Debug, Clone, Copy)]
struct Hunter {
    x: f64,
    y: f64,
    dir: CardinalDir,
    kind: u8, // 0=Direct, 1=Interceptor, 2=Flanker, 3=Sweeper
    stunned_timer: f64,
    home: (f64, f64),
    color: &'static str,
}

pub struct MazeChaseGame {
    difficulty: Difficulty,
    rng: Rng,
    status: GameStatus,
    level: usize,
    walls: Vec<bool>,
    cores: Vec<u8>, // 0=none, 1=core, 2=overcharge
    px: f64,
    py: f64,
    pdir: CardinalDir,
    desired_dir: CardinalDir,
    hunters: Vec<Hunter>,
    lives: u32,
    score: i64,
    overcharge_timer: f64,
    combo: u32,
    invuln_timer: f64,
    elapsed: f64,
}

impl MazeChaseGame {
    pub fn new(config: &GameConfig, seed: u64) -> Self {
        let mut g = Self {
            difficulty: config.difficulty,
            rng: Rng::from_seed(seed),
            status: GameStatus::Ready,
            level: 0,
            walls: Vec::new(),
            cores: Vec::new(),
            px: 9.0,
            py: 9.0,
            pdir: CardinalDir::Right,
            desired_dir: CardinalDir::Right,
            hunters: Vec::new(),
            lives: 3,
            score: 0,
            overcharge_timer: 0.0,
            combo: 0,
            invuln_timer: 0.0,
            elapsed: 0.0,
        };
        g.load_level(0, true);
        g
    }

    fn load_level(&mut self, level: usize, reset_score: bool) {
        self.level = level;
        if reset_score {
            self.score = 0;
            self.lives = 3;
            self.elapsed = 0.0;
        }
        let map = MAPS[level % MAPS.len()];
        self.walls = vec![false; COLS * ROWS];
        self.cores = vec![0; COLS * ROWS];
        self.hunters.clear();
        let hunter_colors = ["#e65245", "#3aa9e8", "#f6a728", "#c29248"];
        let mut h_idx = 0usize;

        for (y, row) in map.iter().enumerate() {
            for (x, ch) in row.chars().enumerate() {
                if x >= COLS {
                    continue;
                }
                let id = y * COLS + x;
                match ch {
                    '#' => self.walls[id] = true,
                    '.' => self.cores[id] = 1,
                    'o' => self.cores[id] = 2,
                    'P' => {
                        self.px = x as f64 + 0.5;
                        self.py = y as f64 + 0.5;
                    }
                    'H' => {
                        for k in 0..2 {
                            let idx = (h_idx * 2 + k).min(3);
                            self.hunters.push(Hunter {
                                x: x as f64 + 0.5,
                                y: y as f64 + 0.5 - (k as f64 * 0.25),
                                dir: if idx.is_multiple_of(2) {
                                    CardinalDir::Left
                                } else {
                                    CardinalDir::Right
                                },
                                kind: idx as u8,
                                stunned_timer: 0.0,
                                home: (x as f64 + 0.5, y as f64 + 0.5),
                                color: hunter_colors[idx],
                            });
                        }
                        h_idx += 1;
                    }
                    _ => {}
                }
            }
        }
        self.pdir = CardinalDir::Left;
        self.desired_dir = CardinalDir::Left;
        self.overcharge_timer = 0.0;
        self.combo = 0;
        self.invuln_timer = 1.0;
    }

    fn is_wall(&self, tx: i32, ty: i32) -> bool {
        if ty < 0 || ty >= ROWS as i32 {
            return true;
        }
        if tx < 0 || tx >= COLS as i32 {
            return false; // warp tunnel
        }
        self.walls[ty as usize * COLS + tx as usize]
    }

    fn can_step(&self, x: f64, y: f64, dir: CardinalDir) -> bool {
        let tx = x.floor() as i32;
        let ty = y.floor() as i32;
        let (dx, dy) = dir.delta();
        !self.is_wall(tx + dx, ty + dy)
    }

    fn remaining_cores(&self) -> usize {
        self.cores.iter().filter(|&&c| c > 0).count()
    }

    fn player_speed(&self) -> f64 {
        4.9 + (self.level as f64 * 0.2).min(1.6)
    }

    fn hunter_speed(&self, stunned: bool) -> f64 {
        if stunned {
            return 2.3;
        }
        let mult = match self.difficulty {
            Difficulty::Easy => 0.72,
            Difficulty::Normal => 0.84,
            Difficulty::Hard => 0.94,
            Difficulty::Expert => 1.03,
        };
        (self.player_speed() * mult).min(5.6)
    }

    fn move_entity(&self, x: &mut f64, y: &mut f64, dir: CardinalDir, dist: f64) {
        let (dx, dy) = dir.delta();
        let cx = x.floor() + 0.5;
        let cy = y.floor() + 0.5;
        // Gently center on orthogonal axis when moving along corridors
        if dx != 0 {
            *y += (cy - *y).clamp(-dist * 1.6, dist * 1.6);
        } else {
            *x += (cx - *x).clamp(-dist * 1.6, dist * 1.6);
        }
        let nx = *x + dx as f64 * dist;
        let ny = *y + dy as f64 * dist;
        let probe_x = (nx + dx as f64 * 0.38).floor() as i32;
        let probe_y = (ny + dy as f64 * 0.38).floor() as i32;
        if !self.is_wall(probe_x, probe_y) {
            *x = nx;
            *y = ny;
        } else {
            *x = cx;
            *y = cy;
        }
        if *x < 0.1 {
            *x = COLS as f64 - 0.15;
        } else if *x > COLS as f64 - 0.1 {
            *x = 0.15;
        }
    }

    fn choose_hunter_dir(&mut self, idx: usize) -> CardinalDir {
        let h = self.hunters[idx];
        let tx = h.x.floor() as i32;
        let ty = h.y.floor() as i32;
        let candidates = [
            CardinalDir::Up,
            CardinalDir::Down,
            CardinalDir::Left,
            CardinalDir::Right,
        ];
        let mut valid = Vec::with_capacity(4);
        for d in candidates {
            let (dx, dy) = d.delta();
            if d != h.dir.opposite() && !self.is_wall(tx + dx, ty + dy) {
                valid.push(d);
            }
        }
        if valid.is_empty() {
            return h.dir.opposite();
        }
        if h.stunned_timer > 0.0 {
            // Flee away from player
            valid.sort_by(|a, b| {
                let (ax, ay) = a.delta();
                let (bx, by) = b.delta();
                let da = (tx as f64 + ax as f64 - self.px).powi(2)
                    + (ty as f64 + ay as f64 - self.py).powi(2);
                let db = (tx as f64 + bx as f64 - self.px).powi(2)
                    + (ty as f64 + by as f64 - self.py).powi(2);
                db.total_cmp(&da)
            });
            return valid[0];
        }

        let (pdx, pdy) = self.pdir.delta();
        let (target_x, target_y) = match h.kind {
            0 => (self.px, self.py), // Direct Pursuit
            1 => (self.px + pdx as f64 * 4.0, self.py + pdy as f64 * 4.0), // Interceptor
            2 => (
                self.px + (self.px - self.hunters[0].x) * 0.5,
                self.py + (self.py - self.hunters[0].y) * 0.5,
            ), // Flanker
            _ => {
                let d2 = (self.px - h.x).powi(2) + (self.py - h.y).powi(2);
                if d2 < 25.0 {
                    (1.5, ROWS as f64 - 2.0)
                } else {
                    (self.px, self.py)
                }
            }
        };

        valid.sort_by(|a, b| {
            let (ax, ay) = a.delta();
            let (bx, by) = b.delta();
            let da = (tx as f64 + ax as f64 + 0.5 - target_x).powi(2)
                + (ty as f64 + ay as f64 + 0.5 - target_y).powi(2);
            let db = (tx as f64 + bx as f64 + 0.5 - target_x).powi(2)
                + (ty as f64 + by as f64 + 0.5 - target_y).powi(2);
            da.total_cmp(&db)
        });
        valid[0]
    }
}

impl GameEngine for MazeChaseGame {
    fn metadata_id(&self) -> &'static str {
        "maze-chase"
    }

    fn is_realtime(&self) -> bool {
        true
    }

    fn tick(&mut self, dt_seconds: f64, input: &InputFrame) -> TickOutcome {
        if let Some(d) = input.pressed_dir() {
            if matches!(self.status, GameStatus::Ready) {
                self.status = GameStatus::Playing;
            }
            self.desired_dir = d;
        }
        if !self.status.is_playing() {
            return TickOutcome::clean();
        }
        let dt = dt_seconds.clamp(0.0, 0.05);
        self.elapsed += dt;
        self.invuln_timer = (self.invuln_timer - dt).max(0.0);
        if self.overcharge_timer > 0.0 {
            self.overcharge_timer = (self.overcharge_timer - dt).max(0.0);
            if self.overcharge_timer == 0.0 {
                self.combo = 0;
            }
        }

        // Player turning if near center or reversing
        if self.desired_dir == self.pdir.opposite() {
            self.pdir = self.desired_dir;
        } else {
            let ox = (self.px.fract() - 0.5).abs();
            let oy = (self.py.fract() - 0.5).abs();
            if ox < 0.28 && oy < 0.28 && self.can_step(self.px, self.py, self.desired_dir) {
                self.pdir = self.desired_dir;
            }
        }
        let pstep = self.player_speed() * dt;
        let (mut px, mut py) = (self.px, self.py);
        self.move_entity(&mut px, &mut py, self.pdir, pstep);
        self.px = px;
        self.py = py;

        let mut out = TickOutcome::dirty();
        // Collect core
        let tx = (self.px.floor() as isize).clamp(0, COLS as isize - 1) as usize;
        let ty = (self.py.floor() as isize).clamp(0, ROWS as isize - 1) as usize;
        let cid = ty * COLS + tx;
        match self.cores[cid] {
            1 => {
                self.cores[cid] = 0;
                self.score += 10;
                out.sounds.push(SoundCue::Tick);
            }
            2 => {
                self.cores[cid] = 0;
                self.score += 50;
                self.overcharge_timer = match self.difficulty {
                    Difficulty::Easy => 9.0,
                    Difficulty::Normal => 7.0,
                    Difficulty::Hard => 5.5,
                    Difficulty::Expert => 4.2,
                };
                self.combo = 0;
                for h in &mut self.hunters {
                    h.stunned_timer = self.overcharge_timer;
                    h.dir = h.dir.opposite();
                }
                out.sounds.push(SoundCue::PowerUp);
            }
            _ => {}
        }

        if self.remaining_cores() == 0 {
            self.score += 300;
            self.load_level(self.level + 1, false);
            out.sounds.push(SoundCue::Victory);
            return out;
        }

        // Update hunters
        for i in 0..self.hunters.len() {
            if self.hunters[i].stunned_timer > 0.0 {
                self.hunters[i].stunned_timer = (self.hunters[i].stunned_timer - dt).max(0.0);
            }
            let near_center = (self.hunters[i].x.fract() - 0.5).abs() < 0.16
                && (self.hunters[i].y.fract() - 0.5).abs() < 0.16;
            if near_center
                || !self.can_step(self.hunters[i].x, self.hunters[i].y, self.hunters[i].dir)
            {
                let d = self.choose_hunter_dir(i);
                self.hunters[i].dir = d;
            }
            let spd = self.hunter_speed(self.hunters[i].stunned_timer > 0.0);
            let mut hx = self.hunters[i].x;
            let mut hy = self.hunters[i].y;
            let hd = self.hunters[i].dir;
            self.move_entity(&mut hx, &mut hy, hd, spd * dt);
            self.hunters[i].x = hx;
            self.hunters[i].y = hy;

            // Check collision with player
            let d2 = (hx - self.px).powi(2) + (hy - self.py).powi(2);
            if d2 < 0.36 {
                if self.hunters[i].stunned_timer > 0.0 {
                    self.combo += 1;
                    self.score += 200 * (1i64 << (self.combo - 1).min(3));
                    self.hunters[i].x = self.hunters[i].home.0;
                    self.hunters[i].y = self.hunters[i].home.1;
                    self.hunters[i].stunned_timer = 0.0;
                    out.sounds.push(SoundCue::Capture);
                } else if self.invuln_timer <= 0.0 {
                    self.lives = self.lives.saturating_sub(1);
                    if self.lives == 0 {
                        self.status = GameStatus::Lost {
                            summary: format!("Intercepted in Sector {}.", self.level + 1),
                            score: Some(self.score),
                        };
                        out.sounds.push(SoundCue::Defeat);
                        return out;
                    }
                    self.px = 9.5;
                    self.py = 9.5;
                    self.invuln_timer = 2.0;
                    for h in &mut self.hunters {
                        h.x = h.home.0;
                        h.y = h.home.1;
                    }
                    out.sounds.push(SoundCue::Invalid);
                }
            }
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
                self.load_level(0, true);
                self.status = GameStatus::Playing;
                TickOutcome::dirty()
            }
            GameCommand::SetDifficulty(d) => {
                self.difficulty = d;
                self.load_level(0, true);
                self.status = GameStatus::Ready;
                TickOutcome::dirty()
            }
            _ => TickOutcome::clean(),
        }
    }

    fn render(&self) -> SceneFrame {
        let mut frame = SceneFrame::new(WIDTH, HEIGHT, "#0f1217");
        for y in 0..ROWS {
            for x in 0..COLS {
                let id = y * COLS + x;
                let px = PAD + x as f64 * TILE;
                let py = PAD + y as f64 * TILE;
                if self.walls[id] {
                    frame.round_rect(
                        px + 1.5,
                        py + 1.5,
                        TILE - 3.0,
                        TILE - 3.0,
                        5.0,
                        Some("#1c2430"),
                        Some("#33445a"),
                        1.2,
                    );
                } else if self.cores[id] == 1 {
                    frame.circle(
                        px + TILE * 0.5,
                        py + TILE * 0.5,
                        3.0,
                        Some("#cbd4df"),
                        None,
                        0.0,
                    );
                } else if self.cores[id] == 2 {
                    let cx = px + TILE * 0.5;
                    let cy = py + TILE * 0.5;
                    frame.circle(cx, cy, 7.5, Some("#f6a728"), Some("#ffe4ae"), 1.5);
                }
            }
        }

        // Player: original directional Spark Drone (chevron diamond)
        let pcx = PAD + self.px * TILE;
        let pcy = PAD + self.py * TILE;
        let blink = self.invuln_timer > 0.0 && ((self.elapsed * 12.0) as i32) % 2 == 0;
        if !blink {
            let (dx, dy) = self.pdir.delta();
            let fx = dx as f64;
            let fy = dy as f64;
            let sx = -fy;
            let sy = fx;
            frame.commands.push(DrawCmd::Polygon {
                points: vec![
                    (pcx + fx * 11.5, pcy + fy * 11.5),
                    (pcx - fx * 6.0 + sx * 9.5, pcy - fy * 6.0 + sy * 9.5),
                    (pcx - fx * 2.5, pcy - fy * 2.5),
                    (pcx - fx * 6.0 - sx * 9.5, pcy - fy * 6.0 - sy * 9.5),
                ],
                fill: Some("#2ac084".to_string()),
                stroke: Some("#d6ffee".to_string()),
                stroke_width: 1.5,
            });
        }

        // Original Hunter Drones (hexagonal armored pods)
        for h in &self.hunters {
            let hx = PAD + h.x * TILE;
            let hy = PAD + h.y * TILE;
            let col = if h.stunned_timer > 0.0 {
                if h.stunned_timer < 1.8 && ((self.elapsed * 10.0) as i32) % 2 == 0 {
                    "#eef1f4"
                } else {
                    "#3aa9e8"
                }
            } else {
                h.color
            };
            let mut pts = Vec::with_capacity(6);
            for k in 0..6 {
                let ang = std::f64::consts::TAU * (k as f64) / 6.0 - std::f64::consts::FRAC_PI_6;
                pts.push((hx + ang.cos() * 10.5, hy + ang.sin() * 10.5));
            }
            frame.commands.push(DrawCmd::Polygon {
                points: pts,
                fill: Some(col.to_string()),
                stroke: Some("#111316".to_string()),
                stroke_width: 1.5,
            });
            frame.circle(hx, hy, 3.3, Some("#111316"), None, 0.0);
        }

        frame.hud = HudSnapshot {
            metrics: vec![
                HudMetric {
                    label: "Score".into(),
                    value: self.score.to_string(),
                    accent: None,
                },
                HudMetric {
                    label: "Sector".into(),
                    value: (self.level + 1).to_string(),
                    accent: None,
                },
                HudMetric {
                    label: "Lives".into(),
                    value: self.lives.to_string(),
                    accent: None,
                },
                HudMetric {
                    label: "Cores".into(),
                    value: self.remaining_cores().to_string(),
                    accent: None,
                },
            ],
            status_banner: Some(if self.overcharge_timer > 0.0 {
                format!(
                    "OVERCHARGE active: {:.1}s — stun hunter drones!",
                    self.overcharge_timer
                )
            } else {
                "Collect all energy cores and use Overcharge nodes to turn the tables.".to_string()
            }),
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
    fn maze_loads_with_cores_and_four_hunters() {
        let g = MazeChaseGame::new(&GameConfig::default(), 1);
        assert!(g.remaining_cores() > 60);
        assert_eq!(g.hunters.len(), 4);
    }

    #[test]
    fn all_four_maps_have_same_dimensions() {
        for map in MAPS {
            assert_eq!(map.len(), ROWS);
            for row in map {
                assert_eq!(row.len(), COLS);
            }
        }
    }
}
