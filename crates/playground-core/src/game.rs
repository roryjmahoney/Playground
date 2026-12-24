//! Core `GameEngine` trait, lifecycle states, commands, and configuration types.

use serde::{Deserialize, Serialize};

use crate::input::InputFrame;
use crate::scene::{SceneFrame, SoundCue};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Difficulty {
    Easy = 0,
    Normal = 1,
    Hard = 2,
    Expert = 3,
}

impl Difficulty {
    pub const ALL: [Difficulty; 4] = [Self::Easy, Self::Normal, Self::Hard, Self::Expert];

    pub fn label(self) -> &'static str {
        match self {
            Self::Easy => "Easy",
            Self::Normal => "Normal",
            Self::Hard => "Hard",
            Self::Expert => "Expert",
        }
    }

    pub fn slug(self) -> &'static str {
        match self {
            Self::Easy => "easy",
            Self::Normal => "normal",
            Self::Hard => "hard",
            Self::Expert => "expert",
        }
    }

    pub fn parse_slug(s: &str) -> Self {
        match s.to_ascii_lowercase().as_str() {
            "easy" => Self::Easy,
            "hard" => Self::Hard,
            "expert" => Self::Expert,
            _ => Self::Normal,
        }
    }

    pub fn index(self) -> usize {
        self as usize
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum GameMode {
    Solo,
    VsComputer,
    Local2P,
}

impl GameMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::Solo => "Solo",
            Self::VsComputer => "Vs AI",
            Self::Local2P => "Local 2P",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GameConfig {
    pub mode: GameMode,
    pub difficulty: Difficulty,
    pub colorblind_assist: bool,
    pub reduced_motion: bool,
    pub light_theme: bool,
}

impl Default for GameConfig {
    fn default() -> Self {
        Self {
            mode: GameMode::Solo,
            difficulty: Difficulty::Normal,
            colorblind_assist: false,
            reduced_motion: false,
            light_theme: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum GameStatus {
    Ready,
    Playing,
    Paused,
    Won {
        summary: String,
        score: Option<i64>,
        time_ms: Option<u64>,
    },
    Lost {
        summary: String,
        score: Option<i64>,
    },
    Draw {
        summary: String,
    },
}

impl GameStatus {
    pub fn is_terminal(&self) -> bool {
        matches!(
            self,
            Self::Won { .. } | Self::Lost { .. } | Self::Draw { .. }
        )
    }

    pub fn is_playing(&self) -> bool {
        matches!(self, Self::Playing)
    }
}

#[derive(Debug, Clone)]
pub enum GameCommand {
    Start,
    Pause,
    Resume,
    TogglePause,
    Restart(u64),
    SetDifficulty(Difficulty),
    SetMode(GameMode),
    SetColorblind(bool),
    Undo,
    Hint,
    Custom(String),
}

/// Output returned from each simulation tick so the host knows whether to redraw,
/// play sound effects, persist a save state, or dispatch an off-thread AI turn.
#[derive(Debug, Clone, Default)]
pub struct TickOutcome {
    pub dirty: bool,
    pub sounds: Vec<SoundCue>,
    pub request_save: bool,
    pub toast: Option<String>,
}

impl TickOutcome {
    pub fn clean() -> Self {
        Self::default()
    }

    pub fn dirty() -> Self {
        Self {
            dirty: true,
            ..Self::default()
        }
    }

    pub fn with_sound(mut self, cue: SoundCue) -> Self {
        self.sounds.push(cue);
        self
    }

    pub fn with_save(mut self) -> Self {
        self.request_save = true;
        self
    }
}

pub trait GameEngine {
    fn metadata_id(&self) -> &'static str;

    /// Returns `true` for continuous real-time simulations that need 60fps ticks
    /// while playing; `false` for turn-based/puzzle games that redraw on demand.
    fn is_realtime(&self) -> bool;

    fn tick(&mut self, dt_seconds: f64, input: &InputFrame) -> TickOutcome;

    fn apply_command(&mut self, cmd: GameCommand) -> TickOutcome;

    fn render(&self) -> SceneFrame;

    fn status(&self) -> GameStatus;

    /// Returns `Some(json)` when this game supports off-thread Web Worker AI
    /// and it is currently the computer's turn to move.
    fn pending_ai_state(&self) -> Option<(Difficulty, String)> {
        None
    }

    /// Applies a JSON action produced by the off-thread Web Worker AI.
    fn apply_ai_action(&mut self, _action_json: &str) -> TickOutcome {
        TickOutcome::clean()
    }

    /// Returns a JSON snapshot for localStorage save/resume.
    fn save_state(&self) -> Option<String> {
        None
    }

    /// Restores a previously saved JSON snapshot.
    fn load_state(&mut self, _json: &str) -> bool {
        false
    }

    /// Optional metric key for per-variant best times / high scores.
    fn score_metric_key(&self) -> Option<String> {
        None
    }
}
