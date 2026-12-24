//! Local progression, statistics, preferences, and 24 gameplay achievement milestones.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::game::Difficulty;

pub const STORAGE_PROFILE_KEY: &str = "playground.profile.v1";
pub const STORAGE_SAVE_PREFIX: &str = "playground.save.";
pub const MAX_RECENT_GAMES: usize = 12;

pub fn save_storage_key(game_id: &str) -> String {
    format!("{STORAGE_SAVE_PREFIX}{game_id}")
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserSettings {
    pub sound_enabled: bool,
    pub reduced_motion: bool,
    pub colorblind_assist: bool,
    pub light_theme: bool,
    pub show_fps: bool,
    pub chess_low_resource: bool,
}

impl Default for UserSettings {
    fn default() -> Self {
        Self {
            sound_enabled: true,
            reduced_motion: false,
            colorblind_assist: false,
            light_theme: false,
            show_fps: false,
            chess_low_resource: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GameStats {
    pub games_played: u32,
    pub total_playtime_secs: f64,
    pub high_score: Option<i64>,
    pub best_time_ms: Option<u64>,
    pub wins_vs_ai: [u32; 4],
    pub losses_vs_ai: [u32; 4],
    pub draws_vs_ai: [u32; 4],
    pub wins_solo: u32,
    pub local_2p_matches: u32,
    pub preferred_difficulty: Difficulty,
    pub custom_records: BTreeMap<String, String>,
}

impl Default for GameStats {
    fn default() -> Self {
        Self {
            games_played: 0,
            total_playtime_secs: 0.0,
            high_score: None,
            best_time_ms: None,
            wins_vs_ai: [0; 4],
            losses_vs_ai: [0; 4],
            draws_vs_ai: [0; 4],
            wins_solo: 0,
            local_2p_matches: 0,
            preferred_difficulty: Difficulty::Normal,
            custom_records: BTreeMap::new(),
        }
    }
}

impl GameStats {
    pub fn total_ai_wins(&self) -> u32 {
        self.wins_vs_ai.iter().sum()
    }
    pub fn total_ai_losses(&self) -> u32 {
        self.losses_vs_ai.iter().sum()
    }
    pub fn total_ai_draws(&self) -> u32 {
        self.draws_vs_ai.iter().sum()
    }
}

#[derive(Debug, Clone, Copy)]
pub struct AchievementDef {
    pub id: &'static str,
    pub title: &'static str,
    pub description: &'static str,
    pub category: &'static str,
}

pub const ACHIEVEMENTS: &[AchievementDef] = &[
    AchievementDef {
        id: "first_play",
        title: "First Quarter",
        description: "Play your first game on Playground.",
        category: "General",
    },
    AchievementDef {
        id: "explorer_5",
        title: "Arcade Sampler",
        description: "Try 5 different games.",
        category: "General",
    },
    AchievementDef {
        id: "explorer_15",
        title: "Seasoned Regular",
        description: "Try 15 different games.",
        category: "General",
    },
    AchievementDef {
        id: "explorer_all",
        title: "Completionist",
        description: "Play all 28 games in the catalog.",
        category: "General",
    },
    AchievementDef {
        id: "curator",
        title: "Cabinet Curator",
        description: "Favorite 3 games.",
        category: "General",
    },
    AchievementDef {
        id: "marathon_30m",
        title: "Deep Focus",
        description: "Accumulate 30 minutes of total playtime.",
        category: "General",
    },
    AchievementDef {
        id: "snake_200",
        title: "Long Circuit",
        description: "Score 200+ in Snake.",
        category: "Arcade",
    },
    AchievementDef {
        id: "minesweeper_clear",
        title: "Clear Field",
        description: "Win a game of Minesweeper.",
        category: "Arcade",
    },
    AchievementDef {
        id: "maze_1500",
        title: "Ghost Outrun",
        description: "Score 1,500+ in Maze Chase.",
        category: "Arcade",
    },
    AchievementDef {
        id: "breaker_1000",
        title: "Bricklayer",
        description: "Score 1,000+ in Brick Breaker.",
        category: "Arcade",
    },
    AchievementDef {
        id: "blocks_1000",
        title: "Line Stacker",
        description: "Score 1,000+ in Falling Blocks.",
        category: "Arcade",
    },
    AchievementDef {
        id: "paddle_win",
        title: "Rally Winner",
        description: "Beat the AI in Paddle Duel.",
        category: "Arcade",
    },
    AchievementDef {
        id: "asteroid_1000",
        title: "Belt Survivor",
        description: "Score 1,000+ in Asteroid Survival.",
        category: "Arcade",
    },
    AchievementDef {
        id: "alien_1000",
        title: "Wave Breaker",
        description: "Score 1,000+ in Alien Defense.",
        category: "Arcade",
    },
    AchievementDef {
        id: "runner_500",
        title: "Distance Runner",
        description: "Score 500+ in Obstacle Runner.",
        category: "Arcade",
    },
    AchievementDef {
        id: "chess_win",
        title: "Stockfish Slayer",
        description: "Defeat Stockfish in a game of Chess.",
        category: "Board",
    },
    AchievementDef {
        id: "expert_beaten",
        title: "Grandmaster Mind",
        description: "Defeat any board game AI on Expert difficulty.",
        category: "Board",
    },
    AchievementDef {
        id: "board_tactician",
        title: "Table Tactician",
        description: "Win 5 matches against board game AIs.",
        category: "Board",
    },
    AchievementDef {
        id: "sudoku_solved",
        title: "Logic Verified",
        description: "Complete a Sudoku puzzle.",
        category: "Puzzle",
    },
    AchievementDef {
        id: "merge_2048",
        title: "Binary Peak",
        description: "Reach 2048 or higher score in Number Merge.",
        category: "Puzzle",
    },
    AchievementDef {
        id: "solitaire_win",
        title: "Ace to King",
        description: "Win a game of Klondike Solitaire.",
        category: "Puzzle",
    },
    AchievementDef {
        id: "reflex_sub250",
        title: "Hair Trigger",
        description: "Average under 250 ms in Reaction Test.",
        category: "Puzzle",
    },
    AchievementDef {
        id: "typing_60",
        title: "Touch Typist",
        description: "Hit 60+ WPM in Typing Challenge.",
        category: "Puzzle",
    },
    AchievementDef {
        id: "original_pioneer",
        title: "Lab Pioneer",
        description: "Complete or score in all 4 original games.",
        category: "Original",
    },
];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlatformProfile {
    pub schema_version: u32,
    pub per_game: BTreeMap<String, GameStats>,
    pub favorites: BTreeSet<String>,
    pub recent_games: Vec<(String, u64)>,
    pub unlocked_achievements: BTreeMap<String, u64>,
    pub settings: UserSettings,
}

impl Default for PlatformProfile {
    fn default() -> Self {
        Self {
            schema_version: 1,
            per_game: BTreeMap::new(),
            favorites: BTreeSet::new(),
            recent_games: Vec::new(),
            unlocked_achievements: BTreeMap::new(),
            settings: UserSettings::default(),
        }
    }
}

impl PlatformProfile {
    pub fn from_json(raw: &str) -> Self {
        serde_json::from_str::<Self>(raw).unwrap_or_default()
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string(self).unwrap_or_else(|_| "{}".to_string())
    }

    pub fn toggle_favorite(&mut self, game_id: &str, now_secs: u64) -> Vec<String> {
        if !self.favorites.remove(game_id) {
            self.favorites.insert(game_id.to_string());
        }
        self.evaluate_achievements(now_secs)
    }

    pub fn record_open(&mut self, game_id: &str, now_secs: u64) {
        self.recent_games.retain(|(id, _)| id != game_id);
        self.recent_games.insert(0, (game_id.to_string(), now_secs));
        self.recent_games.truncate(MAX_RECENT_GAMES);
    }

    pub fn add_playtime(&mut self, game_id: &str, seconds: f64, now_secs: u64) -> Vec<String> {
        if seconds > 0.0 && seconds.is_finite() {
            let entry = self.per_game.entry(game_id.to_string()).or_default();
            entry.total_playtime_secs += seconds.min(3600.0);
        }
        self.evaluate_achievements(now_secs)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn record_match_result(
        &mut self,
        game_id: &str,
        vs_ai: bool,
        local_2p: bool,
        difficulty: Difficulty,
        won: Option<bool>, // Some(true)=Win, Some(false)=Loss, None=Draw
        score: Option<i64>,
        time_ms: Option<u64>,
        now_secs: u64,
    ) -> Vec<String> {
        let entry = self.per_game.entry(game_id.to_string()).or_default();
        entry.games_played += 1;
        entry.preferred_difficulty = difficulty;
        if local_2p {
            entry.local_2p_matches += 1;
        } else if vs_ai {
            let idx = difficulty.index();
            match won {
                Some(true) => entry.wins_vs_ai[idx] += 1,
                Some(false) => entry.losses_vs_ai[idx] += 1,
                None => entry.draws_vs_ai[idx] += 1,
            }
        } else if won == Some(true) {
            entry.wins_solo += 1;
        }
        if let Some(s) = score {
            entry.high_score = Some(entry.high_score.map_or(s, |prev| prev.max(s)));
        }
        if won == Some(true)
            && let Some(t) = time_ms
            && t > 0
        {
            entry.best_time_ms = Some(entry.best_time_ms.map_or(t, |prev| prev.min(t)));
        }
        self.record_open(game_id, now_secs);
        self.evaluate_achievements(now_secs)
    }

    pub fn record_play_started(&mut self, game_id: &str, now_secs: u64) -> Vec<String> {
        self.per_game.entry(game_id.to_string()).or_default();
        self.record_open(game_id, now_secs);
        self.evaluate_achievements(now_secs)
    }

    pub fn reset_statistics(&mut self) {
        self.per_game.clear();
        self.recent_games.clear();
        self.unlocked_achievements.clear();
    }

    pub fn total_games_played(&self) -> u32 {
        self.per_game.values().map(|g| g.games_played).sum()
    }

    pub fn total_playtime_secs(&self) -> f64 {
        self.per_game.values().map(|g| g.total_playtime_secs).sum()
    }

    pub fn evaluate_achievements(&mut self, now_secs: u64) -> Vec<String> {
        let mut newly_unlocked = Vec::new();
        let mut unlock = |id: &str, cond: bool, map: &mut BTreeMap<String, u64>| {
            if cond && !map.contains_key(id) {
                map.insert(id.to_string(), now_secs);
                newly_unlocked.push(id.to_string());
            }
        };

        let distinct_tried = self.per_game.len();
        let total_played: u32 = self.per_game.values().map(|g| g.games_played).sum();
        let total_secs: f64 = self.per_game.values().map(|g| g.total_playtime_secs).sum();
        let total_ai_wins: u32 = self.per_game.values().map(|g| g.total_ai_wins()).sum();
        let any_expert_win = self.per_game.values().any(|g| g.wins_vs_ai[3] > 0);
        let hs = |id: &str| {
            self.per_game
                .get(id)
                .and_then(|g| g.high_score)
                .unwrap_or(0)
        };
        let won_any = |id: &str| {
            self.per_game
                .get(id)
                .is_some_and(|g| g.wins_solo > 0 || g.total_ai_wins() > 0)
        };
        let bt = |id: &str| self.per_game.get(id).and_then(|g| g.best_time_ms);
        let played_or_won = |id: &str| {
            self.per_game
                .get(id)
                .is_some_and(|g| g.games_played > 0 || g.high_score.unwrap_or(0) > 0)
        };

        let map = &mut self.unlocked_achievements;
        unlock("first_play", total_played >= 1 || distinct_tried >= 1, map);
        unlock("explorer_5", distinct_tried >= 5, map);
        unlock("explorer_15", distinct_tried >= 15, map);
        unlock("explorer_all", distinct_tried >= 28, map);
        unlock("curator", self.favorites.len() >= 3, map);
        unlock("marathon_30m", total_secs >= 1800.0, map);

        unlock("snake_200", hs("snake") >= 200, map);
        unlock("minesweeper_clear", won_any("minesweeper"), map);
        unlock("maze_1500", hs("maze-chase") >= 1500, map);
        unlock("breaker_1000", hs("brick-breaker") >= 1000, map);
        unlock("blocks_1000", hs("falling-blocks") >= 1000, map);
        unlock("paddle_win", won_any("paddle-duel"), map);
        unlock("asteroid_1000", hs("asteroid-survival") >= 1000, map);
        unlock("alien_1000", hs("alien-defense") >= 1000, map);
        unlock("runner_500", hs("obstacle-runner") >= 500, map);

        unlock(
            "chess_win",
            self.per_game
                .get("chess")
                .is_some_and(|g| g.total_ai_wins() > 0),
            map,
        );
        unlock("expert_beaten", any_expert_win, map);
        unlock("board_tactician", total_ai_wins >= 5, map);

        unlock("sudoku_solved", won_any("sudoku"), map);
        unlock("merge_2048", hs("number-merge") >= 2048, map);
        unlock("solitaire_win", won_any("solitaire"), map);
        unlock(
            "reflex_sub250",
            bt("reaction-test").is_some_and(|ms| ms > 0 && ms < 250),
            map,
        );
        unlock("typing_60", hs("typing-challenge") >= 60, map);
        unlock(
            "original_pioneer",
            played_or_won("gravity-shift")
                && played_or_won("circuit-break")
                && played_or_won("orbital-rush")
                && played_or_won("prism-pulse"),
            map,
        );

        newly_unlocked
    }
}
