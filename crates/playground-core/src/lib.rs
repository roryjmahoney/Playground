//! Core framework traits, deterministic RNG, scene abstraction, AI helpers,
//! statistics/save persistence, and centralized game catalog for Playground.

pub mod ai;
pub mod game;
pub mod input;
pub mod registry;
pub mod rng;
pub mod scene;
pub mod stats;

pub use ai::{AlphaBetaConfig, ScoreBound, TranspositionTable, ZobristTable};
pub use game::{
    Difficulty, GameCommand, GameConfig, GameEngine, GameMode, GameStatus, TickOutcome,
};
pub use input::{CardinalDir, InputFrame};
pub use registry::{
    GAME_CATALOG, GameCategory, GameMetadata, GameModeKind, MobileControlKind, StageLayout,
    find_game, games_in_category,
};
pub use rng::Rng;
pub use scene::{
    ColorStop, DrawCmd, HudMetric, HudSnapshot, SceneFrame, SoundCue, TextAlign, TextBaseline,
    UiActionButton,
};
pub use stats::{
    ACHIEVEMENTS, AchievementDef, GameStats, PlatformProfile, STORAGE_PROFILE_KEY,
    STORAGE_SAVE_PREFIX, UserSettings, save_storage_key,
};
