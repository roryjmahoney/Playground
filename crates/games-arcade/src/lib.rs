//! Arcade game library (9 complete real-time & grid-tactical games).

pub mod alien_defense;
pub mod asteroid_survival;
pub mod brick_breaker;
pub mod falling_blocks;
pub mod maze_chase;
pub mod minesweeper;
pub mod obstacle_runner;
pub mod paddle_duel;
pub mod snake;

use playground_core::{GameConfig, GameEngine};

pub fn create_game(id: &str, config: &GameConfig, seed: u64) -> Option<Box<dyn GameEngine>> {
    match id {
        "snake" => Some(Box::new(snake::SnakeGame::new(config, seed))),
        "minesweeper" => Some(Box::new(minesweeper::MinesweeperGame::new(config, seed))),
        "maze-chase" => Some(Box::new(maze_chase::MazeChaseGame::new(config, seed))),
        "brick-breaker" => Some(Box::new(brick_breaker::BrickBreakerGame::new(config, seed))),
        "falling-blocks" => Some(Box::new(falling_blocks::FallingBlocksGame::new(
            config, seed,
        ))),
        "paddle-duel" => Some(Box::new(paddle_duel::PaddleDuelGame::new(config, seed))),
        "asteroid-survival" => Some(Box::new(asteroid_survival::AsteroidSurvivalGame::new(
            config, seed,
        ))),
        "alien-defense" => Some(Box::new(alien_defense::AlienDefenseGame::new(config, seed))),
        "obstacle-runner" => Some(Box::new(obstacle_runner::ObstacleRunnerGame::new(
            config, seed,
        ))),
        _ => None,
    }
}
