use playground_core::{
    ACHIEVEMENTS, Difficulty, GAME_CATALOG, PlatformProfile, Rng, ScoreBound, TranspositionTable,
    find_game,
};

#[test]
fn catalog_has_28_unique_games() {
    assert_eq!(GAME_CATALOG.len(), 28);
    let mut ids = std::collections::HashSet::new();
    for g in GAME_CATALOG {
        assert!(ids.insert(g.id), "duplicate id {}", g.id);
        assert!(find_game(g.id).is_some());
    }
}

#[test]
fn rng_is_deterministic_per_seed() {
    let mut a = Rng::from_seed(123456);
    let mut b = Rng::from_seed(123456);
    for _ in 0..20 {
        assert_eq!(a.next_u64(), b.next_u64());
    }
}

#[test]
fn stats_persistence_and_achievements() {
    let mut p = PlatformProfile::default();
    p.record_match_result(
        "snake",
        false,
        false,
        Difficulty::Normal,
        Some(true),
        Some(250),
        None,
        100,
    );
    p.record_match_result(
        "chess",
        true,
        false,
        Difficulty::Expert,
        Some(true),
        None,
        None,
        200,
    );
    p.toggle_favorite("snake", 201);
    p.toggle_favorite("chess", 202);
    p.toggle_favorite("sudoku", 203);

    assert!(p.unlocked_achievements.contains_key("first_play"));
    assert!(p.unlocked_achievements.contains_key("snake_200"));
    assert!(p.unlocked_achievements.contains_key("chess_win"));
    assert!(p.unlocked_achievements.contains_key("expert_beaten"));
    assert!(p.unlocked_achievements.contains_key("curator"));
    assert_eq!(ACHIEVEMENTS.len(), 24);

    let json = p.to_json();
    let restored = PlatformProfile::from_json(&json);
    assert_eq!(restored.total_games_played(), 2);
    assert_eq!(restored.favorites.len(), 3);
}

#[test]
fn transposition_table_stores_and_probes() {
    let mut tt: TranspositionTable<u8> = TranspositionTable::with_power_of_two(10);
    tt.store(0xabc123, 5, 42, ScoreBound::Exact, Some(3));
    let hit = tt.probe(0xabc123).unwrap();
    assert_eq!(hit.depth, 5);
    assert_eq!(hit.score, 42);
    assert_eq!(hit.best_move, Some(3));
    assert!(tt.probe(0xdeadbeef).is_none());
}
