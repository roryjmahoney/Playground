//! Number Merge — sliding numerical tile-merging puzzle (3x3, 4x4, 5x5)
//! with undo history, 2048 milestone, Keep Playing endless mode, and save/resume.

use serde::{Deserialize, Serialize};

use playground_core::{
    CardinalDir, GameCommand, GameConfig, GameEngine, GameStatus, HudMetric, HudSnapshot,
    InputFrame, Rng, SceneFrame, SoundCue, TextAlign, TickOutcome, UiActionButton,
};

#[derive(Debug, Clone, Serialize, Deserialize)]
struct MergeSave {
    size: usize,
    cells: Vec<u32>,
    score: i64,
    won_2048: bool,
    endless: bool,
}

pub struct NumberMergeGame {
    size: usize,
    rng: Rng,
    status: GameStatus,
    cells: Vec<u32>,
    score: i64,
    history: Vec<(Vec<u32>, i64)>,
    won_2048: bool,
    endless: bool,
}

impl NumberMergeGame {
    pub fn new(_config: &GameConfig, seed: u64) -> Self {
        let mut g = Self {
            size: 4,
            rng: Rng::from_seed(seed),
            status: GameStatus::Playing,
            cells: Vec::new(),
            score: 0,
            history: Vec::new(),
            won_2048: false,
            endless: false,
        };
        g.reset(seed);
        g
    }

    fn reset(&mut self, seed: u64) {
        self.rng = Rng::from_seed(seed);
        self.cells = vec![0; self.size * self.size];
        self.score = 0;
        self.history.clear();
        self.won_2048 = false;
        self.endless = false;
        self.status = GameStatus::Playing;
        self.spawn_tile();
        self.spawn_tile();
    }

    fn spawn_tile(&mut self) {
        let empties: Vec<usize> = self
            .cells
            .iter()
            .enumerate()
            .filter_map(|(i, &v)| if v == 0 { Some(i) } else { None })
            .collect();
        if let Some(&idx) = self.rng.choose(&empties) {
            self.cells[idx] = if self.rng.gen_bool(0.9) { 2 } else { 4 };
        }
    }

    fn compress_merge(line: &[u32]) -> (Vec<u32>, i64) {
        let nz: Vec<u32> = line.iter().copied().filter(|&v| v > 0).collect();
        let mut out = Vec::with_capacity(line.len());
        let mut gained = 0i64;
        let mut i = 0;
        while i < nz.len() {
            if i + 1 < nz.len() && nz[i] == nz[i + 1] {
                let m = nz[i] * 2;
                out.push(m);
                gained += m as i64;
                i += 2;
            } else {
                out.push(nz[i]);
                i += 1;
            }
        }
        out.resize(line.len(), 0);
        (out, gained)
    }

    fn slide(&mut self, dir: CardinalDir) -> TickOutcome {
        if !self.status.is_playing() {
            return TickOutcome::clean();
        }
        let n = self.size;
        let prev = self.cells.clone();
        let prev_score = self.score;
        let mut gained_total = 0i64;

        for k in 0..n {
            let line: Vec<u32> = (0..n)
                .map(|j| match dir {
                    CardinalDir::Left => self.cells[k * n + j],
                    CardinalDir::Right => self.cells[k * n + (n - 1 - j)],
                    CardinalDir::Up => self.cells[j * n + k],
                    CardinalDir::Down => self.cells[(n - 1 - j) * n + k],
                })
                .collect();
            let (merged, g) = Self::compress_merge(&line);
            gained_total += g;
            for (j, val) in merged.into_iter().enumerate() {
                match dir {
                    CardinalDir::Left => self.cells[k * n + j] = val,
                    CardinalDir::Right => self.cells[k * n + (n - 1 - j)] = val,
                    CardinalDir::Up => self.cells[j * n + k] = val,
                    CardinalDir::Down => self.cells[(n - 1 - j) * n + k] = val,
                }
            }
        }

        if self.cells == prev {
            return TickOutcome::clean();
        }
        self.history.push((prev, prev_score));
        if self.history.len() > 25 {
            self.history.remove(0);
        }
        self.score += gained_total;
        self.spawn_tile();

        let mut out = TickOutcome::dirty().with_save();
        out.sounds.push(if gained_total > 0 {
            SoundCue::Score
        } else {
            SoundCue::Move
        });

        let max_tile = self.cells.iter().copied().max().unwrap_or(0);
        if max_tile >= 2048 && !self.won_2048 && !self.endless {
            self.won_2048 = true;
            self.status = GameStatus::Won {
                summary: "Reached tile 2048! Keep Playing or start a new board.".into(),
                score: Some(self.score),
                time_ms: None,
            };
            out.sounds.push(SoundCue::Victory);
            return out;
        }

        if !self.has_legal_move() {
            self.status = GameStatus::Lost {
                summary: format!("No moves left. Peak tile: {max_tile}."),
                score: Some(self.score),
            };
            out.sounds.push(SoundCue::Defeat);
        }
        out
    }

    fn has_legal_move(&self) -> bool {
        let n = self.size;
        for r in 0..n {
            for c in 0..n {
                let v = self.cells[r * n + c];
                if v == 0 {
                    return true;
                }
                if c + 1 < n && self.cells[r * n + c + 1] == v {
                    return true;
                }
                if r + 1 < n && self.cells[(r + 1) * n + c] == v {
                    return true;
                }
            }
        }
        false
    }

    fn tile_colors(v: u32) -> (&'static str, &'static str) {
        match v {
            0 => ("#1a1f27", "#1a1f27"),
            2 => ("#e9e4d8", "#1a1e24"),
            4 => ("#dfd6c1", "#1a1e24"),
            8 => ("#f2a65a", "#111316"),
            16 => ("#eb8242", "#111316"),
            32 => ("#e65c45", "#ffffff"),
            64 => ("#cc3f35", "#ffffff"),
            128 => ("#f6c453", "#111316"),
            256 => ("#3aa9e8", "#111316"),
            512 => ("#2b89c4", "#ffffff"),
            1024 => ("#2ac084", "#111316"),
            _ => ("#f6a728", "#111316"),
        }
    }
}

impl GameEngine for NumberMergeGame {
    fn metadata_id(&self) -> &'static str {
        "number-merge"
    }

    fn is_realtime(&self) -> bool {
        false
    }

    fn tick(&mut self, _dt_seconds: f64, input: &InputFrame) -> TickOutcome {
        if input.key_pressed("u") {
            return self.apply_command(GameCommand::Undo);
        }
        if let Some(dir) = input.pressed_dir() {
            return self.slide(dir);
        }
        TickOutcome::clean()
    }

    fn apply_command(&mut self, cmd: GameCommand) -> TickOutcome {
        match cmd {
            GameCommand::Restart(seed) => {
                self.reset(seed);
                TickOutcome::dirty()
            }
            GameCommand::Undo => {
                if let Some((prev, sc)) = self.history.pop() {
                    self.cells = prev;
                    self.score = sc;
                    if matches!(self.status, GameStatus::Lost { .. }) {
                        self.status = GameStatus::Playing;
                    }
                    TickOutcome::dirty().with_sound(SoundCue::Tick)
                } else {
                    TickOutcome::clean()
                }
            }
            GameCommand::Custom(s) => {
                if s == "keep_playing" {
                    self.endless = true;
                    self.status = GameStatus::Playing;
                } else if let Some(v) = s.strip_prefix("variant:") {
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
        let frame_w = board_px + pad * 2.0;
        let mut frame = SceneFrame::new(frame_w, frame_w, "#121519");
        frame.round_rect(
            pad,
            pad,
            board_px,
            board_px,
            8.0,
            Some("#13171d"),
            Some("#2f3846"),
            1.5,
        );

        let gap = 10.0;
        let cell = (board_px - gap * (self.size as f64 + 1.0)) / self.size as f64;
        for r in 0..self.size {
            for c in 0..self.size {
                let v = self.cells[r * self.size + c];
                let (bg, fg) = Self::tile_colors(v);
                let x = pad + gap + c as f64 * (cell + gap);
                let y = pad + gap + r as f64 * (cell + gap);
                frame.round_rect(x, y, cell, cell, 6.0, Some(bg), None, 0.0);
                if v > 0 {
                    let fs = if v >= 1024 {
                        cell * 0.28
                    } else if v >= 128 {
                        cell * 0.34
                    } else {
                        cell * 0.42
                    };
                    frame.text(
                        x + cell * 0.5,
                        y + cell * 0.52,
                        v.to_string(),
                        fg,
                        fs,
                        true,
                        TextAlign::Center,
                    );
                }
            }
        }

        let peak = self.cells.iter().copied().max().unwrap_or(0);
        let extra_actions = if self.won_2048 && !self.endless {
            vec![UiActionButton {
                id: "keep_playing".into(),
                label: "Keep Playing".into(),
                active: false,
                disabled: false,
            }]
        } else {
            Vec::new()
        };

        frame.hud = HudSnapshot {
            metrics: vec![
                HudMetric {
                    label: "Score".into(),
                    value: self.score.to_string(),
                    accent: None,
                },
                HudMetric {
                    label: "Peak".into(),
                    value: peak.to_string(),
                    accent: None,
                },
                HudMetric {
                    label: "Undo".into(),
                    value: self.history.len().to_string(),
                    accent: None,
                },
            ],
            can_undo: !self.history.is_empty(),
            extra_actions,
            variant_label: Some("Grid".into()),
            variants: vec![
                ("3".into(), "3×3 Compact".into()),
                ("4".into(), "4×4 Classic".into()),
                ("5".into(), "5×5 Wide".into()),
            ],
            active_variant: Some(self.size.to_string()),
            status_banner: Some(
                "Slide tiles with Arrows / WASD / Swipe. Matching tiles merge once per move."
                    .into(),
            ),
            ..Default::default()
        };
        frame
    }

    fn status(&self) -> GameStatus {
        self.status.clone()
    }

    fn save_state(&self) -> Option<String> {
        serde_json::to_string(&MergeSave {
            size: self.size,
            cells: self.cells.clone(),
            score: self.score,
            won_2048: self.won_2048,
            endless: self.endless,
        })
        .ok()
    }

    fn load_state(&mut self, json: &str) -> bool {
        let Ok(s) = serde_json::from_str::<MergeSave>(json) else {
            return false;
        };
        if s.cells.len() != s.size * s.size {
            return false;
        }
        self.size = s.size;
        self.cells = s.cells;
        self.score = s.score;
        self.won_2048 = s.won_2048;
        self.endless = s.endless;
        self.history.clear();
        self.status = GameStatus::Playing;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compress_merges_once_per_pair() {
        let (out, gained) = NumberMergeGame::compress_merge(&[2, 2, 2, 2]);
        assert_eq!(out, vec![4, 4, 0, 0]);
        assert_eq!(gained, 8);
    }

    #[test]
    fn undo_restores_previous_board() {
        let mut g = NumberMergeGame::new(&GameConfig::default(), 11);
        g.cells = vec![2, 0, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
        let snap = g.cells.clone();
        g.slide(CardinalDir::Left);
        assert_ne!(g.cells, snap);
        g.apply_command(GameCommand::Undo);
        assert_eq!(g.cells, snap);
    }
}
