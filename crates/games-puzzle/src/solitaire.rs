//! Klondike Solitaire — Draw 1 & Draw 3 modes, alternating-color descending tableau,
//! Ace-to-King suit foundations, undo history, Replay Deal, smart auto-move, Auto-Finish,
//! and save/resume.

use serde::{Deserialize, Serialize};

use playground_core::{
    Difficulty, DrawCmd, GameCommand, GameConfig, GameEngine, GameStatus, HudMetric, HudSnapshot,
    InputFrame, Rng, SceneFrame, SoundCue, TextAlign, TickOutcome, UiActionButton,
};

const WIDTH: f64 = 680.0;
const HEIGHT: f64 = 520.0;
const CARD_W: f64 = 78.0;
const CARD_H: f64 = 108.0;
const GAP: f64 = 14.0;
const LEFT_X: f64 = 24.0;
const TOP_Y: f64 = 18.0;
const TAB_Y: f64 = 148.0;
const FAN_DOWN: f64 = 12.0;
const FAN_UP: f64 = 23.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
struct Card {
    rank: u8, // 1..=13
    suit: u8, // 0=Spades(B), 1=Hearts(R), 2=Diamonds(R), 3=Clubs(B)
    face_up: bool,
}

impl Card {
    fn is_red(self) -> bool {
        self.suit == 1 || self.suit == 2
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
enum Selection {
    Waste,
    Tableau { col: usize, start: usize },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct SolitaireState {
    stock: Vec<Card>,
    waste: Vec<Card>,
    foundations: [Vec<Card>; 4],
    tableau: [Vec<Card>; 7],
    draw_count: usize,
    moves: u32,
    score: i64,
    elapsed: f64,
    deal_seed: u64,
}

pub struct SolitaireGame {
    state: SolitaireState,
    history: Vec<SolitaireState>,
    selected: Option<Selection>,
    status: GameStatus,
}

impl SolitaireGame {
    pub fn new(config: &GameConfig, seed: u64) -> Self {
        let draw_count = match config.difficulty {
            Difficulty::Hard | Difficulty::Expert => 3,
            _ => 1,
        };
        let mut g = Self {
            state: SolitaireState {
                stock: Vec::new(),
                waste: Vec::new(),
                foundations: std::array::from_fn(|_| Vec::new()),
                tableau: std::array::from_fn(|_| Vec::new()),
                draw_count,
                moves: 0,
                score: 0,
                elapsed: 0.0,
                deal_seed: seed,
            },
            history: Vec::new(),
            selected: None,
            status: GameStatus::Playing,
        };
        g.deal(seed, draw_count);
        g
    }

    fn deal(&mut self, seed: u64, draw_count: usize) {
        let mut rng = Rng::from_seed(seed);
        let mut deck = Vec::with_capacity(52);
        for suit in 0..4u8 {
            for rank in 1..=13u8 {
                deck.push(Card {
                    rank,
                    suit,
                    face_up: false,
                });
            }
        }
        rng.shuffle(&mut deck);
        let mut tableau: [Vec<Card>; 7] = std::array::from_fn(|_| Vec::new());
        for (col, pile) in tableau.iter_mut().enumerate() {
            for row in 0..=col {
                let mut c = deck.pop().unwrap();
                c.face_up = row == col;
                pile.push(c);
            }
        }
        self.state = SolitaireState {
            stock: deck,
            waste: Vec::new(),
            foundations: std::array::from_fn(|_| Vec::new()),
            tableau,
            draw_count,
            moves: 0,
            score: 0,
            elapsed: 0.0,
            deal_seed: seed,
        };
        self.history.clear();
        self.selected = None;
        self.status = GameStatus::Playing;
    }

    fn push_history(&mut self) {
        self.history.push(self.state.clone());
        if self.history.len() > 60 {
            self.history.remove(0);
        }
    }

    fn can_go_foundation(&self, c: Card, f_idx: usize) -> bool {
        match self.state.foundations[f_idx].last() {
            None => c.rank == 1 && c.suit as usize == f_idx,
            Some(top) => top.suit == c.suit && c.rank == top.rank + 1,
        }
    }

    fn can_go_tableau(c: Card, dst: &[Card]) -> bool {
        match dst.last() {
            None => c.rank == 13,
            Some(top) => top.face_up && top.is_red() != c.is_red() && c.rank + 1 == top.rank,
        }
    }

    fn reveal_top_if_needed(&mut self, col: usize) {
        if let Some(last) = self.state.tableau[col].last_mut()
            && !last.face_up
        {
            last.face_up = true;
            self.state.score += 10;
        }
    }

    fn draw_stock(&mut self) -> TickOutcome {
        self.push_history();
        self.selected = None;
        if self.state.stock.is_empty() {
            if self.state.waste.is_empty() {
                self.history.pop();
                return TickOutcome::clean();
            }
            while let Some(mut c) = self.state.waste.pop() {
                c.face_up = false;
                self.state.stock.push(c);
            }
            self.state.moves += 1;
            return TickOutcome::dirty().with_sound(SoundCue::Move).with_save();
        }
        let n = self.state.draw_count.min(self.state.stock.len());
        for _ in 0..n {
            let mut c = self.state.stock.pop().unwrap();
            c.face_up = true;
            self.state.waste.push(c);
        }
        self.state.moves += 1;
        TickOutcome::dirty().with_sound(SoundCue::Move).with_save()
    }

    fn try_auto_move(&mut self, sel: Selection) -> bool {
        match sel {
            Selection::Waste => {
                let Some(&c) = self.state.waste.last() else {
                    return false;
                };
                if self.can_go_foundation(c, c.suit as usize) {
                    self.push_history();
                    let c = self.state.waste.pop().unwrap();
                    self.state.foundations[c.suit as usize].push(c);
                    self.state.score += 20;
                    self.state.moves += 1;
                    return true;
                }
                for col in 0..7 {
                    if Self::can_go_tableau(c, &self.state.tableau[col]) {
                        self.push_history();
                        let c = self.state.waste.pop().unwrap();
                        self.state.tableau[col].push(c);
                        self.state.score += 5;
                        self.state.moves += 1;
                        return true;
                    }
                }
            }
            Selection::Tableau { col, start } => {
                let len = self.state.tableau[col].len();
                if start >= len || !self.state.tableau[col][start].face_up {
                    return false;
                }
                if start + 1 == len {
                    let c = self.state.tableau[col][start];
                    if self.can_go_foundation(c, c.suit as usize) {
                        self.push_history();
                        let c = self.state.tableau[col].pop().unwrap();
                        self.state.foundations[c.suit as usize].push(c);
                        self.reveal_top_if_needed(col);
                        self.state.score += 20;
                        self.state.moves += 1;
                        return true;
                    }
                }
                let lead = self.state.tableau[col][start];
                for dst in 0..7 {
                    if dst == col {
                        continue;
                    }
                    // Avoid pointless shuffling of a King from one empty column to another
                    if start == 0 && self.state.tableau[dst].is_empty() && lead.rank == 13 {
                        continue;
                    }
                    if Self::can_go_tableau(lead, &self.state.tableau[dst]) {
                        self.push_history();
                        let slice: Vec<Card> = self.state.tableau[col].drain(start..).collect();
                        self.state.tableau[dst].extend(slice);
                        self.reveal_top_if_needed(col);
                        self.state.score += 5;
                        self.state.moves += 1;
                        return true;
                    }
                }
            }
        }
        false
    }

    fn can_auto_finish(&self) -> bool {
        self.state.stock.is_empty()
            && self.state.waste.is_empty()
            && self
                .state
                .tableau
                .iter()
                .all(|col| col.iter().all(|c| c.face_up))
            && !self.status.is_terminal()
    }

    fn run_auto_finish(&mut self) -> TickOutcome {
        if !self.can_auto_finish() {
            return TickOutcome::clean();
        }
        self.push_history();
        let mut moved = true;
        while moved {
            moved = false;
            for col in 0..7 {
                if let Some(&c) = self.state.tableau[col].last()
                    && self.can_go_foundation(c, c.suit as usize)
                {
                    let c = self.state.tableau[col].pop().unwrap();
                    self.state.foundations[c.suit as usize].push(c);
                    self.state.score += 20;
                    self.state.moves += 1;
                    moved = true;
                }
            }
        }
        let mut out = TickOutcome::dirty().with_sound(SoundCue::Clear);
        self.check_win(&mut out);
        out
    }

    fn check_win(&mut self, out: &mut TickOutcome) {
        if self.state.foundations.iter().all(|f| f.len() == 13) {
            let ms = (self.state.elapsed * 1000.0) as u64;
            self.status = GameStatus::Won {
                summary: format!("All four suits built in {} moves!", self.state.moves),
                score: Some(self.state.score + 500),
                time_ms: Some(ms),
            };
            out.sounds.push(SoundCue::Victory);
        }
    }

    fn col_x(col: usize) -> f64 {
        LEFT_X + col as f64 * (CARD_W + GAP)
    }

    fn card_y_in_col(pile: &[Card], idx: usize) -> f64 {
        let mut y = TOP_Y + (TAB_Y - TOP_Y);
        for c in &pile[..idx] {
            y += if c.face_up { FAN_UP } else { FAN_DOWN };
        }
        y
    }

    fn handle_click(&mut self, px: f64, py: f64) -> TickOutcome {
        if !self.status.is_playing() {
            return TickOutcome::clean();
        }

        // Stock pile
        if px >= Self::col_x(0)
            && px <= Self::col_x(0) + CARD_W
            && (TOP_Y..=TOP_Y + CARD_H).contains(&py)
        {
            return self.draw_stock();
        }

        // Waste pile
        if px >= Self::col_x(1)
            && px <= Self::col_x(1) + CARD_W
            && (TOP_Y..=TOP_Y + CARD_H).contains(&py)
        {
            if self.state.waste.is_empty() {
                return TickOutcome::clean();
            }
            let sel = Selection::Waste;
            if self.try_auto_move(sel) {
                self.selected = None;
                let mut out = TickOutcome::dirty().with_sound(SoundCue::Move).with_save();
                self.check_win(&mut out);
                return out;
            }
            self.selected = if self.selected == Some(sel) {
                None
            } else {
                Some(sel)
            };
            return TickOutcome::dirty();
        }

        // Foundations (cols 3..7)
        for fi in 0..4 {
            let fx = Self::col_x(3 + fi);
            if px >= fx && px <= fx + CARD_W && (TOP_Y..=TOP_Y + CARD_H).contains(&py) {
                if let Some(sel) = self.selected {
                    let moved = match sel {
                        Selection::Waste => {
                            if let Some(&c) = self.state.waste.last()
                                && self.can_go_foundation(c, fi)
                            {
                                self.push_history();
                                let c = self.state.waste.pop().unwrap();
                                self.state.foundations[fi].push(c);
                                true
                            } else {
                                false
                            }
                        }
                        Selection::Tableau { col, start } => {
                            if start + 1 == self.state.tableau[col].len()
                                && self.can_go_foundation(self.state.tableau[col][start], fi)
                            {
                                self.push_history();
                                let c = self.state.tableau[col].pop().unwrap();
                                self.state.foundations[fi].push(c);
                                self.reveal_top_if_needed(col);
                                true
                            } else {
                                false
                            }
                        }
                    };
                    self.selected = None;
                    if moved {
                        self.state.score += 20;
                        self.state.moves += 1;
                        let mut out = TickOutcome::dirty().with_sound(SoundCue::Score).with_save();
                        self.check_win(&mut out);
                        return out;
                    }
                }
                return TickOutcome::dirty();
            }
        }

        // Tableau columns
        for col in 0..7 {
            let cx = Self::col_x(col);
            if px >= cx && px <= cx + CARD_W && py >= TAB_Y {
                // If user has a selection, check if placing onto this column works first
                if let Some(sel) = self.selected {
                    let placed = match sel {
                        Selection::Waste => {
                            if let Some(&c) = self.state.waste.last()
                                && Self::can_go_tableau(c, &self.state.tableau[col])
                            {
                                self.push_history();
                                let c = self.state.waste.pop().unwrap();
                                self.state.tableau[col].push(c);
                                true
                            } else {
                                false
                            }
                        }
                        Selection::Tableau { col: src, start } => {
                            if src != col
                                && Self::can_go_tableau(
                                    self.state.tableau[src][start],
                                    &self.state.tableau[col],
                                )
                            {
                                self.push_history();
                                let slice: Vec<Card> =
                                    self.state.tableau[src].drain(start..).collect();
                                self.state.tableau[col].extend(slice);
                                self.reveal_top_if_needed(src);
                                true
                            } else {
                                false
                            }
                        }
                    };
                    if placed {
                        self.selected = None;
                        self.state.moves += 1;
                        self.state.score += 5;
                        return TickOutcome::dirty().with_sound(SoundCue::Move).with_save();
                    }
                }

                // Otherwise find clicked card top-down
                let pile = &self.state.tableau[col];
                for i in (0..pile.len()).rev() {
                    let cy = Self::card_y_in_col(pile, i);
                    let bottom = if i + 1 == pile.len() {
                        cy + CARD_H
                    } else {
                        Self::card_y_in_col(pile, i + 1)
                    };
                    if py >= cy && py <= bottom && pile[i].face_up {
                        let sel = Selection::Tableau { col, start: i };
                        if self.try_auto_move(sel) {
                            self.selected = None;
                            let mut out =
                                TickOutcome::dirty().with_sound(SoundCue::Move).with_save();
                            self.check_win(&mut out);
                            return out;
                        }
                        self.selected = Some(sel);
                        return TickOutcome::dirty();
                    }
                }
                self.selected = None;
                return TickOutcome::dirty();
            }
        }
        self.selected = None;
        TickOutcome::dirty()
    }
}

impl GameEngine for SolitaireGame {
    fn metadata_id(&self) -> &'static str {
        "solitaire"
    }

    fn is_realtime(&self) -> bool {
        false
    }

    fn tick(&mut self, dt_seconds: f64, input: &InputFrame) -> TickOutcome {
        let mut out = TickOutcome::clean();
        if dt_seconds > 0.0 && self.status.is_playing() && self.state.moves > 0 {
            self.state.elapsed += dt_seconds;
            out.dirty = true;
        }
        if input.key_pressed("u") {
            return self.apply_command(GameCommand::Undo);
        }
        if let Some((px, py, _)) = input.pointer_just_down {
            return self.handle_click(px, py);
        }
        out
    }

    fn apply_command(&mut self, cmd: GameCommand) -> TickOutcome {
        match cmd {
            GameCommand::Restart(seed) => {
                self.deal(seed, self.state.draw_count);
                TickOutcome::dirty()
            }
            GameCommand::Undo => {
                if let Some(prev) = self.history.pop() {
                    self.state = prev;
                    self.selected = None;
                    TickOutcome::dirty().with_sound(SoundCue::Tick)
                } else {
                    TickOutcome::clean()
                }
            }
            GameCommand::SetDifficulty(d) => {
                let dc = match d {
                    Difficulty::Hard | Difficulty::Expert => 3,
                    _ => 1,
                };
                self.deal(self.state.deal_seed, dc);
                TickOutcome::dirty()
            }
            GameCommand::Custom(s) => {
                if s == "replay_deal" {
                    self.deal(self.state.deal_seed, self.state.draw_count);
                } else if s == "auto_finish" {
                    return self.run_auto_finish();
                } else if let Some(v) = s.strip_prefix("variant:") {
                    let dc = if v == "draw3" { 3 } else { 1 };
                    self.deal(self.state.deal_seed, dc);
                }
                TickOutcome::dirty()
            }
            _ => TickOutcome::clean(),
        }
    }

    fn render(&self) -> SceneFrame {
        let mut frame = SceneFrame::new(WIDTH, HEIGHT, "#142621");
        // Subtle table felt band
        frame.round_rect(
            10.0,
            10.0,
            WIDTH - 20.0,
            HEIGHT - 20.0,
            10.0,
            Some("#173028"),
            Some("#2d5044"),
            1.5,
        );

        // Stock
        let sx = Self::col_x(0);
        if self.state.stock.is_empty() {
            frame.round_rect(
                sx,
                TOP_Y,
                CARD_W,
                CARD_H,
                6.0,
                Some("rgba(0,0,0,0.22)"),
                Some("#3e695a"),
                1.5,
            );
            frame.text(
                sx + CARD_W * 0.5,
                TOP_Y + CARD_H * 0.5,
                "↻",
                "#7fb5a3",
                28.0,
                true,
                TextAlign::Center,
            );
        } else {
            frame.commands.push(DrawCmd::CardFace {
                x: sx,
                y: TOP_Y,
                w: CARD_W,
                h: CARD_H,
                rank: 1,
                suit: 0,
                selected: false,
                face_up: false,
            });
            frame.text(
                sx + CARD_W * 0.5,
                TOP_Y + CARD_H + 12.0,
                format!("{}", self.state.stock.len()),
                "#9bc4b6",
                11.0,
                false,
                TextAlign::Center,
            );
        }

        // Waste
        let wx = Self::col_x(1);
        frame.round_rect(
            wx,
            TOP_Y,
            CARD_W,
            CARD_H,
            6.0,
            Some("rgba(0,0,0,0.16)"),
            Some("#32574a"),
            1.2,
        );
        if let Some(&top) = self.state.waste.last() {
            let sel = self.selected == Some(Selection::Waste);
            frame.commands.push(DrawCmd::CardFace {
                x: wx,
                y: TOP_Y,
                w: CARD_W,
                h: CARD_H,
                rank: top.rank,
                suit: top.suit,
                selected: sel,
                face_up: true,
            });
        }

        // Foundations
        let suit_glyphs = ["♠", "♥", "♦", "♣"];
        for (fi, f) in self.state.foundations.iter().enumerate() {
            let fx = Self::col_x(3 + fi);
            frame.round_rect(
                fx,
                TOP_Y,
                CARD_W,
                CARD_H,
                6.0,
                Some("rgba(0,0,0,0.2)"),
                Some("#3e695a"),
                1.4,
            );
            if let Some(&top) = f.last() {
                frame.commands.push(DrawCmd::CardFace {
                    x: fx,
                    y: TOP_Y,
                    w: CARD_W,
                    h: CARD_H,
                    rank: top.rank,
                    suit: top.suit,
                    selected: false,
                    face_up: true,
                });
            } else {
                frame.text(
                    fx + CARD_W * 0.5,
                    TOP_Y + CARD_H * 0.52,
                    suit_glyphs[fi],
                    "rgba(180,220,205,0.45)",
                    26.0,
                    false,
                    TextAlign::Center,
                );
            }
        }

        // Tableau
        for (col, pile) in self.state.tableau.iter().enumerate() {
            let cx = Self::col_x(col);
            frame.round_rect(
                cx,
                TAB_Y,
                CARD_W,
                CARD_H,
                6.0,
                Some("rgba(0,0,0,0.14)"),
                Some("#2f5447"),
                1.0,
            );
            for (i, &c) in pile.iter().enumerate() {
                let cy = Self::card_y_in_col(pile, i);
                let sel = matches!(self.selected, Some(Selection::Tableau { col: sc, start }) if sc == col && i >= start);
                frame.commands.push(DrawCmd::CardFace {
                    x: cx,
                    y: cy,
                    w: CARD_W,
                    h: CARD_H,
                    rank: c.rank,
                    suit: c.suit,
                    selected: sel,
                    face_up: c.face_up,
                });
            }
        }

        let mut actions = vec![UiActionButton {
            id: "replay_deal".into(),
            label: "Replay Deal".into(),
            active: false,
            disabled: false,
        }];
        if self.can_auto_finish() {
            actions.push(UiActionButton {
                id: "auto_finish".into(),
                label: "Auto-Finish".into(),
                active: true,
                disabled: false,
            });
        }

        frame.hud = HudSnapshot {
            metrics: vec![
                HudMetric {
                    label: "Score".into(),
                    value: self.state.score.to_string(),
                    accent: None,
                },
                HudMetric {
                    label: "Moves".into(),
                    value: self.state.moves.to_string(),
                    accent: None,
                },
                HudMetric {
                    label: "Time".into(),
                    value: format!("{:.0}s", self.state.elapsed),
                    accent: None,
                },
            ],
            can_undo: !self.history.is_empty(),
            extra_actions: actions,
            variant_label: Some("Draw".into()),
            variants: vec![
                ("draw1".into(), "Draw 1".into()),
                ("draw3".into(), "Draw 3".into()),
            ],
            active_variant: Some(
                if self.state.draw_count == 3 {
                    "draw3"
                } else {
                    "draw1"
                }
                .into(),
            ),
            status_banner: Some(
                "Tap any card to auto-move or select a stack. Kings fill empty lanes.".into(),
            ),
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
        let Ok(st) = serde_json::from_str::<SolitaireState>(json) else {
            return false;
        };
        self.state = st;
        self.history.clear();
        self.selected = None;
        self.status = GameStatus::Playing;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn solitaire_deals_52_cards() {
        let g = SolitaireGame::new(&GameConfig::default(), 7);
        let tab_count: usize = g.state.tableau.iter().map(|c| c.len()).sum();
        assert_eq!(tab_count, 28);
        assert_eq!(g.state.stock.len(), 24);
    }

    #[test]
    fn draw_stock_and_undo_work() {
        let mut g = SolitaireGame::new(&GameConfig::default(), 9);
        g.draw_stock();
        assert_eq!(g.state.waste.len(), 1);
        g.apply_command(GameCommand::Undo);
        assert_eq!(g.state.waste.len(), 0);
        assert_eq!(g.state.stock.len(), 24);
    }
}
