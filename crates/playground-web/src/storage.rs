//! localStorage persistence helpers for profile, statistics, settings, and per-game saves.

use playground_core::{PlatformProfile, STORAGE_PROFILE_KEY, save_storage_key};

fn storage() -> Option<web_sys::Storage> {
    web_sys::window()?.local_storage().ok().flatten()
}

pub fn load_profile() -> PlatformProfile {
    let raw = storage()
        .and_then(|s| s.get_item(STORAGE_PROFILE_KEY).ok().flatten())
        .unwrap_or_default();
    if raw.is_empty() {
        PlatformProfile::default()
    } else {
        PlatformProfile::from_json(&raw)
    }
}

pub fn save_profile(profile: &PlatformProfile) {
    if let Some(s) = storage() {
        let _ = s.set_item(STORAGE_PROFILE_KEY, &profile.to_json());
    }
    apply_document_preferences(profile);
}

pub fn apply_document_preferences(profile: &PlatformProfile) {
    if let Some(el) = web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.document_element())
    {
        if profile.settings.light_theme {
            let _ = el.set_attribute("data-theme", "light");
        } else {
            let _ = el.remove_attribute("data-theme");
        }
        if profile.settings.reduced_motion {
            let _ = el.set_attribute("data-reduced-motion", "true");
        } else {
            let _ = el.remove_attribute("data-reduced-motion");
        }
    }
}

pub fn save_game_snapshot(game_id: &str, json: &str) {
    if let Some(s) = storage() {
        let _ = s.set_item(&save_storage_key(game_id), json);
    }
}

pub fn load_game_snapshot(game_id: &str) -> Option<String> {
    storage()?
        .get_item(&save_storage_key(game_id))
        .ok()
        .flatten()
}

pub fn clear_game_snapshot(game_id: &str) {
    if let Some(s) = storage() {
        let _ = s.remove_item(&save_storage_key(game_id));
    }
}

pub fn has_saved_game(game_id: &str) -> bool {
    load_game_snapshot(game_id).is_some_and(|s| !s.is_empty())
}

pub fn now_unix_secs() -> u64 {
    (js_sys::Date::now() / 1000.0) as u64
}

pub fn now_perf_ms() -> f64 {
    web_sys::window()
        .and_then(|w| w.performance())
        .map(|p| p.now())
        .unwrap_or_else(js_sys::Date::now)
}

pub fn random_seed() -> u64 {
    let a = (js_sys::Math::random() * (u32::MAX as f64)) as u64;
    let b = (js_sys::Date::now() as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    a ^ b ^ 0x51a7_c0de
}

pub fn format_duration(secs: f64) -> String {
    let total = secs.max(0.0) as u64;
    if total < 60 {
        format!("{total}s")
    } else if total < 3600 {
        format!("{}m {}s", total / 60, total % 60)
    } else {
        format!("{}h {}m", total / 3600, (total % 3600) / 60)
    }
}

pub fn format_ms(ms: u64) -> String {
    if ms < 10_000 {
        format!("{ms} ms")
    } else {
        let secs = ms / 1000;
        let mins = secs / 60;
        let rem = secs % 60;
        format!("{mins}:{rem:02}")
    }
}
