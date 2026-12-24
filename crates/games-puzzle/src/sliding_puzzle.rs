//! Sliding Puzzle — mathematically parity-verified solvable 3x3 (8), 4x4 (15),
//! and 5x5 (24) boards supporting multi-tile row/column sliding in a single click.

use serde::{Deserialize, Serialize};

use playground_core::{
    CardinalDir, Difficulty, GameCommand, GameConfig, GameEngine, GameStatus, HudMetric,
    HudSnapshot, InputFrame, Rng, SceneFrame, SoundCue, TextAlign, TickOutcome,
};

#[derive(Debug, Clone, Serialize, Deserialize)]
struct SlideSave {
    size: usize,
    tiles: Vec<u8>,
    moves: u32,
    elapsed: f64,
}

fn is_solvable(tiles: &[u8], n: usize) -> bool {
    let mut inv = 0usize;
    for i in 0..tiles.len() {
        if tiles[i] == 0 {
            continue;
        }
        for j in (i + 1)..tiles.len() {
            if tiles[j] != 0 && tiles[i] > tiles[j] {
                inv += 1;
            }
        }
    }
    if n % 2 == 1 {
        inv.is_multiple_of(2)
    } else {
        let blank_idx = tiles.iter().position(|&v| v == 0).unwrap_or(0);
        let blank_row_from_bottom = n - (blank_idx / n);
        (inv + blank_row_from_bottom) % 2 == 1
    }
}

fn is_solved(tiles: &[u8]) -> bool {
    tiles[..tiles.len() - 1]
        .iter()
        .enumerate()
        .all(|(i, &v)| v as usize == i + 1)
        && tiles[tiles.len() - 1] == 0
}

pub struct SlidingPuzzleGame {
    size: usize,
    rng: Rng,
    status: GameStatus,
    tiles: Vec<u8>,
    moves: u32,
    elapsed: f64,
}

impl SlidingPuzzleGame {
    pub fn new(config: &GameConfig, seed: u64) -> Self {
        let size = match config.difficulty {
            Difficulty::Easy => 3,
            Difficulty::Hard | Difficulty::Expert => 5,
            Difficulty::Normal => 4,
        };
        let mut g = Self {
            size,
            rng: Rng::from_seed(seed),
            status: GameStatus::Playing,
            tiles: Vec::new(),
            moves: 0,
            elapsed: 0.0,
        };
        g.reset(seed);
        g
    }

    fn reset(&mut self, seed: u64) {
        self.rng = Rng::from_seed(seed);
        let total = self.size * self.size;
        let mut arr: Vec<u8> = (1..total as u8).collect();
        arr.push(0);
        loop {
            self.rng.shuffle(&mut arr);
            if is_solvable(&arr, self.size) && !is_solved(&arr) {
                break;
            }
        }
        self.tiles = arr;
        self.moves = 0;
        self.elapsed = 0.0;
        self.status = GameStatus::Playing;
    }

    fn slide_clicked(&mut self, r: usize, c: usize) -> TickOutcome {
        if !self.status.is_playing() {
            return TickOutcome::clean();
        }
        let n = self.size;
        let blank = self.tiles.iter().position(|&v| v == 0).unwrap_or(0);
        let br = blank / n;
        let bc = blank % n;
        if (r == br && c == bc) || (r != br && c != bc) {
            return TickOutcome::clean();
        }

        if r == br {
            if c < bc {
                for x in (c..bc).rev() {
                    self.tiles.swap(br * n + x, br * n + x + 1);
                }
            } else {
                for x in bc..c {
                    self.tiles.swap(br * n + x, br * n + x + 1);
                }
            }
        } else if r < br {
            for y in (r..br).rev() {
                self.tiles.swap(y * n + bc, (y + 1) * n + bc);
            }
        } else {
            for y in br..r {
                self.tiles.swap(y * n + bc, (y + 1) * n + bc);
            }
        }
        self.moves += 1;
        let mut out = TickOutcome::dirty().with_sound(SoundCue::Move).with_save();
        if is_solved(&self.tiles) {
            let ms = (self.elapsed * 1000.0) as u64;
            let score = (4000 - self.moves as i64 * 12).max(100);
            self.status = GameStatus::Won {
                summary: format!("Solved in {} moves ({:.1}s).", self.moves, self.elapsed),
                score: Some(score),
                time_ms: Some(ms),
            };
            out.sounds.push(SoundCue::Victory);
        }
        out
    }

    fn slide_dir(&mut self, dir: CardinalDir) -> TickOutcome {
        let n = self.size as i32;
        let blank = self.tiles.iter().position(|&v| v == 0).unwrap_or(0);
        let br = (blank / self.size) as i32;
        let bc = (blank % self.size) as i32;
        // Moving tile "Up" pulls the tile below the blank upward
        let (tr, tc) = match dir {
            CardinalDir::Up => (br + 1, bc),
            CardinalDir::Down => (br - 1, bc),
            CardinalDir::Left => (br, bc + 1),
            CardinalDir::Right => (br, bc - 1),
        };
        if tr >= 0 && tr < n && tc >= 0 && tc < n {
            self.slide_clicked(tr as usize, tc as usize)
        } else {
            TickOutcome::clean()
        }
    }
}

impl GameEngine for SlidingPuzzleGame {
    fn metadata_id(&self) -> &'static str {
        "sliding-puzzle"
    }

    fn is_realtime(&self) -> bool {
        false
    }

    fn tick(&mut self, dt_seconds: f64, input: &InputFrame) -> TickOutcome {
        let mut out = TickOutcome::clean();
        if dt_seconds > 0.0 && self.status.is_playing() && self.moves > 0 {
            self.elapsed += dt_seconds;
            out.dirty = true;
        }
        if let Some((px, py, _)) = input.pointer_just_down {
            let pad = 16.0;
            let gap = 8.0;
            let board_px = 420.0;
            let cell = (board_px - gap * (self.size as f64 + 1.0)) / self.size as f64;
            let c = ((px - pad - gap) / (cell + gap)).floor() as isize;
            let r = ((py - pad - gap) / (cell + gap)).floor() as isize;
            if c >= 0 && c < self.size as isize && r >= 0 && r < self.size as isize {
                return self.slide_clicked(r as usize, c as usize);
            }
        }
        if let Some(d) = input.pressed_dir() {
            return self.slide_dir(d);
        }
        out
    }

    fn apply_command(&mut self, cmd: GameCommand) -> TickOutcome {
        match cmd {
            GameCommand::Restart(seed) => {
                self.reset(seed);
                TickOutcome::dirty()
            }
            GameCommand::SetDifficulty(d) => {
                self.size = match d {
                    Difficulty::Easy => 3,
                    Difficulty::Hard | Difficulty::Expert => 5,
                    Difficulty::Normal => 4,
                };
                let s = self.rng.next_u64();
                self.reset(s);
                TickOutcome::dirty()
            }
            GameCommand::Custom(s) => {
                if let Some(v) = s.strip_prefix("variant:") {
                    self.size = match v {
                        "3" => 3,
                        "5" => 5,
                        _ => 4,
                    };
                    let seed = self.rng.next_u64();
                    self.reset(seed);
                }
                TickOutcome::dirty()
            }
            _ => TickOutcome::clean(),
        }
    }

    fn render(&self) -> SceneFrame {
        let board_px = 420.0;
        let pad = 16.0;
        let total = board_px + pad * 2.0;
        let mut frame = SceneFrame::new(total, total, "#121519");
        frame.round_rect(
            pad,
            pad,
            board_px,
            board_px,
            8.0,
            Some("#13171d"),
            Some("#303846"),
            1.5,
        );
        let gap = 8.0;
        let cell = (board_px - gap * (self.size as f64 + 1.0)) / self.size as f64;
        for (i, &val) in self.tiles.iter().enumerate() {
            let r = i / self.size;
            let c = i % self.size;
            let x = pad + gap + c as f64 * (cell + gap);
            let y = pad + gap + r as f64 * (cell + gap);
            if val == 0 {
                frame.round_rect(x, y, cell, cell, 6.0, Some("#0d1014"), Some("#222832"), 1.0);
            } else {
                let in_place = val as usize == i + 1;
                frame.round_rect(
                    x,
                    y,
                    cell,
                    cell,
                    6.0,
                    Some(if in_place { "#1f3a30" } else { "#222933" }),
                    Some(if in_place { "#2ac084" } else { "#3c4657" }),
                    1.5,
                );
                frame.text(
                    x + cell * 0.5,
                    y + cell * 0.52,
                    val.to_string(),
                    if in_place { "#a8f3d4" } else { "#eef1f4" },
                    cell * 0.36,
                    true,
                    TextAlign::Center,
                );
            }
        }
        frame.hud = HudSnapshot {
            metrics: vec![
                HudMetric {
                    label: "Moves".into(),
                    value: self.moves.to_string(),
                    accent: None,
                },
                HudMetric {
                    label: "Time".into(),
                    value: format!("{:.0}s", self.elapsed),
                    accent: None,
                },
                HudMetric {
                    label: "Board".into(),
                    value: format!("{}×{}", self.size, self.size),
                    accent: None,
                },
            ],
            variant_label: Some("Size".into()),
            variants: vec![
                ("3".into(), "3×3 (8-Puzzle)".into()),
                ("4".into(), "4×4 (15-Puzzle)".into()),
                ("5".into(), "5×5 (24-Puzzle)".into()),
            ],
            active_variant: Some(self.size.to_string()),
            status_banner: Some(
                "Green tiles are in place. Click any tile aligned with the blank space.".into(),
            ),
            ..Default::default()
        };
        frame
    }

    fn status(&self) -> GameStatus {
        self.status.clone()
    }

    fn save_state(&self) -> Option<String> {
        serde_json::to_string(&SlideSave {
            size: self.size,
            tiles: self.tiles.clone(),
            moves: self.moves,
            elapsed: self.elapsed,
        })
        .ok()
    }

    fn load_state(&mut self, json: &str) -> bool {
        let Ok(s) = serde_json::from_str::<SlideSave>(json) else {
            return false;
        };
        if s.tiles.len() != s.size * s.size || !is_solvable(&s.tiles, s.size) {
            return false;
        }
        self.size = s.size;
        self.tiles = s.tiles;
        self.moves = s.moves;
        self.elapsed = s.elapsed;
        self.status = GameStatus::Playing;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generated_boards_are_always_solvable() {
        for size in [3usize, 4, 5] {
            let mut g = SlidingPuzzleGame::new(&GameConfig::default(), 77);
            g.size = size;
            for seed in 1..15 {
                g.reset(seed);
                assert!(is_solvable(&g.tiles, size));
                assert!(!is_solved(&g.tiles));
            }
        }
    }
}
