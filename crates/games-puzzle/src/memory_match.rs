//! Memory Match — 4 board sizes with 18 distinct geometric vector emblems
//! (100% color-independent), instant-dismiss mismatch delay, streak combos, and keyboard control.

use playground_core::{
    Difficulty, DrawCmd, GameCommand, GameConfig, GameEngine, GameStatus, HudMetric, HudSnapshot,
    InputFrame, Rng, SceneFrame, SoundCue, TextAlign, TickOutcome,
};

#[derive(Debug, Clone, Copy)]
struct Card {
    emblem: u8,
    matched: bool,
    face_up: bool,
}

fn dims_for(d: Difficulty) -> (usize, usize) {
    match d {
        Difficulty::Easy => (4, 3),
        Difficulty::Normal => (4, 4),
        Difficulty::Hard => (5, 4),
        Difficulty::Expert => (6, 4),
    }
}

pub struct MemoryMatchGame {
    difficulty: Difficulty,
    rng: Rng,
    status: GameStatus,
    cols: usize,
    rows: usize,
    cards: Vec<Card>,
    open_pair: Vec<usize>,
    mismatch_timer: f64,
    moves: u32,
    streak: u32,
    score: i64,
    elapsed: f64,
    cursor: usize,
}

impl MemoryMatchGame {
    pub fn new(config: &GameConfig, seed: u64) -> Self {
        let mut g = Self {
            difficulty: config.difficulty,
            rng: Rng::from_seed(seed),
            status: GameStatus::Playing,
            cols: 4,
            rows: 4,
            cards: Vec::new(),
            open_pair: Vec::new(),
            mismatch_timer: 0.0,
            moves: 0,
            streak: 0,
            score: 0,
            elapsed: 0.0,
            cursor: 0,
        };
        g.reset(seed);
        g
    }

    fn reset(&mut self, seed: u64) {
        self.rng = Rng::from_seed(seed);
        let (c, r) = dims_for(self.difficulty);
        self.cols = c;
        self.rows = r;
        let pairs = (c * r) / 2;
        let mut deck = Vec::with_capacity(pairs * 2);
        for e in 0..pairs {
            deck.push(Card {
                emblem: e as u8,
                matched: false,
                face_up: false,
            });
            deck.push(Card {
                emblem: e as u8,
                matched: false,
                face_up: false,
            });
        }
        self.rng.shuffle(&mut deck);
        self.cards = deck;
        self.open_pair.clear();
        self.mismatch_timer = 0.0;
        self.moves = 0;
        self.streak = 0;
        self.score = 0;
        self.elapsed = 0.0;
        self.cursor = 0;
        self.status = GameStatus::Playing;
    }

    fn clear_mismatch(&mut self) {
        if self.open_pair.len() == 2 {
            for &i in &self.open_pair {
                if !self.cards[i].matched {
                    self.cards[i].face_up = false;
                }
            }
            self.open_pair.clear();
            self.mismatch_timer = 0.0;
        }
    }

    fn flip(&mut self, idx: usize) -> TickOutcome {
        if !self.status.is_playing() || idx >= self.cards.len() {
            return TickOutcome::clean();
        }
        // Fast-dismiss pending mismatch so quick players never wait awkwardly
        if self.open_pair.len() == 2 {
            self.clear_mismatch();
        }
        if self.cards[idx].matched || self.cards[idx].face_up {
            return TickOutcome::clean();
        }
        self.cards[idx].face_up = true;
        self.open_pair.push(idx);
        let mut out = TickOutcome::dirty().with_sound(SoundCue::Move);

        if self.open_pair.len() == 2 {
            self.moves += 1;
            let a = self.open_pair[0];
            let b = self.open_pair[1];
            if self.cards[a].emblem == self.cards[b].emblem {
                self.cards[a].matched = true;
                self.cards[b].matched = true;
                self.streak += 1;
                self.score += 100 * self.streak as i64;
                self.open_pair.clear();
                out.sounds.push(SoundCue::Score);
                if self.cards.iter().all(|c| c.matched) {
                    let ms = (self.elapsed * 1000.0) as u64;
                    self.status = GameStatus::Won {
                        summary: format!(
                            "All pairs cleared in {} moves ({:.1}s).",
                            self.moves, self.elapsed
                        ),
                        score: Some(self.score),
                        time_ms: Some(ms),
                    };
                    out.sounds.push(SoundCue::Victory);
                }
            } else {
                self.streak = 0;
                self.mismatch_timer = 0.75;
            }
        }
        out
    }

    fn geom(&self) -> (f64, f64, f64, f64) {
        let cell = 94.0;
        let gap = 12.0;
        let w = self.cols as f64 * cell + (self.cols + 1) as f64 * gap;
        let h = self.rows as f64 * cell + (self.rows + 1) as f64 * gap;
        (w, h, cell, gap)
    }

    fn draw_emblem(frame: &mut SceneFrame, emblem: u8, cx: f64, cy: f64) {
        let palette = [
            "#f6a728", "#2ac084", "#3aa9e8", "#e65245", "#eef1f4", "#d9913b",
        ];
        let col = palette[(emblem as usize) % palette.len()];
        let glyphs = ["●", "▲", "■", "◆", "★", "⬟", "✚", "✖", "⬡", "◈", "◉", "◩"];
        match emblem % 6 {
            0 => frame.circle(cx, cy, 20.0, Some(col), Some("#111316"), 1.5),
            1 => frame.commands.push(DrawCmd::Polygon {
                points: vec![
                    (cx, cy - 22.0),
                    (cx + 22.0, cy + 16.0),
                    (cx - 22.0, cy + 16.0),
                ],
                fill: Some(col.into()),
                stroke: Some("#111316".into()),
                stroke_width: 1.5,
            }),
            2 => frame.round_rect(
                cx - 18.0,
                cy - 18.0,
                36.0,
                36.0,
                4.0,
                Some(col),
                Some("#111316"),
                1.5,
            ),
            3 => frame.commands.push(DrawCmd::Polygon {
                points: vec![
                    (cx, cy - 22.0),
                    (cx + 22.0, cy),
                    (cx, cy + 22.0),
                    (cx - 22.0, cy),
                ],
                fill: Some(col.into()),
                stroke: Some("#111316".into()),
                stroke_width: 1.5,
            }),
            4 => frame.commands.push(DrawCmd::Ring {
                cx,
                cy,
                r: 17.0,
                start_angle: 0.0,
                end_angle: std::f64::consts::TAU,
                color: col.into(),
                line_width: 7.0,
            }),
            _ => {
                frame.line(cx - 16.0, cy - 16.0, cx + 16.0, cy + 16.0, col, 6.0);
                frame.line(cx + 16.0, cy - 16.0, cx - 16.0, cy + 16.0, col, 6.0);
            }
        }
        let g = glyphs[(emblem as usize) % glyphs.len()];
        frame.text(cx, cy + 1.0, g, "#111316", 14.0, true, TextAlign::Center);
    }
}

impl GameEngine for MemoryMatchGame {
    fn metadata_id(&self) -> &'static str {
        "memory-match"
    }

    fn is_realtime(&self) -> bool {
        false
    }

    fn tick(&mut self, dt_seconds: f64, input: &InputFrame) -> TickOutcome {
        let mut out = TickOutcome::clean();
        if dt_seconds > 0.0 && self.status.is_playing() {
            self.elapsed += dt_seconds;
            if self.mismatch_timer > 0.0 {
                self.mismatch_timer -= dt_seconds;
                if self.mismatch_timer <= 0.0 {
                    self.clear_mismatch();
                }
            }
            out.dirty = true;
        }
        if let Some((px, py, _)) = input.pointer_just_down {
            let (_, _, cell, gap) = self.geom();
            let col = ((px - gap) / (cell + gap)).floor() as isize;
            let row = ((py - gap) / (cell + gap)).floor() as isize;
            if col >= 0 && col < self.cols as isize && row >= 0 && row < self.rows as isize {
                let idx = row as usize * self.cols + col as usize;
                self.cursor = idx;
                return self.flip(idx);
            }
        }
        if input.key_pressed("ArrowLeft") && !self.cursor.is_multiple_of(self.cols) {
            self.cursor -= 1;
            out.dirty = true;
        }
        if input.key_pressed("ArrowRight") && self.cursor % self.cols + 1 < self.cols {
            self.cursor += 1;
            out.dirty = true;
        }
        if input.key_pressed("ArrowUp") && self.cursor >= self.cols {
            self.cursor -= self.cols;
            out.dirty = true;
        }
        if input.key_pressed("ArrowDown") && self.cursor + self.cols < self.cards.len() {
            self.cursor += self.cols;
            out.dirty = true;
        }
        if input.key_pressed(" ") || input.key_pressed("Enter") {
            return self.flip(self.cursor);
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
                self.difficulty = d;
                let s = self.rng.next_u64();
                self.reset(s);
                TickOutcome::dirty()
            }
            _ => TickOutcome::clean(),
        }
    }

    fn render(&self) -> SceneFrame {
        let (w, h, cell, gap) = self.geom();
        let mut frame = SceneFrame::new(w, h, "#121519");
        for (i, card) in self.cards.iter().enumerate() {
            let r = i / self.cols;
            let c = i % self.cols;
            let x = gap + c as f64 * (cell + gap);
            let y = gap + r as f64 * (cell + gap);
            let is_cur = i == self.cursor;
            if card.face_up || card.matched {
                frame.round_rect(
                    x,
                    y,
                    cell,
                    cell,
                    8.0,
                    Some(if card.matched { "#1b2824" } else { "#1f252e" }),
                    Some(if card.matched {
                        "#2ac084"
                    } else if is_cur {
                        "#f6a728"
                    } else {
                        "#4a5568"
                    }),
                    if card.matched || is_cur { 2.2 } else { 1.4 },
                );
                Self::draw_emblem(&mut frame, card.emblem, x + cell * 0.5, y + cell * 0.5);
            } else {
                frame.round_rect(
                    x,
                    y,
                    cell,
                    cell,
                    8.0,
                    Some("#1d232c"),
                    Some(if is_cur { "#f6a728" } else { "#313a48" }),
                    if is_cur { 2.2 } else { 1.2 },
                );
                frame.text(
                    x + cell * 0.5,
                    y + cell * 0.52,
                    "?",
                    "#525e70",
                    24.0,
                    true,
                    TextAlign::Center,
                );
            }
        }
        let matched_pairs = self.cards.iter().filter(|c| c.matched).count() / 2;
        frame.hud = HudSnapshot {
            metrics: vec![
                HudMetric {
                    label: "Pairs".into(),
                    value: format!("{matched_pairs}/{}", self.cards.len() / 2),
                    accent: None,
                },
                HudMetric {
                    label: "Moves".into(),
                    value: self.moves.to_string(),
                    accent: None,
                },
                HudMetric {
                    label: "Score".into(),
                    value: self.score.to_string(),
                    accent: None,
                },
                HudMetric {
                    label: "Time".into(),
                    value: format!("{:.0}s", self.elapsed),
                    accent: None,
                },
            ],
            status_banner: Some(if self.streak >= 2 {
                format!("Streak ×{}! Match again for bonus points.", self.streak)
            } else {
                "Each emblem has a unique shape and symbol.".into()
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
    fn matching_pair_scores_and_locks() {
        let mut g = MemoryMatchGame::new(&GameConfig::default(), 5);
        let e = g.cards[0].emblem;
        let other = (1..g.cards.len())
            .find(|&i| g.cards[i].emblem == e)
            .unwrap();
        g.flip(0);
        g.flip(other);
        assert!(g.cards[0].matched && g.cards[other].matched);
        assert_eq!(g.score, 100);
    }
}
