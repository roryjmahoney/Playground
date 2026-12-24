//! Complete FIDE Chess engine backed by `shakmaty 0.30.3`.
//! Supports castling, en passant, promotion, check, checkmate, stalemate,
//! threefold repetition, 50-move rule, insufficient material, SAN history,
//! FEN import/export, PGN export, captured material tracking, and scene rendering.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use shakmaty::fen::Fen;
use shakmaty::san::SanPlus;
use shakmaty::uci::UciMove;
use shakmaty::{
    CastlingMode, Chess, Color, EnPassantMode, File, Move, Position, Rank, Role, Square,
};

use playground_core::{DrawCmd, GameMode, HudSnapshot, SceneFrame, TextAlign};

pub const BOARD_SIZE: f64 = 528.0;
pub const BOARD_PAD: f64 = 24.0;
pub const SQ_SIZE: f64 = (BOARD_SIZE - BOARD_PAD * 2.0) / 8.0;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ChessOutcome {
    Ongoing,
    Checkmate(String), // winner color name
    Stalemate,
    ThreefoldRepetition,
    FiftyMoveRule,
    InsufficientMaterial,
    Resigned(String), // winner color name
    Timeout(String),  // winner color name
}

impl ChessOutcome {
    pub fn pgn_result(&self) -> &'static str {
        match self {
            Self::Ongoing => "*",
            Self::Checkmate(w) | Self::Resigned(w) | Self::Timeout(w) => {
                if w == "White" {
                    "1-0"
                } else {
                    "0-1"
                }
            }
            Self::Stalemate
            | Self::ThreefoldRepetition
            | Self::FiftyMoveRule
            | Self::InsufficientMaterial => "1/2-1/2",
        }
    }

    pub fn summary(&self) -> Option<String> {
        match self {
            Self::Ongoing => None,
            Self::Checkmate(w) => Some(format!("Checkmate — {w} wins!")),
            Self::Stalemate => Some("Draw by stalemate.".into()),
            Self::ThreefoldRepetition => Some("Draw by threefold repetition.".into()),
            Self::FiftyMoveRule => Some("Draw by 50-move rule.".into()),
            Self::InsufficientMaterial => Some("Draw by insufficient material.".into()),
            Self::Resigned(w) => Some(format!("Resignation — {w} wins.")),
            Self::Timeout(w) => Some(format!("Flag fall — {w} wins on time.")),
        }
    }
}

#[derive(Debug, Clone)]
pub struct ChessSession {
    pub pos: Chess,
    pub mode: GameMode,
    pub flipped: bool,
    pub selected: Option<Square>,
    pub pending_promo: Option<(Square, Square)>,
    pub last_move: Option<(Square, Square)>,
    pub analysis_arrow: Option<(Square, Square)>,
    pub san_history: Vec<String>,
    pub fen_history: Vec<String>,
    pub rep_counts: HashMap<String, u32>,
    pub outcome: ChessOutcome,
    pub white_ms: Option<i64>,
    pub black_ms: Option<i64>,
    pub increment_ms: i64,
    pub time_control_id: String,
    pub view_ply: Option<usize>, // None = live head; Some(i) = inspecting fen_history[i]
}

impl Default for ChessSession {
    fn default() -> Self {
        Self::new(GameMode::VsComputer)
    }
}

fn repetition_key(pos: &Chess) -> String {
    let fen = Fen::from_position(pos, EnPassantMode::Legal).to_string();
    // First 4 fields define repetition equality (pieces, side, castling, ep)
    fen.split_whitespace().take(4).collect::<Vec<_>>().join(" ")
}

fn sq_to_xy(sq: Square, flipped: bool) -> (f64, f64) {
    let file = sq.file() as usize;
    let rank = sq.rank() as usize;
    let col = if flipped { 7 - file } else { file };
    let row = if flipped { rank } else { 7 - rank };
    (
        BOARD_PAD + col as f64 * SQ_SIZE,
        BOARD_PAD + row as f64 * SQ_SIZE,
    )
}

pub fn xy_to_sq(px: f64, py: f64, flipped: bool) -> Option<Square> {
    let col = ((px - BOARD_PAD) / SQ_SIZE).floor() as isize;
    let row = ((py - BOARD_PAD) / SQ_SIZE).floor() as isize;
    if !(0..8).contains(&col) || !(0..8).contains(&row) {
        return None;
    }
    let file = if flipped { 7 - col } else { col } as u32;
    let rank = if flipped { row } else { 7 - row } as u32;
    Some(Square::from_coords(File::new(file), Rank::new(rank)))
}

impl ChessSession {
    pub fn new(mode: GameMode) -> Self {
        let pos = Chess::default();
        let fen = Fen::from_position(&pos, EnPassantMode::Legal).to_string();
        let mut rep = HashMap::new();
        rep.insert(repetition_key(&pos), 1);
        Self {
            pos,
            mode,
            flipped: false,
            selected: None,
            pending_promo: None,
            last_move: None,
            analysis_arrow: None,
            san_history: Vec::new(),
            fen_history: vec![fen],
            rep_counts: rep,
            outcome: ChessOutcome::Ongoing,
            white_ms: None,
            black_ms: None,
            increment_ms: 0,
            time_control_id: "unlimited".into(),
            view_ply: None,
        }
    }

    pub fn set_time_control(&mut self, id: &str) {
        self.time_control_id = id.to_string();
        let (base, inc) = match id {
            "1+0" => (Some(60_000), 0),
            "3+2" => (Some(180_000), 2_000),
            "5+0" => (Some(300_000), 0),
            "10+0" => (Some(600_000), 0),
            "15+10" => (Some(900_000), 10_000),
            _ => (None, 0),
        };
        self.white_ms = base;
        self.black_ms = base;
        self.increment_ms = inc;
    }

    pub fn current_fen(&self) -> String {
        if let Some(ply) = self.view_ply
            && let Some(f) = self.fen_history.get(ply)
        {
            return f.clone();
        }
        Fen::from_position(&self.pos, EnPassantMode::Legal).to_string()
    }

    pub fn display_pos(&self) -> Chess {
        if let Some(ply) = self.view_ply
            && let Some(f) = self.fen_history.get(ply)
            && let Ok(parsed) = f.parse::<Fen>()
            && let Ok(p) = parsed.into_position::<Chess>(CastlingMode::Standard)
        {
            return p;
        }
        self.pos.clone()
    }

    pub fn load_fen(&mut self, fen_str: &str) -> Result<(), String> {
        let parsed: Fen = fen_str
            .trim()
            .parse()
            .map_err(|e| format!("Invalid FEN syntax: {e}"))?;
        let pos: Chess = parsed
            .into_position(CastlingMode::Standard)
            .map_err(|e| format!("Illegal position: {e}"))?;
        self.pos = pos;
        self.selected = None;
        self.pending_promo = None;
        self.last_move = None;
        self.analysis_arrow = None;
        self.san_history.clear();
        let clean = Fen::from_position(&self.pos, EnPassantMode::Legal).to_string();
        self.fen_history = vec![clean];
        self.rep_counts.clear();
        self.rep_counts.insert(repetition_key(&self.pos), 1);
        self.view_ply = None;
        self.outcome = ChessOutcome::Ongoing;
        self.update_outcome();
        Ok(())
    }

    pub fn legal_targets_from(&self, sq: Square) -> Vec<Square> {
        self.pos
            .legal_moves()
            .into_iter()
            .filter(|m| m.from() == Some(sq))
            .map(|m| m.to())
            .collect()
    }

    pub fn is_human_turn(&self) -> bool {
        if self.outcome != ChessOutcome::Ongoing || self.view_ply.is_some() {
            return false;
        }
        self.mode == GameMode::Local2P || self.pos.turn() == Color::White
    }

    pub fn try_click_square(&mut self, sq: Square) -> Result<bool, String> {
        if !self.is_human_turn() || self.pending_promo.is_some() {
            return Ok(false);
        }
        if let Some(from) = self.selected {
            let matches: Vec<Move> = self
                .pos
                .legal_moves()
                .into_iter()
                .filter(|m| m.from() == Some(from) && m.to() == sq)
                .collect();
            if !matches.is_empty() {
                if matches.len() > 1 && matches.iter().any(|m| m.promotion().is_some()) {
                    self.pending_promo = Some((from, sq));
                    return Ok(true);
                }
                self.apply_move(matches[0]);
                return Ok(true);
            }
        }
        let has_piece = self
            .pos
            .board()
            .piece_at(sq)
            .is_some_and(|p| p.color == self.pos.turn());
        self.selected = if has_piece { Some(sq) } else { None };
        Ok(true)
    }

    pub fn commit_promotion(&mut self, role: Role) -> bool {
        let Some((from, to)) = self.pending_promo.take() else {
            return false;
        };
        let found = self
            .pos
            .legal_moves()
            .into_iter()
            .find(|m| m.from() == Some(from) && m.to() == to && m.promotion() == Some(role));
        if let Some(mv) = found {
            self.apply_move(mv);
            return true;
        }
        false
    }

    pub fn apply_uci(&mut self, uci_str: &str) -> bool {
        if self.outcome != ChessOutcome::Ongoing {
            return false;
        }
        let Ok(uci) = uci_str.trim().parse::<UciMove>() else {
            return false;
        };
        let Ok(mv) = uci.to_move(&self.pos) else {
            return false;
        };
        self.apply_move(mv);
        true
    }

    pub fn set_analysis_arrow_uci(&mut self, uci_opt: Option<&str>) {
        self.analysis_arrow = uci_opt.and_then(|s| {
            let u = s.trim().parse::<UciMove>().ok()?;
            let mv = u.to_move(&self.display_pos()).ok()?;
            Some((mv.from()?, mv.to()))
        });
    }

    pub fn apply_move(&mut self, mv: Move) {
        let mover = self.pos.turn();
        let san = SanPlus::from_move(self.pos.clone(), mv).to_string();
        let from_sq = mv.from().unwrap_or(mv.to());
        let to_sq = mv.to();
        self.pos.play_unchecked(mv);
        if mover == Color::White {
            if let Some(ref mut ms) = self.white_ms {
                *ms += self.increment_ms;
            }
        } else if let Some(ref mut ms) = self.black_ms {
            *ms += self.increment_ms;
        }
        self.san_history.push(san);
        let fen = Fen::from_position(&self.pos, EnPassantMode::Legal).to_string();
        self.fen_history.push(fen);
        let rk = repetition_key(&self.pos);
        *self.rep_counts.entry(rk).or_insert(0) += 1;
        self.last_move = Some((from_sq, to_sq));
        self.selected = None;
        self.pending_promo = None;
        self.analysis_arrow = None;
        self.view_ply = None;
        self.update_outcome();
    }

    pub fn undo(&mut self) -> bool {
        let target_pops = if self.mode == GameMode::VsComputer
            && self.san_history.len() >= 2
            && self.pos.turn() == Color::White
        {
            2
        } else {
            1
        };
        let mut changed = false;
        for _ in 0..target_pops {
            if self.san_history.is_empty() || self.fen_history.len() <= 1 {
                break;
            }
            self.san_history.pop();
            self.fen_history.pop();
            changed = true;
        }
        if !changed {
            return false;
        }
        let latest = self.fen_history.last().cloned().unwrap();
        if let Ok(parsed) = latest.parse::<Fen>()
            && let Ok(pos) = parsed.into_position::<Chess>(CastlingMode::Standard)
        {
            self.pos = pos;
        }
        // Rebuild repetition counts
        self.rep_counts.clear();
        for f in &self.fen_history {
            if let Ok(parsed) = f.parse::<Fen>()
                && let Ok(p) = parsed.into_position::<Chess>(CastlingMode::Standard)
            {
                *self.rep_counts.entry(repetition_key(&p)).or_insert(0) += 1;
            }
        }
        self.selected = None;
        self.pending_promo = None;
        self.last_move = None;
        self.analysis_arrow = None;
        self.view_ply = None;
        self.outcome = ChessOutcome::Ongoing;
        true
    }

    pub fn tick_clock(&mut self, dt_ms: i64) -> bool {
        if self.outcome != ChessOutcome::Ongoing || self.san_history.is_empty() {
            return false;
        }
        match self.pos.turn() {
            Color::White => {
                if let Some(ref mut ms) = self.white_ms {
                    *ms = (*ms - dt_ms).max(0);
                    if *ms == 0 {
                        if self.pos.board().by_color(Color::Black).count() == 1 {
                            self.outcome = ChessOutcome::InsufficientMaterial;
                        } else {
                            self.outcome = ChessOutcome::Timeout("Black".into());
                        }
                    }
                    return true;
                }
            }
            Color::Black => {
                if let Some(ref mut ms) = self.black_ms {
                    *ms = (*ms - dt_ms).max(0);
                    if *ms == 0 {
                        if self.pos.board().by_color(Color::White).count() == 1 {
                            self.outcome = ChessOutcome::InsufficientMaterial;
                        } else {
                            self.outcome = ChessOutcome::Timeout("White".into());
                        }
                    }
                    return true;
                }
            }
        }
        false
    }

    pub fn resign(&mut self) {
        if self.outcome == ChessOutcome::Ongoing {
            let winner = if self.pos.turn() == Color::White {
                "Black"
            } else {
                "White"
            };
            self.outcome = ChessOutcome::Resigned(winner.into());
        }
    }

    fn update_outcome(&mut self) {
        if self.pos.is_checkmate() {
            let winner = if self.pos.turn() == Color::White {
                "Black"
            } else {
                "White"
            };
            self.outcome = ChessOutcome::Checkmate(winner.into());
        } else if self.pos.is_stalemate() {
            self.outcome = ChessOutcome::Stalemate;
        } else if self.pos.is_insufficient_material() {
            self.outcome = ChessOutcome::InsufficientMaterial;
        } else if self.pos.halfmoves() >= 100 {
            self.outcome = ChessOutcome::FiftyMoveRule;
        } else {
            let rk = repetition_key(&self.pos);
            if self.rep_counts.get(&rk).copied().unwrap_or(0) >= 3 {
                self.outcome = ChessOutcome::ThreefoldRepetition;
            }
        }
    }

    pub fn captured_summary(&self) -> (String, String, i32) {
        let mut counts = [[0i32; 5]; 2]; // [White/Black][P,N,B,R,Q]
        let board = self.display_pos().board().clone();
        for sq in Square::ALL {
            if let Some(p) = board.piece_at(sq) {
                let ci = if p.color == Color::White { 0 } else { 1 };
                let ri = match p.role {
                    Role::Pawn => 0,
                    Role::Knight => 1,
                    Role::Bishop => 2,
                    Role::Rook => 3,
                    Role::Queen => 4,
                    Role::King => continue,
                };
                counts[ci][ri] += 1;
            }
        }
        let starts = [8, 2, 2, 2, 1];
        let vals = [1, 3, 3, 5, 9];
        let w_syms = ["♙", "♘", "♗", "♖", "♕"];
        let b_syms = ["♟", "♞", "♝", "♜", "♛"];
        let mut w_cap = String::new();
        let mut b_cap = String::new();
        let mut mat_w = 0;
        let mut mat_b = 0;
        for r in 0..5 {
            mat_w += counts[0][r] * vals[r];
            mat_b += counts[1][r] * vals[r];
            for _ in 0..(starts[r] - counts[1][r]).max(0) {
                w_cap.push_str(b_syms[r]);
            }
            for _ in 0..(starts[r] - counts[0][r]).max(0) {
                b_cap.push_str(w_syms[r]);
            }
        }
        (w_cap, b_cap, mat_w - mat_b)
    }

    pub fn export_pgn(&self) -> String {
        let mut out = String::new();
        out.push_str("[Event \"Playground Chess\"]\n");
        out.push_str("[Site \"https://roryjmahoney.github.io/Playground/\"]\n");
        out.push_str("[White \"Player 1\"]\n");
        out.push_str(&format!(
            "[Black \"{}\"]\n",
            if self.mode == GameMode::Local2P {
                "Player 2"
            } else {
                "Stockfish 19"
            }
        ));
        out.push_str(&format!("[Result \"{}\"]\n\n", self.outcome.pgn_result()));
        for (i, san) in self.san_history.iter().enumerate() {
            if i % 2 == 0 {
                out.push_str(&format!("{}. {san} ", i / 2 + 1));
            } else {
                out.push_str(&format!("{san} "));
            }
        }
        out.push_str(self.outcome.pgn_result());
        out
    }

    pub fn fallback_local_move(&self) -> Option<String> {
        let moves = self.pos.legal_moves();
        let m = moves
            .iter()
            .find(|mv| mv.is_capture())
            .or_else(|| moves.first())?;
        Some(m.to_uci(CastlingMode::Standard).to_string())
    }

    pub fn render_board(&self) -> SceneFrame {
        let mut frame = SceneFrame::new(BOARD_SIZE, BOARD_SIZE, "#14171c");
        let pos = self.display_pos();
        let legal_targets = if self.view_ply.is_none() {
            self.selected
                .map(|sq| self.legal_targets_from(sq))
                .unwrap_or_default()
        } else {
            Vec::new()
        };
        let checked_king = if pos.is_check() {
            pos.board().king_of(pos.turn())
        } else {
            None
        };

        frame.round_rect(
            BOARD_PAD - 3.0,
            BOARD_PAD - 3.0,
            SQ_SIZE * 8.0 + 6.0,
            SQ_SIZE * 8.0 + 6.0,
            4.0,
            Some("#1a1f26"),
            Some("#3c4655"),
            2.0,
        );

        for sq in Square::ALL {
            let (x, y) = sq_to_xy(sq, self.flipped);
            let light = (sq.file() as usize + sq.rank() as usize) % 2 == 1;
            let mut bg = if light { "#dfd9cb" } else { "#5d7362" };
            if self.last_move.is_some_and(|(a, b)| a == sq || b == sq) {
                bg = if light { "#dfd08c" } else { "#7e8a45" };
            }
            if self.selected == Some(sq) {
                bg = "#f6a728";
            }
            if checked_king == Some(sq) {
                bg = "#c9433a";
            }
            frame.fill_rect(x, y, SQ_SIZE, SQ_SIZE, bg);

            if legal_targets.contains(&sq) {
                if pos.board().piece_at(sq).is_some() {
                    frame.circle(
                        x + SQ_SIZE * 0.5,
                        y + SQ_SIZE * 0.5,
                        SQ_SIZE * 0.43,
                        None,
                        Some("rgba(17,19,22,0.48)"),
                        4.0,
                    );
                } else {
                    frame.circle(
                        x + SQ_SIZE * 0.5,
                        y + SQ_SIZE * 0.5,
                        SQ_SIZE * 0.16,
                        Some("rgba(17,19,22,0.34)"),
                        None,
                        0.0,
                    );
                }
            }

            if let Some(p) = pos.board().piece_at(sq) {
                let ch = p.char();
                frame.commands.push(DrawCmd::ChessPiece {
                    x: x + 2.0,
                    y: y + 2.0,
                    size: SQ_SIZE - 4.0,
                    piece: ch,
                    selected: self.selected == Some(sq),
                });
            }
        }

        // File & Rank coordinates
        let files = ['a', 'b', 'c', 'd', 'e', 'f', 'g', 'h'];
        for i in 0..8 {
            let fc = if self.flipped { files[7 - i] } else { files[i] };
            let rc = if self.flipped { i + 1 } else { 8 - i };
            frame.text(
                BOARD_PAD + i as f64 * SQ_SIZE + SQ_SIZE * 0.5,
                BOARD_SIZE - 11.0,
                fc.to_string(),
                "#8b95a5",
                11.0,
                true,
                TextAlign::Center,
            );
            frame.text(
                11.0,
                BOARD_PAD + i as f64 * SQ_SIZE + SQ_SIZE * 0.5,
                rc.to_string(),
                "#8b95a5",
                11.0,
                true,
                TextAlign::Center,
            );
        }

        // Stockfish best-move analysis arrow
        if let Some((from, to)) = self.analysis_arrow {
            let (fx, fy) = sq_to_xy(from, self.flipped);
            let (tx, ty) = sq_to_xy(to, self.flipped);
            let x1 = fx + SQ_SIZE * 0.5;
            let y1 = fy + SQ_SIZE * 0.5;
            let x2 = tx + SQ_SIZE * 0.5;
            let y2 = ty + SQ_SIZE * 0.5;
            frame.line(x1, y1, x2, y2, "rgba(58,169,232,0.85)", 6.0);
            frame.circle(x2, y2, 7.0, Some("rgba(58,169,232,0.9)"), None, 0.0);
        }

        frame.hud = HudSnapshot::default();
        frame
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fools_mate_detects_checkmate_and_exports_pgn() {
        let mut s = ChessSession::new(GameMode::Local2P);
        assert!(s.apply_uci("f2f3"));
        assert!(s.apply_uci("e7e5"));
        assert!(s.apply_uci("g2g4"));
        assert!(s.apply_uci("d8h4"));
        assert!(matches!(s.outcome, ChessOutcome::Checkmate(ref w) if w == "Black"));
        assert!(s.export_pgn().contains("0-1"));
        assert!(s.export_pgn().contains("Qh4#"));
    }

    #[test]
    fn castling_and_en_passant_work() {
        let mut s = ChessSession::new(GameMode::Local2P);
        s.load_fen("r3k2r/8/8/3pP3/8/8/8/R3K2R w KQkq d6 0 1")
            .unwrap();
        assert!(s.apply_uci("e5d6")); // En passant!
        s.load_fen("r3k2r/8/8/8/8/8/8/R3K2R w KQkq - 0 1").unwrap();
        assert!(s.apply_uci("e1g1")); // Kingside castle!
    }

    #[test]
    fn threefold_repetition_is_detected() {
        let mut s = ChessSession::new(GameMode::Local2P);
        for _ in 0..2 {
            assert!(s.apply_uci("g1f3"));
            assert!(s.apply_uci("g8f6"));
            assert!(s.apply_uci("f3g1"));
            assert!(s.apply_uci("f6g8"));
        }
        assert_eq!(s.outcome, ChessOutcome::ThreefoldRepetition);
    }

    #[test]
    fn promotion_triggers_chooser_and_commits() {
        let mut s = ChessSession::new(GameMode::Local2P);
        s.load_fen("7k/P7/8/8/8/8/8/4K3 w - - 0 1").unwrap();
        s.try_click_square(Square::A7).unwrap();
        s.try_click_square(Square::A8).unwrap();
        assert!(s.pending_promo.is_some());
        assert!(s.commit_promotion(Role::Queen));
        assert_eq!(
            s.pos.board().piece_at(Square::A8).unwrap().role,
            Role::Queen
        );
    }
}
