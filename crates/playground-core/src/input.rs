//! Normalized keyboard, pointer, touch, swipe, and virtual control input frame.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum CardinalDir {
    Up,
    Down,
    Left,
    Right,
}

impl CardinalDir {
    pub fn opposite(self) -> Self {
        match self {
            Self::Up => Self::Down,
            Self::Down => Self::Up,
            Self::Left => Self::Right,
            Self::Right => Self::Left,
        }
    }

    pub fn delta(self) -> (i32, i32) {
        match self {
            Self::Up => (0, -1),
            Self::Down => (0, 1),
            Self::Left => (-1, 0),
            Self::Right => (1, 0),
        }
    }
}

/// Snapshot of user input collected since the previous simulation tick.
/// Pointer coordinates are normalized to the current `SceneFrame`'s logical space.
#[derive(Debug, Clone, Default)]
pub struct InputFrame {
    pub keys_pressed: Vec<String>,
    pub keys_held: Vec<String>,
    pub keys_released: Vec<String>,
    pub pointer_pos: Option<(f64, f64)>,
    /// `(x, y, button)` where button 0 = primary/left/touch, 2 = secondary/right.
    pub pointer_just_down: Option<(f64, f64, u8)>,
    pub pointer_down: bool,
    pub pointer_just_up: Option<(f64, f64)>,
    /// Multi-touch active points in logical canvas coordinates (used by Paddle Duel).
    pub touches: Vec<(f64, f64)>,
    pub swipe: Option<CardinalDir>,
    pub virtual_actions: Vec<String>,
    pub text_input: Vec<char>,
    /// Monotonic high-resolution timestamp from `performance.now()` (milliseconds).
    pub now_ms: f64,
}

impl InputFrame {
    pub fn key_pressed(&self, key: &str) -> bool {
        self.keys_pressed
            .iter()
            .any(|k| k.eq_ignore_ascii_case(key))
    }

    pub fn key_held(&self, key: &str) -> bool {
        self.keys_held.iter().any(|k| k.eq_ignore_ascii_case(key))
    }

    pub fn action_triggered(&self, action: &str) -> bool {
        self.virtual_actions
            .iter()
            .any(|a| a.eq_ignore_ascii_case(action))
    }

    pub fn pressed_dir(&self) -> Option<CardinalDir> {
        if let Some(s) = self.swipe {
            return Some(s);
        }
        if self.key_pressed("ArrowUp") || self.key_pressed("w") || self.action_triggered("up") {
            return Some(CardinalDir::Up);
        }
        if self.key_pressed("ArrowDown") || self.key_pressed("s") || self.action_triggered("down") {
            return Some(CardinalDir::Down);
        }
        if self.key_pressed("ArrowLeft") || self.key_pressed("a") || self.action_triggered("left") {
            return Some(CardinalDir::Left);
        }
        if self.key_pressed("ArrowRight") || self.key_pressed("d") || self.action_triggered("right")
        {
            return Some(CardinalDir::Right);
        }
        None
    }

    pub fn any_input(&self) -> bool {
        !self.keys_pressed.is_empty()
            || !self.keys_released.is_empty()
            || self.pointer_just_down.is_some()
            || self.pointer_just_up.is_some()
            || self.swipe.is_some()
            || !self.virtual_actions.is_empty()
            || !self.text_input.is_empty()
    }
}
