//! Dispatches game IDs to their corresponding Rust engine implementation.

use playground_core::{GameConfig, GameEngine};

pub fn create_game(id: &str, config: &GameConfig, seed: u64) -> Option<Box<dyn GameEngine>> {
    games_arcade::create_game(id, config, seed)
        .or_else(|| games_board::create_game(id, config, seed))
        .or_else(|| games_puzzle::create_game(id, config, seed))
        .or_else(|| games_original::create_game(id, config, seed))
}
