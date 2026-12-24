//! Board & strategy game library (8 complete games including shakmaty Chess).

pub mod checkers;
pub mod chess;
pub mod dots_and_boxes;
pub mod fleet_battle;
pub mod four_in_a_row;
pub mod mancala;
pub mod reversi;
pub mod tic_tac_toe;

use playground_core::{Difficulty, GameConfig, GameEngine};

pub fn create_game(id: &str, config: &GameConfig, seed: u64) -> Option<Box<dyn GameEngine>> {
    match id {
        "checkers" => Some(Box::new(checkers::CheckersGame::new(config, seed))),
        "four-in-a-row" => Some(Box::new(four_in_a_row::FourInARowGame::new(config, seed))),
        "tic-tac-toe" => Some(Box::new(tic_tac_toe::TicTacToeGame::new(config, seed))),
        "reversi" => Some(Box::new(reversi::ReversiGame::new(config, seed))),
        "fleet-battle" => Some(Box::new(fleet_battle::FleetBattleGame::new(config, seed))),
        "dots-and-boxes" => Some(Box::new(dots_and_boxes::DotsAndBoxesGame::new(
            config, seed,
        ))),
        "mancala" => Some(Box::new(mancala::MancalaGame::new(config, seed))),
        _ => None, // Chess mounts dedicated flagship ChessStage component with Stockfish 19 UCI
    }
}

pub fn compute_ai_move_json(
    game_id: &str,
    state_json: &str,
    difficulty: Difficulty,
    seed: u64,
) -> String {
    match game_id {
        "tic-tac-toe" => tic_tac_toe::compute_best_move(state_json, difficulty, seed),
        "four-in-a-row" => four_in_a_row::compute_best_move(state_json, difficulty, seed),
        "checkers" => checkers::compute_best_move(state_json, difficulty, seed),
        "reversi" => reversi::compute_best_move(state_json, difficulty, seed),
        "fleet-battle" => fleet_battle::compute_best_shot(state_json, difficulty, seed),
        "dots-and-boxes" => dots_and_boxes::compute_best_move(state_json, difficulty, seed),
        "mancala" => mancala::compute_best_move(state_json, difficulty, seed),
        _ => serde_json::json!({ "error": format!("No worker AI for {game_id}") }).to_string(),
    }
}
