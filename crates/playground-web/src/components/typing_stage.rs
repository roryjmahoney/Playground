//! Dedicated DOM-rendered Typing Challenge interface supporting native keyboard,
//! mobile soft keyboards, timed sprints, prose quotes, Rust code drills, and live WPM.

use games_puzzle::typing_challenge::{TypingCorpus, TypingMode, build_prompt, compute_metrics};
use leptos::prelude::*;
use playground_core::{Difficulty, GameMetadata, PlatformProfile};
use wasm_bindgen::JsCast;
use wasm_bindgen::closure::Closure;

use crate::base_path::{asset_url, route_href};
use crate::cleanup::BrowserCleanupBag;
use crate::router::{Route, navigate};
use crate::storage::{now_perf_ms, now_unix_secs, random_seed, save_profile};

#[component]
pub fn TypingStage(
    meta: &'static GameMetadata,
    route_sig: RwSignal<Route>,
    profile_sig: RwSignal<PlatformProfile>,
    toast_sig: RwSignal<Vec<String>>,
) -> impl IntoView {
    let corpus_sig = RwSignal::new(TypingCorpus::default());
    let mode_sig = RwSignal::new(TypingMode::Sprint30);
    let prompt_sig = RwSignal::new(build_prompt(
        TypingMode::Sprint30,
        &TypingCorpus::default(),
        random_seed(),
    ));
    let typed_sig = RwSignal::new(String::new());
    let started_ms = RwSignal::new(Option::<f64>::None);
    let elapsed_sig = RwSignal::new(0.0f64);
    let done_sig = RwSignal::new(false);
    let input_ref = NodeRef::<leptos::html::Input>::new();
    let cleanup = BrowserCleanupBag::new();

    // Lazy fetch extended typing corpus from /data/typing_corpus.json
    if let Some(win) = web_sys::window() {
        let url = asset_url("data/typing_corpus.json");
        let promise = win.fetch_with_str(&url);
        let cb = Closure::<dyn FnMut(wasm_bindgen::JsValue)>::wrap(Box::new(
            move |resp_val: wasm_bindgen::JsValue| {
                if let Ok(resp) = resp_val.dyn_into::<web_sys::Response>()
                    && let Ok(text_p) = resp.text()
                {
                    let cb2 = Closure::<dyn FnMut(wasm_bindgen::JsValue)>::wrap(Box::new(
                        move |txt_val: wasm_bindgen::JsValue| {
                            if let Some(s) = txt_val.as_string()
                                && let Ok(loaded) = serde_json::from_str::<TypingCorpus>(&s)
                            {
                                corpus_sig.set(loaded);
                            }
                        },
                    ));
                    let _ = text_p.then(&cb2);
                    cb2.forget();
                }
            },
        ));
        let _ = promise.then(&cb);
        cb.forget();
    }

    let finish_test = move || {
        if done_sig.get_untracked() {
            return;
        }
        done_sig.set(true);
        let m = compute_metrics(
            &prompt_sig.get_untracked(),
            &typed_sig.get_untracked(),
            elapsed_sig.get_untracked().max(1.0),
        );
        let mut p = profile_sig.get_untracked();
        let achs = p.record_match_result(
            "typing-challenge",
            false,
            false,
            Difficulty::Normal,
            Some(true),
            Some(m.net_wpm as i64),
            None,
            now_unix_secs(),
        );
        save_profile(&p);
        profile_sig.set(p);
        if !achs.is_empty() {
            toast_sig.update(|l| {
                for aid in achs {
                    let title = playground_core::ACHIEVEMENTS
                        .iter()
                        .find(|a| a.id == aid)
                        .map(|a| a.title)
                        .unwrap_or("Achievement Unlocked");
                    l.push(format!("Achievement Unlocked: {title}"));
                }
            });
        }
    };

    let restart = move |next_mode: TypingMode| {
        mode_sig.set(next_mode);
        let c = corpus_sig.get_untracked();
        prompt_sig.set(build_prompt(next_mode, &c, random_seed()));
        typed_sig.set(String::new());
        started_ms.set(None);
        elapsed_sig.set(0.0);
        done_sig.set(false);
        if let Some(el) = input_ref.get_untracked() {
            let _ = el.focus();
        }
    };

    // 100ms ticker for live WPM/timer updates when typing is active
    {
        let cl = cleanup.clone();
        Effect::new(move |_| {
            let mut p = profile_sig.get_untracked();
            let _ = p.record_play_started("typing-challenge", now_unix_secs());
            save_profile(&p);
            profile_sig.set(p);

            if let Some(win) = web_sys::window() {
                let cb = Closure::<dyn FnMut()>::wrap(Box::new(move || {
                    if let Some(st) = started_ms.get_untracked()
                        && !done_sig.get_untracked()
                    {
                        let e = ((now_perf_ms() - st) / 1000.0).max(0.0);
                        elapsed_sig.set(e);
                        if let Some(limit) = mode_sig.get_untracked().time_limit_secs()
                            && e >= limit
                        {
                            finish_test();
                        }
                    }
                }));
                if let Ok(id) = win.set_interval_with_callback_and_timeout_and_arguments_0(
                    cb.as_ref().unchecked_ref(),
                    100,
                ) {
                    cl.add_interval(id);
                }
                cb.forget();
            }
        });
        let cl_sv = StoredValue::new_local(cleanup);
        on_cleanup(move || cl_sv.with_value(|c| c.dispose()));
    }

    let metrics_memo = Memo::new(move |_| {
        let m = compute_metrics(
            &prompt_sig.get(),
            &typed_sig.get(),
            elapsed_sig.get().max(1.0),
        );
        (
            m.net_wpm,
            m.raw_wpm,
            format!("{:.1}%", m.accuracy_pct),
            m.errors,
        )
    });

    let best_wpm = Memo::new(move |_| {
        profile_sig
            .get()
            .per_game
            .get("typing-challenge")
            .and_then(|g| g.high_score)
            .unwrap_or(0)
    });

    view! {
        <section class="stage-page" id="stage-typing-challenge">
            <div class="stage-topbar">
                <div>
                    <div class="breadcrumb">
                        <a href={route_href("/")} on:click=move |ev| { ev.prevent_default(); navigate(route_sig, Route::Home); }>"Playground"</a>
                        <span>"/"</span>
                        <span>{meta.title}</span>
                    </div>
                    <div class="stage-title-row">
                        <h1 id="game-title">{meta.title}</h1>
                        <span class="meta-tag">{meta.category.label()}</span>
                    </div>
                </div>
            </div>

            <div class="stage-layout layout-instrument">
                <div class="stage-main-card">
                    <div class="stage-toolbar">
                        <div class="toolbar-group">
                            {[
                                (TypingMode::Sprint15, "15s Sprint"),
                                (TypingMode::Sprint30, "30s Sprint"),
                                (TypingMode::Sprint60, "60s Sprint"),
                                (TypingMode::Prose, "Prose"),
                                (TypingMode::Code, "Rust Code"),
                            ]
                            .into_iter()
                            .map(|(m, lbl)| view! {
                                <button
                                    type="button"
                                    class=move || if mode_sig.get() == m { "btn btn-active" } else { "btn" }
                                    on:click=move |_| restart(m)
                                >{lbl}</button>
                            })
                            .collect_view()}
                        </div>
                        <button type="button" id="btn-restart" class="btn" on:click=move |_| restart(mode_sig.get_untracked())>"New Passage"</button>
                    </div>

                    <div class="hud-strip">
                        <div class="hud-metric">
                            <span class="hud-label">"Net WPM"</span>
                            <span class="hud-value">{move || metrics_memo.get().0.to_string()}</span>
                        </div>
                        <div class="hud-metric">
                            <span class="hud-label">"Raw WPM"</span>
                            <span class="hud-value">{move || metrics_memo.get().1.to_string()}</span>
                        </div>
                        <div class="hud-metric">
                            <span class="hud-label">"Accuracy"</span>
                            <span class="hud-value">{move || metrics_memo.get().2}</span>
                        </div>
                        <div class="hud-metric">
                            <span class="hud-label">"Errors"</span>
                            <span class="hud-value">{move || metrics_memo.get().3.to_string()}</span>
                        </div>
                        <div class="hud-metric">
                            <span class="hud-label">"Time"</span>
                            <span class="hud-value">{move || {
                                let e = elapsed_sig.get();
                                if let Some(limit) = mode_sig.get().time_limit_secs() {
                                    format!("{:.1}s", (limit - e).max(0.0))
                                } else {
                                    format!("{:.1}s", e)
                                }
                            }}</span>
                        </div>
                        <div class="hud-metric">
                            <span class="hud-label">"Best WPM"</span>
                            <span class="hud-value">{move || best_wpm.get().to_string()}</span>
                        </div>
                    </div>

                    <div class="typing-surface">
                        <div class=move || if mode_sig.get() == TypingMode::Code { "typing-passage code-mode" } else { "typing-passage" }>
                            {move || {
                                let target: Vec<char> = prompt_sig.get().chars().collect();
                                let typed: Vec<char> = typed_sig.get().chars().collect();
                                target.into_iter().enumerate().map(|(i, ch)| {
                                    let cls = if i < typed.len() {
                                        if typed[i] == ch { "tc-ok" } else { "tc-err" }
                                    } else if i == typed.len() && !done_sig.get() {
                                        "tc-cur"
                                    } else {
                                        "tc-pending"
                                    };
                                    view! { <span class={cls}>{ch.to_string()}</span> }
                                }).collect_view()
                            }}
                        </div>

                        <input
                            node_ref=input_ref
                            id="typing-input"
                            class="typing-input-box"
                            type="text"
                            autocomplete="off"
                            autocapitalize="off"
                            spellcheck="false"
                            placeholder="Start typing here..."
                            prop:value=move || typed_sig.get()
                            prop:disabled=move || done_sig.get()
                            on:keydown=move |ev: web_sys::KeyboardEvent| {
                                if ev.key() == "Tab" {
                                    ev.prevent_default();
                                    restart(mode_sig.get_untracked());
                                }
                            }
                            on:input=move |ev| {
                                if done_sig.get_untracked() {
                                    return;
                                }
                                let val = event_target_value(&ev);
                                if started_ms.get_untracked().is_none() && !val.is_empty() {
                                    started_ms.set(Some(now_perf_ms()));
                                }
                                typed_sig.set(val.clone());
                                if val.chars().count() >= prompt_sig.get_untracked().chars().count() {
                                    let st = started_ms.get_untracked().unwrap_or_else(now_perf_ms);
                                    elapsed_sig.set(((now_perf_ms() - st) / 1000.0).max(0.1));
                                    finish_test();
                                }
                            }
                        />

                        {move || if done_sig.get() {
                            let (nw, rw, acc, errs) = metrics_memo.get();
                            view! {
                                <div class="banner-line" id="typing-complete">
                                    <span>{format!("Complete! {nw} Net WPM ({rw} raw) · {acc} accuracy · {errs} error(s).")}</span>
                                    <button type="button" class="btn btn-primary" on:click=move |_| restart(mode_sig.get_untracked())>"Try Again"</button>
                                </div>
                            }.into_any()
                        } else {
                            view! { <span></span> }.into_any()
                        }}
                    </div>
                </div>

                <aside class="stage-sidebar">
                    <div class="side-panel">
                        <h3>"Controls"</h3>
                        <ul class="control-list">
                            <li><span class="key-cap">"Keyboard"</span><span>"Type highlighted passage"</span></li>
                            <li><span class="key-cap">"Tab"</span><span>"Instant new passage"</span></li>
                        </ul>
                    </div>
                    <div class="side-panel">
                        <h3>"Modes"</h3>
                        <ul class="rules-list">
                            <li>"Timed sprints draw from a lazy-loaded vocabulary bank."</li>
                            <li>"Prose & Rust Code modes track completion WPM and exact character errors."</li>
                        </ul>
                    </div>
                </aside>
            </div>
        </section>
    }
}
