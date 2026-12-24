//! Original Playground games (Gravity Shift, Circuit Break, Orbital Rush, PrismPulse).

pub mod circuit_break;
pub mod gravity_shift;
pub mod orbital_rush;
pub mod prism_pulse;

use playground_core::{GameConfig, GameEngine};

pub fn create_game(id: &str, config: &GameConfig, seed: u64) -> Option<Box<dyn GameEngine>> {
    match id {
        "gravity-shift" => Some(Box::new(gravity_shift::GravityShiftGame::new(config, seed))),
        "circuit-break" => Some(Box::new(circuit_break::CircuitBreakGame::new(config, seed))),
        "orbital-rush" => Some(Box::new(orbital_rush::OrbitalRushGame::new(config, seed))),
        "prism-pulse" => Some(Box::new(prism_pulse::PrismPulseGame::new(config, seed))),
        _ => None,
    }
}
