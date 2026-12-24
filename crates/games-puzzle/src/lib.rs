//! Puzzle & casual game library (7 complete games).

pub mod memory_match;
pub mod number_merge;
pub mod reaction_test;
pub mod sliding_puzzle;
pub mod solitaire;
pub mod sudoku;
pub mod typing_challenge;

use playground_core::{GameConfig, GameEngine};

pub fn create_game(id: &str, config: &GameConfig, seed: u64) -> Option<Box<dyn GameEngine>> {
    match id {
        "sudoku" => Some(Box::new(sudoku::SudokuGame::new(config, seed))),
        "number-merge" => Some(Box::new(number_merge::NumberMergeGame::new(config, seed))),
        "memory-match" => Some(Box::new(memory_match::MemoryMatchGame::new(config, seed))),
        "sliding-puzzle" => Some(Box::new(sliding_puzzle::SlidingPuzzleGame::new(
            config, seed,
        ))),
        "solitaire" => Some(Box::new(solitaire::SolitaireGame::new(config, seed))),
        "reaction-test" => Some(Box::new(reaction_test::ReactionTestGame::new(config, seed))),
        _ => None, // typing-challenge mounts dedicated DOM component TypingStage
    }
}
