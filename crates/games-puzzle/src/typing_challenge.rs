//! Pure Rust Typing Challenge engine (metrics, WPM, accuracy, modes, and corpus).
//! Rendered natively via DOM in `playground-web` for flawless mobile soft-keyboards.

use serde::{Deserialize, Serialize};

use playground_core::Rng;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TypingMode {
    Sprint15,
    Sprint30,
    Sprint60,
    Prose,
    Code,
}

impl TypingMode {
    pub fn slug(self) -> &'static str {
        match self {
            Self::Sprint15 => "15s",
            Self::Sprint30 => "30s",
            Self::Sprint60 => "60s",
            Self::Prose => "prose",
            Self::Code => "code",
        }
    }

    pub fn parse(s: &str) -> Self {
        match s {
            "15s" => Self::Sprint15,
            "60s" => Self::Sprint60,
            "prose" => Self::Prose,
            "code" => Self::Code,
            _ => Self::Sprint30,
        }
    }

    pub fn time_limit_secs(self) -> Option<f64> {
        match self {
            Self::Sprint15 => Some(15.0),
            Self::Sprint30 => Some(30.0),
            Self::Sprint60 => Some(60.0),
            Self::Prose | Self::Code => None,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct TypingCorpus {
    pub prose: Vec<String>,
    pub code: Vec<String>,
    pub sprint_words: Vec<String>,
}

impl Default for TypingCorpus {
    fn default() -> Self {
        Self {
            prose: vec![
                "Good tools disappear beneath your hands. Every crisp click, predictable bounce, and clear visual cue lets players focus entirely on strategy rather than fighting the interface.".into(),
                "Small consistent rhythms beat occasional bursts of effort. Whether you are planning a quiet chess endgame or threading an orbital corridor, calm attention reveals patterns rushed eyes miss.".into(),
            ],
            code: vec![
                "fn fib(n: u32) -> u64 { (0..n).fold((0, 1), |(a, b), _| (b, a + b)).0 }".into(),
                "pub fn clamp_dt(dt: f64) -> f64 { if dt.is_finite() { dt.clamp(0.0, 0.05) } else { 0.0 } }".into(),
            ],
            sprint_words: vec![
                "signal", "vector", "anchor", "bridge", "canvas", "delta", "ember", "filter",
                "harbor", "island", "kernel", "lantern", "marble", "orbit", "prism", "quartz",
                "raster", "slate", "timber", "vertex", "zenith", "arcade", "bishop", "castle",
                "engine", "flight", "garden", "hazard", "impact", "knight", "matrix", "needle",
                "paddle", "radius", "sector", "target", "unlock", "valley", "cipher", "beacon",
            ]
            .into_iter()
            .map(str::to_string)
            .collect(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct TypingMetrics {
    pub net_wpm: u32,
    pub raw_wpm: u32,
    pub accuracy_pct: f64,
    pub errors: usize,
    pub correct: usize,
}

pub fn build_prompt(mode: TypingMode, corpus: &TypingCorpus, seed: u64) -> String {
    let mut rng = Rng::from_seed(seed);
    match mode {
        TypingMode::Prose => rng
            .choose(&corpus.prose)
            .cloned()
            .unwrap_or_else(|| "Precision typing test.".into()),
        TypingMode::Code => rng
            .choose(&corpus.code)
            .cloned()
            .unwrap_or_else(|| "let x = 42;".into()),
        TypingMode::Sprint15 | TypingMode::Sprint30 | TypingMode::Sprint60 => {
            let count = match mode {
                TypingMode::Sprint15 => 35,
                TypingMode::Sprint30 => 65,
                _ => 115,
            };
            let mut words = Vec::with_capacity(count);
            for _ in 0..count {
                if let Some(w) = rng.choose(&corpus.sprint_words) {
                    words.push(w.as_str());
                }
            }
            words.join(" ")
        }
    }
}

pub fn compute_metrics(target: &str, typed: &str, elapsed_secs: f64) -> TypingMetrics {
    let tc: Vec<char> = target.chars().collect();
    let ic: Vec<char> = typed.chars().collect();
    let mut correct = 0usize;
    let mut errors = 0usize;
    for (i, &ch) in ic.iter().enumerate() {
        if i < tc.len() && tc[i] == ch {
            correct += 1;
        } else {
            errors += 1;
        }
    }
    let total = correct + errors;
    let accuracy_pct = if total == 0 {
        100.0
    } else {
        (correct as f64 / total as f64) * 100.0
    };
    let mins = (elapsed_secs / 60.0).max(1.0 / 60.0);
    let raw_wpm = ((total as f64 / 5.0) / mins).round().max(0.0) as u32;
    let net_wpm = ((correct as f64 / 5.0) / mins).round().max(0.0) as u32;
    TypingMetrics {
        net_wpm,
        raw_wpm,
        accuracy_pct,
        errors,
        correct,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn metrics_compute_wpm_and_accuracy() {
        let m = compute_metrics("hello world", "hello worxx", 60.0);
        assert_eq!(m.correct, 9);
        assert_eq!(m.errors, 2);
        assert!(m.accuracy_pct > 80.0 && m.accuracy_pct < 83.0);
        assert!(m.raw_wpm >= m.net_wpm);
    }
}
