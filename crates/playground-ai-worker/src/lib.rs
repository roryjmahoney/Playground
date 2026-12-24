//! Standalone Web Worker WASM entry point for off-thread board-game AI.

use playground_core::Difficulty;
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub fn compute_board_move(game_id: &str, state_json: &str, difficulty: &str, seed: f64) -> String {
    let diff = Difficulty::parse_slug(difficulty);
    let seed_u64 = seed.max(1.0) as u64;
    games_board::compute_ai_move_json(game_id, state_json, diff, seed_u64)
}
