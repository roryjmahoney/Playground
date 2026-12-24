use leptos::prelude::*;
use playground_core::{GameMetadata, GameModeKind, PlatformProfile};

use crate::base_path::{asset_url, route_href};
use crate::router::{Route, navigate};
use crate::storage::{has_saved_game, now_unix_secs, save_profile};

#[component]
pub fn GameCard(
    meta: &'static GameMetadata,
    route_sig: RwSignal<Route>,
    profile_sig: RwSignal<PlatformProfile>,
) -> impl IntoView {
    let id = meta.id;
    let href = route_href(&format!("/game/{id}"));
    let thumb = asset_url(&format!("thumbnails/{id}.svg"));

    let is_fav = Memo::new(move |_| profile_sig.get().favorites.contains(id));
    let stats_line = Memo::new(move |_| {
        let p = profile_sig.get();
        if let Some(gs) = p.per_game.get(id) {
            if let Some(hs) = gs.high_score {
                return format!("Best {hs}");
            }
            if let Some(bt) = gs.best_time_ms {
                if bt < 10_000 {
                    return format!("{bt} ms");
                }
                return format!("{}:{:02}", bt / 60_000, (bt / 1000) % 60);
            }
            if gs.total_ai_wins() > 0 {
                return format!("{} AI W", gs.total_ai_wins());
            }
            if gs.games_played > 0 {
                return format!("{} played", gs.games_played);
            }
        }
        if meta.modes.contains(&GameModeKind::Local2P) {
            "AI / 2P".to_string()
        } else if meta.modes.contains(&GameModeKind::VsComputer) {
            "Vs AI".to_string()
        } else {
            "Solo".to_string()
        }
    });
    let has_save = has_saved_game(id);

    view! {
        <article class="game-card" id={format!("card-{id}")}>
            <a
                class="game-card-thumb-link"
                href={href.clone()}
                on:click=move |ev| {
                    ev.prevent_default();
                    navigate(route_sig, Route::Game(id.to_string()));
                }
                aria-label={format!("Play {}", meta.title)}
            >
                <img
                    class="game-card-thumb"
                    src={thumb}
                    alt={format!("{} gameplay preview", meta.title)}
                    loading="lazy"
                    width="320"
                    height="200"
                />
            </a>
            <div class="game-card-body">
                <div class="game-card-title-row">
                    <a
                        class="game-card-title"
                        href={href}
                        on:click=move |ev| {
                            ev.prevent_default();
                            navigate(route_sig, Route::Game(id.to_string()));
                        }
                    >
                        {meta.title}
                    </a>
                    <button
                        type="button"
                        class=move || if is_fav.get() { "fav-btn active" } else { "fav-btn" }
                        id={format!("fav-{id}")}
                        aria-label={move || {
                            if is_fav.get() {
                                format!("Remove {} from favorites", meta.title)
                            } else {
                                format!("Add {} to favorites", meta.title)
                            }
                        }}
                        aria-pressed=move || is_fav.get().to_string()
                        on:click=move |ev| {
                            ev.stop_propagation();
                            let mut next = profile_sig.get_untracked();
                            let _ = next.toggle_favorite(id, now_unix_secs());
                            save_profile(&next);
                            profile_sig.set(next);
                        }
                    >
                        {move || if is_fav.get() { "★" } else { "☆" }}
                    </button>
                </div>
                <p class="game-card-tagline">{meta.tagline}</p>
                <div class="game-card-meta">
                    <div style="display:flex;gap:4px;align-items:center;">
                        <span class="meta-tag">{meta.category.label()}</span>
                        {if has_save {
                            view! { <span class="meta-tag save-tag">"Saved"</span> }.into_any()
                        } else {
                            view! { <span></span> }.into_any()
                        }}
                    </div>
                    <span>{move || stats_line.get()}</span>
                </div>
            </div>
        </article>
    }
}
