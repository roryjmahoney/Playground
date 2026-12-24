use leptos::prelude::*;
use playground_core::{
    ACHIEVEMENTS, GAME_CATALOG, GameCategory, GameModeKind, PlatformProfile, find_game,
};
use wasm_bindgen::JsCast;
use wasm_bindgen::closure::Closure;

use crate::base_path::route_href;
use crate::components::game_card::GameCard;
use crate::components::game_stage::GameStage;
use crate::router::{Route, attach_popstate_listener, current_route_from_browser, navigate};
use crate::storage::{
    apply_document_preferences, format_duration, format_ms, load_profile, random_seed, save_profile,
};

#[component]
pub fn App() -> impl IntoView {
    let initial_profile = load_profile();
    apply_document_preferences(&initial_profile);

    let route_sig = RwSignal::new(current_route_from_browser());
    let profile_sig = RwSignal::new(initial_profile);
    let search_sig = RwSignal::new(String::new());
    let mode_filter_sig = RwSignal::new("all".to_string());
    let toast_sig = RwSignal::new(Vec::<String>::new());

    attach_popstate_listener(route_sig);

    // Keyboard shortcut '/' to focus search
    if let Some(win) = web_sys::window() {
        let cb = Closure::<dyn FnMut(web_sys::KeyboardEvent)>::wrap(Box::new(
            move |ev: web_sys::KeyboardEvent| {
                if ev.key() == "/" {
                    if let Some(t) = ev.target()
                        && let Some(el) = t.dyn_ref::<web_sys::Element>()
                    {
                        let tag = el.tag_name();
                        if tag == "INPUT" || tag == "TEXTAREA" || tag == "SELECT" {
                            return;
                        }
                    }
                    if let Some(doc) = web_sys::window().and_then(|w| w.document())
                        && let Some(inp) = doc.get_element_by_id("global-search")
                        && let Ok(html_inp) = inp.dyn_into::<web_sys::HtmlElement>()
                    {
                        ev.prevent_default();
                        let _ = html_inp.focus();
                    }
                }
            },
        ));
        let _ = win.add_event_listener_with_callback("keydown", cb.as_ref().unchecked_ref());
        cb.forget();
    }

    // Auto-dismiss toasts
    Effect::new(move |_| {
        let list = toast_sig.get();
        if !list.is_empty()
            && let Some(win) = web_sys::window()
        {
            let cb = Closure::<dyn FnMut()>::wrap(Box::new(move || {
                toast_sig.update(|l| {
                    if !l.is_empty() {
                        l.remove(0);
                    }
                });
            }));
            let _ = win.set_timeout_with_callback_and_timeout_and_arguments_0(
                cb.as_ref().unchecked_ref(),
                3600,
            );
            cb.forget();
        }
    });

    let sound_enabled = Memo::new(move |_| profile_sig.get().settings.sound_enabled);

    let open_random = move |_| {
        let idx = (random_seed() as usize) % GAME_CATALOG.len();
        let chosen = GAME_CATALOG[idx].id.to_string();
        navigate(route_sig, Route::Game(chosen));
    };

    view! {
        <div class="app-shell">
            <header class="topbar">
                <div class="topbar-inner">
                    <a
                        class="brand"
                        href={route_href("/")}
                        on:click=move |ev| {
                            ev.prevent_default();
                            search_sig.set(String::new());
                            navigate(route_sig, Route::Home);
                        }
                    >
                        <span class="brand-mark" aria-hidden="true">
                            <span class="m1"></span>
                            <span class="m2"></span>
                            <span class="m3"></span>
                            <span class="m4"></span>
                        </span>
                        <span>"Playground"</span>
                    </a>

                    <nav class="nav-links" aria-label="Game categories">
                        <a
                            class=move || if route_sig.get() == Route::Home { "nav-link active" } else { "nav-link" }
                            href={route_href("/")}
                            on:click=move |ev| { ev.prevent_default(); navigate(route_sig, Route::Home); }
                        >"All"</a>
                        {GameCategory::ALL.into_iter().map(|cat| {
                            view! {
                                <a
                                    class=move || if route_sig.get() == Route::Category(cat) { "nav-link active" } else { "nav-link" }
                                    href={route_href(&format!("/category/{}", cat.slug()))}
                                    on:click=move |ev| { ev.prevent_default(); navigate(route_sig, Route::Category(cat)); }
                                >{cat.label()}</a>
                            }
                        }).collect_view()}
                    </nav>

                    <div class="topbar-spacer"></div>

                    <div class="search-wrap">
                        <input
                            id="global-search"
                            class="search-input"
                            type="search"
                            placeholder="Search 28 games..."
                            aria-label="Search games"
                            prop:value=move || search_sig.get()
                            on:input=move |ev| {
                                search_sig.set(event_target_value(&ev));
                                if !matches!(route_sig.get_untracked(), Route::Home | Route::Category(_)) {
                                    navigate(route_sig, Route::Home);
                                }
                            }
                        />
                        <span class="search-kbd">"/"</span>
                    </div>

                    <div class="topbar-actions">
                        <button type="button" id="btn-random-game" class="btn" on:click=open_random title="Open a random game">"Random"</button>
                        <button
                            type="button"
                            id="btn-sound-toggle"
                            class="btn btn-icon"
                            aria-label=move || if sound_enabled.get() { "Mute sound" } else { "Enable sound" }
                            title=move || if sound_enabled.get() { "Sound on" } else { "Sound muted" }
                            on:click=move |_| {
                                let mut p = profile_sig.get_untracked();
                                p.settings.sound_enabled = !p.settings.sound_enabled;
                                save_profile(&p);
                                profile_sig.set(p);
                            }
                        >
                            <svg viewBox="0 0 16 16" width="15" height="15" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                                <path d="M2.5 6h2.8L9 2.8v10.4L5.3 10H2.5z"></path>
                                {move || if sound_enabled.get() {
                                    view! {
                                        <g>
                                            <path d="M11.5 5.5a3.5 3.5 0 0 1 0 5"></path>
                                            <path d="M13.3 3.8a6 6 0 0 1 0 8.4"></path>
                                        </g>
                                    }.into_any()
                                } else {
                                    view! {
                                        <g>
                                            <path d="M11.2 6l3.2 4"></path>
                                            <path d="M14.4 6l-3.2 4"></path>
                                        </g>
                                    }.into_any()
                                }}
                            </svg>
                        </button>
                        <a
                            class=move || if route_sig.get() == Route::Stats { "btn btn-active" } else { "btn" }
                            id="nav-stats"
                            href={route_href("/stats")}
                            on:click=move |ev| { ev.prevent_default(); navigate(route_sig, Route::Stats); }
                        >"Stats"</a>
                        <a
                            class=move || if route_sig.get() == Route::Settings { "btn btn-active" } else { "btn" }
                            id="nav-settings"
                            href={route_href("/settings")}
                            on:click=move |ev| { ev.prevent_default(); navigate(route_sig, Route::Settings); }
                        >"Settings"</a>
                    </div>
                </div>
            </header>

            <main class="main-container">
                {move || match route_sig.get() {
                    Route::Home => view! {
                        <HomePage
                            selected_cat=None
                            route_sig=route_sig
                            profile_sig=profile_sig
                            search_sig=search_sig
                            mode_filter_sig=mode_filter_sig
                        />
                    }.into_any(),
                    Route::Category(cat) => view! {
                        <HomePage
                            selected_cat=Some(cat)
                            route_sig=route_sig
                            profile_sig=profile_sig
                            search_sig=search_sig
                            mode_filter_sig=mode_filter_sig
                        />
                    }.into_any(),
                    Route::Game(id) => {
                        if let Some(meta) = find_game(&id) {
                            if id == "typing-challenge" {
                                view! {
                                    <crate::components::typing_stage::TypingStage
                                        meta=meta
                                        route_sig=route_sig
                                        profile_sig=profile_sig
                                        toast_sig=toast_sig
                                    />
                                }.into_any()
                            } else if id == "chess" {
                                view! {
                                    <crate::components::chess_stage::ChessStage
                                        meta=meta
                                        route_sig=route_sig
                                        profile_sig=profile_sig
                                        toast_sig=toast_sig
                                    />
                                }.into_any()
                            } else {
                                view! {
                                    <GameStage
                                        meta=meta
                                        route_sig=route_sig
                                        profile_sig=profile_sig
                                        toast_sig=toast_sig
                                    />
                                }.into_any()
                            }
                        } else {
                            view! {
                                <div class="stage-main-card">
                                    <h1>"Game not found"</h1>
                                    <p>{format!("No game matches '{id}'.")}</p>
                                    <button type="button" class="btn btn-primary" on:click=move |_| navigate(route_sig, Route::Home)>"Back to Playground"</button>
                                </div>
                            }.into_any()
                        }
                    }
                    Route::Stats => view! { <StatsPage profile_sig=profile_sig route_sig=route_sig /> }.into_any(),
                    Route::Settings => view! { <SettingsPage profile_sig=profile_sig toast_sig=toast_sig /> }.into_any(),
                }}
            </main>

            <footer class="site-footer">
                <div class="site-footer-inner">
                    <span>"Playground — 28 browser games built in Rust & WebAssembly. Zero accounts, ads, or trackers."</span>
                    <div style="display:flex;gap:14px;">
                        <a href="https://github.com/roryjmahoney/Playground" target="_blank" rel="noopener noreferrer">"Source (GPL-3.0)"</a>
                        <a href="https://github.com/nmrugg/stockfish.js" target="_blank" rel="noopener noreferrer">"Stockfish.js (GPL-3.0)"</a>
                    </div>
                </div>
            </footer>

            <div class="toast-stack" aria-live="polite">
                {move || toast_sig.get().into_iter().map(|msg| view! { <div class="toast">{msg}</div> }).collect_view()}
            </div>
        </div>
    }
}

#[component]
fn HomePage(
    selected_cat: Option<GameCategory>,
    route_sig: RwSignal<Route>,
    profile_sig: RwSignal<PlatformProfile>,
    search_sig: RwSignal<String>,
    mode_filter_sig: RwSignal<String>,
) -> impl IntoView {
    let filtered = Memo::new(move |_| {
        let q = search_sig.get().trim().to_ascii_lowercase();
        let mf = mode_filter_sig.get();
        GAME_CATALOG
            .iter()
            .filter(|g| selected_cat.is_none_or(|c| g.category == c))
            .filter(|g| match mf.as_str() {
                "ai" => g.modes.contains(&GameModeKind::VsComputer),
                "2p" => g.modes.contains(&GameModeKind::Local2P),
                "solo" => g.modes == [GameModeKind::Solo],
                _ => true,
            })
            .filter(|g| {
                q.is_empty()
                    || g.title.to_ascii_lowercase().contains(&q)
                    || g.tagline.to_ascii_lowercase().contains(&q)
                    || g.category.label().to_ascii_lowercase().contains(&q)
            })
            .map(|g| g.id)
            .collect::<Vec<_>>()
    });

    let total_played = Memo::new(move |_| profile_sig.get().total_games_played());
    let ach_count = Memo::new(move |_| profile_sig.get().unlocked_achievements.len());
    let fav_games = Memo::new(move |_| {
        let p = profile_sig.get();
        GAME_CATALOG
            .iter()
            .filter(|g| p.favorites.contains(g.id))
            .map(|g| g.id)
            .collect::<Vec<_>>()
    });
    let recent_games = Memo::new(move |_| {
        let p = profile_sig.get();
        p.recent_games
            .iter()
            .take(4)
            .filter_map(|(id, _)| find_game(id).map(|g| g.id))
            .collect::<Vec<_>>()
    });

    let heading = selected_cat
        .map(|c| c.label().to_string())
        .unwrap_or_else(|| "Precision Browser Games".to_string());

    let random_click = move |_| {
        let list = filtered.get_untracked();
        let chosen = if list.is_empty() {
            GAME_CATALOG[(random_seed() as usize) % GAME_CATALOG.len()]
                .id
                .to_string()
        } else {
            list[(random_seed() as usize) % list.len()].to_string()
        };
        navigate(route_sig, Route::Game(chosen));
    };

    view! {
        <section class="hero-bar">
            <div class="hero-copy">
                <h1>{heading}</h1>
                <p>"Instant local play in Rust & WebAssembly — classic arcade, puzzle, original mechanics, and Stockfish 19 Chess."</p>
                <div class="hero-stat-strip">
                    <span><strong>{GAME_CATALOG.len()}</strong>" games"</span>
                    <span><strong>{move || total_played.get()}</strong>" played"</span>
                    <span><strong>{move || format!("{}/{}", ach_count.get(), ACHIEVEMENTS.len())}</strong>" achievements"</span>
                </div>
            </div>
            <div class="hero-actions">
                <button
                    type="button"
                    class="btn btn-primary"
                    id="hero-play-chess"
                    on:click=move |_| navigate(route_sig, Route::Game("chess".to_string()))
                >"Play Chess"</button>
                <button
                    type="button"
                    class="btn"
                    id="hero-random"
                    on:click=random_click
                >"Surprise Me"</button>
            </div>
        </section>

        {move || {
            let show_strips = selected_cat.is_none() && search_sig.get().trim().is_empty();
            let rec = recent_games.get();
            if show_strips && !rec.is_empty() {
                view! {
                    <section class="section-block">
                        <div class="section-header">
                            <h2>"Recently Played"</h2>
                        </div>
                        <div class="compact-strip">
                            {rec.into_iter().filter_map(find_game).map(|m| view! {
                                <GameCard meta=m route_sig=route_sig profile_sig=profile_sig />
                            }).collect_view()}
                        </div>
                    </section>
                }.into_any()
            } else {
                view! { <span></span> }.into_any()
            }
        }}

        {move || {
            let show_strips = selected_cat.is_none() && search_sig.get().trim().is_empty();
            let favs = fav_games.get();
            if show_strips && !favs.is_empty() {
                view! {
                    <section class="section-block">
                        <div class="section-header">
                            <h2>"Favorites"</h2>
                        </div>
                        <div class="compact-strip">
                            {favs.into_iter().filter_map(find_game).map(|m| view! {
                                <GameCard meta=m route_sig=route_sig profile_sig=profile_sig />
                            }).collect_view()}
                        </div>
                    </section>
                }.into_any()
            } else {
                view! { <span></span> }.into_any()
            }
        }}

        <section class="section-block">
            <div class="filter-bar">
                <div class="tab-group" role="tablist" aria-label="Filter by mode">
                    {[("all", "All Modes"), ("solo", "Solo"), ("ai", "Vs AI"), ("2p", "Local 2P")]
                        .into_iter()
                        .map(|(id, label)| {
                            let id_s = id.to_string();
                            view! {
                                <button
                                    type="button"
                                    role="tab"
                                    class=move || if mode_filter_sig.get() == id_s { "tab-btn active" } else { "tab-btn" }
                                    on:click=move |_| mode_filter_sig.set(id.to_string())
                                >{label}</button>
                            }
                        })
                        .collect_view()}
                </div>
                <span class="section-count" id="catalog-count">
                    {move || format!("{} games shown", filtered.get().len())}
                </span>
            </div>

            <div class="game-grid" id="game-grid">
                {move || {
                    let list = filtered.get();
                    if list.is_empty() {
                        view! {
                            <div style="grid-column:1/-1;padding:30px;text-align:center;color:var(--text-muted);border:1px solid var(--border);border-radius:var(--radius);background:var(--surface);">
                                "No games match your current search or filter."
                            </div>
                        }.into_any()
                    } else {
                        list.into_iter().filter_map(find_game).map(|m| {
                            view! { <GameCard meta=m route_sig=route_sig profile_sig=profile_sig /> }
                        }).collect_view().into_any()
                    }
                }}
            </div>
        </section>
    }
}

#[component]
fn StatsPage(profile_sig: RwSignal<PlatformProfile>, route_sig: RwSignal<Route>) -> impl IntoView {
    view! {
        <section class="section-block" id="stats-page">
            <div class="section-header">
                <h1 style="margin:0;font-size:24px;">"Statistics & Achievements"</h1>
            </div>

            {move || {
                let p = profile_sig.get();
                let played = p.total_games_played();
                let secs = p.total_playtime_secs();
                let unlocked = p.unlocked_achievements.len();
                let tried = p.per_game.len();

                view! {
                    <div class="stats-summary-grid">
                        <div class="summary-tile">
                            <div class="label">"Matches Completed"</div>
                            <div class="value">{played.to_string()}</div>
                        </div>
                        <div class="summary-tile">
                            <div class="label">"Total Playtime"</div>
                            <div class="value">{format_duration(secs)}</div>
                        </div>
                        <div class="summary-tile">
                            <div class="label">"Games Explored"</div>
                            <div class="value">{format!("{tried} / {}", GAME_CATALOG.len())}</div>
                        </div>
                        <div class="summary-tile">
                            <div class="label">"Achievements"</div>
                            <div class="value">{format!("{unlocked} / {}", ACHIEVEMENTS.len())}</div>
                        </div>
                    </div>

                    <div class="section-block">
                        <div class="section-header"><h2>"Achievements"</h2></div>
                        <div class="achievement-grid">
                            {ACHIEVEMENTS.iter().map(|ach| {
                                let is_on = p.unlocked_achievements.contains_key(ach.id);
                                view! {
                                    <div class=if is_on { "ach-card unlocked" } else { "ach-card" }>
                                        <span class="ach-card-title">{ach.title}</span>
                                        <span class="ach-card-desc">{ach.description}</span>
                                    </div>
                                }
                            }).collect_view()}
                        </div>
                    </div>

                    <div class="section-block">
                        <div class="section-header"><h2>"Per-Game Records"</h2></div>
                        <div class="data-table-wrap">
                            <table class="data-table">
                                <thead>
                                    <tr>
                                        <th>"Game"</th>
                                        <th>"Category"</th>
                                        <th>"Played"</th>
                                        <th>"High Score"</th>
                                        <th>"Best Time"</th>
                                        <th>"AI W / L / D"</th>
                                        <th>"Playtime"</th>
                                    </tr>
                                </thead>
                                <tbody>
                                    {GAME_CATALOG.iter().map(|g| {
                                        let st = p.per_game.get(g.id);
                                        let gid = g.id;
                                        view! {
                                            <tr>
                                                <td>
                                                    <a
                                                        href={route_href(&format!("/game/{gid}"))}
                                                        style="font-weight:600;text-decoration:underline;text-decoration-color:var(--border-strong);"
                                                        on:click=move |ev| { ev.prevent_default(); navigate(route_sig, Route::Game(gid.to_string())); }
                                                    >{g.title}</a>
                                                </td>
                                                <td>{g.category.label()}</td>
                                                <td>{st.map(|s| s.games_played).unwrap_or(0)}</td>
                                                <td>{st.and_then(|s| s.high_score).map(|v| v.to_string()).unwrap_or_else(|| "—".to_string())}</td>
                                                <td>{st.and_then(|s| s.best_time_ms).map(format_ms).unwrap_or_else(|| "—".to_string())}</td>
                                                <td>{st.map(|s| format!("{} / {} / {}", s.total_ai_wins(), s.total_ai_losses(), s.total_ai_draws())).unwrap_or_else(|| "—".to_string())}</td>
                                                <td>{format_duration(st.map(|s| s.total_playtime_secs).unwrap_or(0.0))}</td>
                                            </tr>
                                        }
                                    }).collect_view()}
                                </tbody>
                            </table>
                        </div>
                    </div>
                }
            }}
        </section>
    }
}

#[component]
fn SettingsPage(
    profile_sig: RwSignal<PlatformProfile>,
    toast_sig: RwSignal<Vec<String>>,
) -> impl IntoView {
    let confirm_reset = RwSignal::new(false);

    let toggle = move |field: &'static str| {
        let mut p = profile_sig.get_untracked();
        match field {
            "sound" => p.settings.sound_enabled = !p.settings.sound_enabled,
            "motion" => p.settings.reduced_motion = !p.settings.reduced_motion,
            "colorblind" => p.settings.colorblind_assist = !p.settings.colorblind_assist,
            "light" => p.settings.light_theme = !p.settings.light_theme,
            "fps" => p.settings.show_fps = !p.settings.show_fps,
            "chess_low" => p.settings.chess_low_resource = !p.settings.chess_low_resource,
            _ => {}
        }
        save_profile(&p);
        profile_sig.set(p);
    };

    view! {
        <section class="section-block" id="settings-page">
            <div class="section-header">
                <h1 style="margin:0;font-size:24px;">"Settings"</h1>
            </div>
            <div class="settings-card">
                <div class="setting-row">
                    <div>
                        <label>"Light Theme"</label>
                        <p>"Switch between Carbon Dark and Studio Ivory surfaces."</p>
                    </div>
                    <button type="button" id="toggle-theme" class="btn" on:click=move |_| toggle("light")>
                        {move || if profile_sig.get().settings.light_theme { "Light" } else { "Dark" }}
                    </button>
                </div>
                <div class="setting-row">
                    <div>
                        <label>"Sound Effects"</label>
                        <p>"Lightweight synthesized Web Audio feedback on moves and scoring."</p>
                    </div>
                    <button type="button" id="toggle-sound" class="btn" on:click=move |_| toggle("sound")>
                        {move || if profile_sig.get().settings.sound_enabled { "On" } else { "Off" }}
                    </button>
                </div>
                <div class="setting-row">
                    <div>
                        <label>"Reduced Motion"</label>
                        <p>"Minimize transitions and non-essential motion effects."</p>
                    </div>
                    <button type="button" id="toggle-motion" class="btn" on:click=move |_| toggle("motion")>
                        {move || if profile_sig.get().settings.reduced_motion { "On" } else { "Off" }}
                    </button>
                </div>
                <div class="setting-row">
                    <div>
                        <label>"Color-Independent Indicators"</label>
                        <p>"Emphasize distinct geometric marks, badges, and shapes alongside color."</p>
                    </div>
                    <button type="button" id="toggle-colorblind" class="btn" on:click=move |_| toggle("colorblind")>
                        {move || if profile_sig.get().settings.colorblind_assist { "On" } else { "Off" }}
                    </button>
                </div>
                <div class="setting-row">
                    <div>
                        <label>"Show FPS Counter"</label>
                        <p>"Display live frame rate on real-time arcade games."</p>
                    </div>
                    <button type="button" id="toggle-fps" class="btn" on:click=move |_| toggle("fps")>
                        {move || if profile_sig.get().settings.show_fps { "On" } else { "Off" }}
                    </button>
                </div>
                <div class="setting-row">
                    <div>
                        <label>"Low-Resource Stockfish Mode"</label>
                        <p>"Prefer single-threaded lite engine even on cross-origin isolated desktops."</p>
                    </div>
                    <button type="button" id="toggle-chess-low" class="btn" on:click=move |_| toggle("chess_low")>
                        {move || if profile_sig.get().settings.chess_low_resource { "On" } else { "Off" }}
                    </button>
                </div>
                <div class="setting-row">
                    <div>
                        <label>"Reset Local Statistics"</label>
                        <p>"Clears high scores, match records, recent games, and unlocked achievements."</p>
                    </div>
                    {move || if !confirm_reset.get() {
                        view! {
                            <button type="button" id="btn-reset-stats" class="btn btn-danger" on:click=move |_| confirm_reset.set(true)>"Reset Data"</button>
                        }.into_any()
                    } else {
                        view! {
                            <div style="display:flex;gap:6px;">
                                <button type="button" class="btn" on:click=move |_| confirm_reset.set(false)>"Cancel"</button>
                                <button
                                    type="button"
                                    id="btn-confirm-reset"
                                    class="btn btn-danger"
                                    on:click=move |_| {
                                        let mut p = profile_sig.get_untracked();
                                        p.reset_statistics();
                                        save_profile(&p);
                                        profile_sig.set(p);
                                        confirm_reset.set(false);
                                        toast_sig.update(|l| l.push("Local statistics reset.".to_string()));
                                    }
                                >"Confirm Reset"</button>
                            </div>
                        }.into_any()
                    }}
                </div>
            </div>
        </section>
    }
}
