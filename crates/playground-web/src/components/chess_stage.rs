//! Flagship Chess stage pairing complete `shakmaty` rules with the lazy-loaded
//! real Stockfish 19 UCI Web Worker, live evaluation bar, Fischer clocks,
//! promotion picker, SAN history / position analysis, and FEN / PGN tools.

use std::cell::RefCell;
use std::rc::Rc;

use games_board::chess::{BOARD_SIZE, ChessOutcome, ChessSession, xy_to_sq};
use leptos::prelude::*;
use playground_core::{Difficulty, GameMetadata, GameMode, PlatformProfile, SoundCue};
use shakmaty::{Color, Position, Role};
use wasm_bindgen::JsCast;
use wasm_bindgen::closure::Closure;
use web_sys::{KeyboardEvent, PointerEvent};

use crate::audio::play_cue;
use crate::base_path::route_href;
use crate::cleanup::BrowserCleanupBag;
use crate::renderer::render_scene;
use crate::router::{Route, navigate};
use crate::stockfish::{EngineStatus, StockfishController, StockfishEval, StockfishEvent};
use crate::storage::{
    clear_game_snapshot, load_game_snapshot, now_unix_secs, save_game_snapshot, save_profile,
};

fn fmt_clock(ms_opt: Option<i64>) -> String {
    let Some(ms) = ms_opt else {
        return "∞".to_string();
    };
    let total_secs = (ms.max(0) + 999) / 1000;
    format!("{}:{:02}", total_secs / 60, total_secs % 60)
}

#[component]
pub fn ChessStage(
    meta: &'static GameMetadata,
    route_sig: RwSignal<Route>,
    profile_sig: RwSignal<PlatformProfile>,
    toast_sig: RwSignal<Vec<String>>,
) -> impl IntoView {
    let initial_prof = profile_sig.get_untracked();
    let initial_diff = initial_prof
        .per_game
        .get("chess")
        .map(|g| g.preferred_difficulty)
        .unwrap_or(Difficulty::Normal);
    let low_res = initial_prof.settings.chess_low_resource;

    let session_cell = Rc::new(RefCell::new(ChessSession::new(GameMode::VsComputer)));
    let canvas_ref = NodeRef::<leptos::html::Canvas>::new();
    let cleanup = BrowserCleanupBag::new();

    let diff_sig = RwSignal::new(initial_diff);
    let mode_sig = RwSignal::new(GameMode::VsComputer);
    let tc_sig = RwSignal::new("unlimited".to_string());
    let eng_status_sig = RwSignal::new(EngineStatus::Idle);
    let eng_label_sig = RwSignal::new("Stockfish 19 idle".to_string());
    let eval_sig = RwSignal::new(StockfishEval::default());
    let analysis_on_sig = RwSignal::new(false);
    let san_sig = RwSignal::new(Vec::<String>::new());
    let view_ply_sig = RwSignal::new(Option::<usize>::None);
    let outcome_sig = RwSignal::new(ChessOutcome::Ongoing);
    let promo_sig = RwSignal::new(false);
    let fen_text_sig = RwSignal::new(session_cell.borrow().current_fen());
    let fen_input_sig = RwSignal::new(String::new());
    let fen_err_sig = RwSignal::new(Option::<String>::None);
    let cap_sig = RwSignal::new(session_cell.borrow().captured_summary());
    let white_clk_sig = RwSignal::new("∞".to_string());
    let black_clk_sig = RwSignal::new("∞".to_string());
    let turn_sig = RwSignal::new("White to move".to_string());
    let recorded_terminal = Rc::new(RefCell::new(false));
    let session_sv = StoredValue::new_local(session_cell.clone());
    let recorded_sv = StoredValue::new_local(recorded_terminal.clone());

    let redraw = Rc::new(move || {
        let (scene, san, vp, outc, promo, fen, cap, wclk, bclk, turn_str) =
            session_sv.with_value(|sc| {
                let s = sc.borrow();
                let turn_str = if let Some(msg) = s.outcome.summary() {
                    msg
                } else if let Some(ply) = s.view_ply {
                    format!("Viewing ply {ply} (Analysis)")
                } else if s.pos.turn() == Color::White {
                    "White to move".to_string()
                } else if s.mode == GameMode::Local2P {
                    "Black to move".to_string()
                } else {
                    "Stockfish 19 thinking...".to_string()
                };
                (
                    s.render_board(),
                    s.san_history.clone(),
                    s.view_ply,
                    s.outcome.clone(),
                    s.pending_promo.is_some(),
                    s.current_fen(),
                    s.captured_summary(),
                    fmt_clock(s.white_ms),
                    fmt_clock(s.black_ms),
                    turn_str,
                )
            });

        san_sig.set(san);
        view_ply_sig.set(vp);
        outcome_sig.set(outc.clone());
        promo_sig.set(promo);
        fen_text_sig.set(fen);
        cap_sig.set(cap);
        white_clk_sig.set(wclk);
        black_clk_sig.set(bclk);
        turn_sig.set(turn_str);

        if let Some(canvas) = canvas_ref.get_untracked() {
            render_scene(&canvas, &scene);
        }

        let is_over = outc != ChessOutcome::Ongoing;
        let already = recorded_sv.with_value(|r| *r.borrow());
        if !is_over {
            let save_json = session_sv.with_value(|sc| {
                let s = sc.borrow();
                if s.san_history.is_empty() {
                    None
                } else {
                    Some(
                        serde_json::json!({
                            "fen": s.fen_history.last().cloned().unwrap_or_default(),
                            "mode": if s.mode == GameMode::Local2P { "2p" } else { "ai" },
                            "tc": s.time_control_id,
                        })
                        .to_string(),
                    )
                }
            });
            if let Some(j) = save_json {
                save_game_snapshot("chess", &j);
            }
        }
        if is_over && !already {
            clear_game_snapshot("chess");
            recorded_sv.with_value(|r| *r.borrow_mut() = true);
            let mode = mode_sig.get_untracked();
            let won = match &outc {
                ChessOutcome::Checkmate(w)
                | ChessOutcome::Resigned(w)
                | ChessOutcome::Timeout(w) => Some(w == "White"),
                _ => None,
            };
            let mut p = profile_sig.get_untracked();
            let achs = p.record_match_result(
                "chess",
                mode == GameMode::VsComputer,
                mode == GameMode::Local2P,
                diff_sig.get_untracked(),
                won,
                None,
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
        } else if !is_over {
            recorded_sv.with_value(|r| *r.borrow_mut() = false);
        }
    });
    let redraw_sv = StoredValue::new_local(redraw.clone());

    let sf_ctrl = StockfishController::new(low_res, move |ev| match ev {
        StockfishEvent::Status(st, label) => {
            eng_status_sig.set(st);
            eng_label_sig.set(label);
            if st == EngineStatus::Failed {
                // Graceful fallback if all worker flavors fail
                let maybe_fb = session_sv.with_value(|sc| {
                    let s = sc.borrow();
                    if s.mode == GameMode::VsComputer
                        && s.outcome == ChessOutcome::Ongoing
                        && s.pos.turn() == Color::Black
                    {
                        s.fallback_local_move()
                    } else {
                        None
                    }
                });
                if let Some(uci) = maybe_fb {
                    session_sv.with_value(|sc| {
                        sc.borrow_mut().apply_uci(&uci);
                    });
                    redraw_sv.with_value(|f| f());
                }
            }
        }
        StockfishEvent::Eval(eval) => {
            let best = eval.best_move.clone();
            eval_sig.set(eval);
            if analysis_on_sig.get_untracked() {
                session_sv.with_value(|sc| {
                    sc.borrow_mut().set_analysis_arrow_uci(best.as_deref());
                });
                redraw_sv.with_value(|f| f());
            }
        }
        StockfishEvent::BestMove(uci) => {
            let applied = session_sv.with_value(|sc| {
                let mut s = sc.borrow_mut();
                if s.mode == GameMode::VsComputer
                    && s.outcome == ChessOutcome::Ongoing
                    && s.pos.turn() == Color::Black
                    && !analysis_on_sig.get_untracked()
                {
                    s.apply_uci(&uci)
                } else {
                    if analysis_on_sig.get_untracked() {
                        s.set_analysis_arrow_uci(Some(&uci));
                    }
                    false
                }
            });
            if applied {
                play_cue(
                    SoundCue::Move,
                    profile_sig.get_untracked().settings.sound_enabled,
                );
            }
            redraw_sv.with_value(|f| f());
        }
    });
    let sf_sv = StoredValue::new_local(sf_ctrl.clone());

    let maybe_trigger_engine = move || {
        let (should_move, fen) = session_sv.with_value(|sc| {
            let s = sc.borrow();
            let mv = s.mode == GameMode::VsComputer
                && s.outcome == ChessOutcome::Ongoing
                && s.pos.turn() == Color::Black
                && s.view_ply.is_none();
            (mv, s.current_fen())
        });
        if should_move {
            sf_sv.with_value(|sf| sf.request_best_move(&fen, diff_sig.get_untracked()));
        } else if analysis_on_sig.get_untracked() {
            sf_sv.with_value(|sf| sf.analyze_fen(&fen, diff_sig.get_untracked()));
        }
    };

    // Initial mount, clock interval, and clean disposal
    {
        let cl = cleanup.clone();
        Effect::new(move |_| {
            let mut p = profile_sig.get_untracked();
            let _ = p.record_play_started("chess", now_unix_secs());
            save_profile(&p);
            profile_sig.set(p);

            if let Some(raw) = load_game_snapshot("chess")
                && let Ok(v) = serde_json::from_str::<serde_json::Value>(&raw)
                && let Some(fen) = v.get("fen").and_then(|s| s.as_str())
            {
                let mode = if v.get("mode").and_then(|s| s.as_str()) == Some("2p") {
                    GameMode::Local2P
                } else {
                    GameMode::VsComputer
                };
                let tc = v
                    .get("tc")
                    .and_then(|s| s.as_str())
                    .unwrap_or("unlimited")
                    .to_string();
                let ok = session_sv.with_value(|sc| {
                    let mut s = sc.borrow_mut();
                    s.mode = mode;
                    s.set_time_control(&tc);
                    s.load_fen(fen).is_ok()
                });
                if ok {
                    mode_sig.set(mode);
                    tc_sig.set(tc);
                }
            }

            sf_sv.with_value(|sf| sf.ensure_started());
            redraw_sv.with_value(|f| f());

            if let Some(win) = web_sys::window() {
                let win_target: web_sys::EventTarget = win.clone().into();
                let key_cb = Closure::<dyn FnMut(KeyboardEvent)>::wrap(Box::new(
                    move |ev: KeyboardEvent| {
                        if let Some(target) = ev.target()
                            && let Some(el) = target.dyn_ref::<web_sys::Element>()
                        {
                            let tag = el.tag_name();
                            if tag == "INPUT" || tag == "TEXTAREA" || tag == "SELECT" {
                                return;
                            }
                        }
                        if ev.repeat() {
                            return;
                        }
                        match ev.key().as_str() {
                            "f" | "F" => {
                                session_sv.with_value(|sc| {
                                    let mut s = sc.borrow_mut();
                                    s.flipped = !s.flipped;
                                });
                                redraw_sv.with_value(|f| f());
                            }
                            "u" | "U" => {
                                sf_sv.with_value(|sf| sf.stop());
                                session_sv.with_value(|sc| {
                                    sc.borrow_mut().undo();
                                });
                                redraw_sv.with_value(|f| f());
                            }
                            _ => {}
                        }
                    },
                ));
                cl.add_listener(win_target, "keydown", key_cb);

                let cb = Closure::<dyn FnMut()>::wrap(Box::new(move || {
                    let changed = session_sv.with_value(|sc| sc.borrow_mut().tick_clock(250));
                    if changed {
                        redraw_sv.with_value(|f| f());
                    }
                }));
                if let Ok(id) = win.set_interval_with_callback_and_timeout_and_arguments_0(
                    cb.as_ref().unchecked_ref(),
                    250,
                ) {
                    cl.add_interval(id);
                }
                cb.forget();
            }
        });
        let cl_sv = StoredValue::new_local(cleanup);
        on_cleanup(move || {
            sf_sv.with_value(|sf| sf.terminate());
            cl_sv.with_value(|c| c.dispose());
        });
    }

    let on_canvas_click = move |ev: PointerEvent| {
        ev.prevent_default();
        let Some(canvas) = canvas_ref.get_untracked() else {
            return;
        };
        let rect = canvas.get_bounding_client_rect();
        let px = ((ev.client_x() as f64 - rect.left()) / rect.width().max(1.0)) * BOARD_SIZE;
        let py = ((ev.client_y() as f64 - rect.top()) / rect.height().max(1.0)) * BOARD_SIZE;

        let changed = session_sv.with_value(|sc| {
            let mut s = sc.borrow_mut();
            let Some(sq) = xy_to_sq(px, py, s.flipped) else {
                return false;
            };
            s.try_click_square(sq).unwrap_or(false)
        });
        if changed {
            play_cue(
                SoundCue::Move,
                profile_sig.get_untracked().settings.sound_enabled,
            );
            redraw_sv.with_value(|f| f());
            maybe_trigger_engine();
        }
    };

    let pick_promo = move |role: Role| {
        let ok = session_sv.with_value(|sc| sc.borrow_mut().commit_promotion(role));
        if ok {
            play_cue(
                SoundCue::PowerUp,
                profile_sig.get_untracked().settings.sound_enabled,
            );
            redraw_sv.with_value(|f| f());
            maybe_trigger_engine();
        }
    };

    let restart = move || {
        clear_game_snapshot("chess");
        sf_sv.with_value(|sf| sf.stop());
        session_sv.with_value(|sc| {
            let mut s = sc.borrow_mut();
            let mode = mode_sig.get_untracked();
            let tc = tc_sig.get_untracked();
            let flip = s.flipped;
            *s = ChessSession::new(mode);
            s.flipped = flip;
            s.set_time_control(&tc);
        });
        eval_sig.set(StockfishEval::default());
        redraw_sv.with_value(|f| f());
    };

    let copy_to_clipboard = move |text: String, msg: &'static str| {
        if let Some(win) = web_sys::window() {
            let clip = win.navigator().clipboard();
            let _ = clip.write_text(&text);
            toast_sig.update(|l| l.push(msg.to_string()));
        }
    };

    let download_pgn = move |_| {
        let pgn = session_sv.with_value(|sc| sc.borrow().export_pgn());
        let parts = js_sys::Array::new();
        parts.push(&wasm_bindgen::JsValue::from_str(&pgn));
        let bag = web_sys::BlobPropertyBag::new();
        bag.set_type("text/plain;charset=utf-8");
        if let Ok(blob) = web_sys::Blob::new_with_str_sequence_and_options(&parts, &bag)
            && let Ok(url) = web_sys::Url::create_object_url_with_blob(&blob)
            && let Some(doc) = web_sys::window().and_then(|w| w.document())
            && let Ok(a_el) = doc.create_element("a")
            && let Ok(a) = a_el.dyn_into::<web_sys::HtmlAnchorElement>()
        {
            a.set_href(&url);
            a.set_download("playground-chess.pgn");
            a.click();
            let _ = web_sys::Url::revoke_object_url(&url);
        }
    };

    let bar_pct = Memo::new(move |_| eval_sig.get().white_bar_percent());
    let eval_text = Memo::new(move |_| {
        let e = eval_sig.get();
        if e.depth == 0 {
            "—".to_string()
        } else {
            format!("{} (d{})", e.display_score(), e.depth)
        }
    });

    view! {
        <section class="stage-page" id="stage-chess">
            <div class="stage-topbar">
                <div>
                    <div class="breadcrumb">
                        <a href={route_href("/")} on:click=move |ev| { ev.prevent_default(); navigate(route_sig, Route::Home); }>"Playground"</a>
                        <span>"/"</span>
                        <span>{meta.title}</span>
                    </div>
                    <div class="stage-title-row">
                        <h1 id="game-title">{meta.title}</h1>
                        <span class="meta-tag" id="stockfish-status-tag">{move || eng_label_sig.get()}</span>
                    </div>
                </div>
                <div class="toolbar-group">
                    <span class="eval-readout" id="chess-eval-readout">{move || format!("Eval: {}", eval_text.get())}</span>
                </div>
            </div>

            <div class="stage-layout layout-board">
                <div class="stage-main-card">
                    <div class="stage-toolbar">
                        <div class="toolbar-group">
                            <select
                                id="mode-select"
                                class="select-field"
                                aria-label="Game mode"
                                on:change=move |ev| {
                                    let m = if event_target_value(&ev) == "2p" { GameMode::Local2P } else { GameMode::VsComputer };
                                    mode_sig.set(m);
                                    restart();
                                }
                            >
                                <option value="ai" selected=move || mode_sig.get() == GameMode::VsComputer>"Vs Stockfish"</option>
                                <option value="2p" selected=move || mode_sig.get() == GameMode::Local2P>"Local 2P"</option>
                            </select>

                            <select
                                id="difficulty-select"
                                class="select-field"
                                aria-label="Stockfish difficulty"
                                on:change=move |ev| {
                                    let d = Difficulty::parse_slug(&event_target_value(&ev));
                                    diff_sig.set(d);
                                }
                            >
                                <option value="easy" selected=move || diff_sig.get() == Difficulty::Easy>"Easy (Skill 1)"</option>
                                <option value="normal" selected=move || diff_sig.get() == Difficulty::Normal>"Normal (Skill 7)"</option>
                                <option value="hard" selected=move || diff_sig.get() == Difficulty::Hard>"Hard (Skill 14)"</option>
                                <option value="expert" selected=move || diff_sig.get() == Difficulty::Expert>"Expert (Skill 20)"</option>
                            </select>

                            <select
                                id="time-control-select"
                                class="select-field"
                                aria-label="Time control"
                                on:change=move |ev| {
                                    let val = event_target_value(&ev);
                                    tc_sig.set(val.clone());
                                    session_sv.with_value(|sc| sc.borrow_mut().set_time_control(&val));
                                    redraw_sv.with_value(|f| f());
                                }
                            >
                                <option value="unlimited">"Unlimited"</option>
                                <option value="1+0">"1+0 Bullet"</option>
                                <option value="3+2">"3+2 Blitz"</option>
                                <option value="5+0">"5+0 Blitz"</option>
                                <option value="10+0">"10+0 Rapid"</option>
                                <option value="15+10">"15+10 Classical"</option>
                            </select>
                        </div>

                        <div class="toolbar-group">
                            <button
                                type="button"
                                id="btn-flip"
                                class="btn"
                                on:click=move |_| {
                                    session_sv.with_value(|sc| {
                                        let mut s = sc.borrow_mut();
                                        s.flipped = !s.flipped;
                                    });
                                    redraw_sv.with_value(|f| f());
                                }
                            >"Flip"</button>
                            <button
                                type="button"
                                id="btn-undo"
                                class="btn"
                                on:click=move |_| {
                                    sf_sv.with_value(|sf| sf.stop());
                                    session_sv.with_value(|sc| { sc.borrow_mut().undo(); });
                                    redraw_sv.with_value(|f| f());
                                }
                            >"Undo"</button>
                            <button
                                type="button"
                                id="btn-analyze"
                                class=move || if analysis_on_sig.get() { "btn btn-active" } else { "btn" }
                                on:click=move |_| {
                                    let next = !analysis_on_sig.get_untracked();
                                    analysis_on_sig.set(next);
                                    if next {
                                        let fen = session_sv.with_value(|sc| sc.borrow().current_fen());
                                        sf_sv.with_value(|sf| sf.analyze_fen(&fen, diff_sig.get_untracked()));
                                    } else {
                                        sf_sv.with_value(|sf| sf.stop());
                                        session_sv.with_value(|sc| sc.borrow_mut().set_analysis_arrow_uci(None));
                                        redraw_sv.with_value(|f| f());
                                    }
                                }
                            >{move || if analysis_on_sig.get() { "Analysis: On" } else { "Analyze" }}</button>
                            <button
                                type="button"
                                id="btn-resign"
                                class="btn btn-danger"
                                disabled=move || outcome_sig.get() != ChessOutcome::Ongoing
                                on:click=move |_| {
                                    sf_sv.with_value(|sf| sf.stop());
                                    session_sv.with_value(|sc| sc.borrow_mut().resign());
                                    redraw_sv.with_value(|f| f());
                                }
                            >"Resign"</button>
                            <button type="button" id="btn-restart" class="btn" on:click=move |_| restart()>"New Game"</button>
                        </div>
                    </div>

                    <div class="captured-line">
                        <span>{move || format!("Black {}   {}", black_clk_sig.get(), cap_sig.get().1)}</span>
                        <span>{move || {
                            let d = cap_sig.get().2;
                            if d > 0 { format!("White +{d}") } else if d < 0 { format!("Black +{}", -d) } else { "Equal".into() }
                        }}</span>
                        <span>{move || format!("{}   White {}", cap_sig.get().0, white_clk_sig.get())}</span>
                    </div>

                    <div class=move || if eng_status_sig.get() == EngineStatus::Searching { "banner-line thinking" } else { "banner-line" } id="status-banner">
                        <span>{move || turn_sig.get()}</span>
                        <span style="font-size:12px;color:var(--text-muted);">{move || {
                            let pv = eval_sig.get().pv;
                            if pv.is_empty() { String::new() } else { format!("PV: {pv}") }
                        }}</span>
                    </div>

                    <div class="canvas-frame">
                        <div class="chess-wrap">
                            <div class="eval-bar" title="Stockfish evaluation (White perspective)">
                                <div class="eval-bar-fill" style=move || format!("height:{:.1}%;", bar_pct.get())></div>
                            </div>
                            <canvas
                                node_ref=canvas_ref
                                id="game-canvas"
                                class="game-canvas"
                                on:pointerdown=on_canvas_click
                            />
                        </div>

                        {move || if promo_sig.get() {
                            view! {
                                <div class="stage-overlay" id="overlay-promo">
                                    <div class="overlay-panel">
                                        <h2>"Promote Pawn"</h2>
                                        <div class="promo-modal">
                                            <button type="button" class="btn btn-primary" on:click=move |_| pick_promo(Role::Queen)>"Queen"</button>
                                            <button type="button" class="btn" on:click=move |_| pick_promo(Role::Rook)>"Rook"</button>
                                            <button type="button" class="btn" on:click=move |_| pick_promo(Role::Bishop)>"Bishop"</button>
                                            <button type="button" class="btn" on:click=move |_| pick_promo(Role::Knight)>"Knight"</button>
                                        </div>
                                    </div>
                                </div>
                            }.into_any()
                        } else if let Some(summary) = outcome_sig.get().summary() {
                            view! {
                                <div class="stage-overlay" id="overlay-gameover">
                                    <div class="overlay-panel">
                                        <h2>"Game Complete"</h2>
                                        <p>{summary}</p>
                                        <div class="overlay-actions">
                                            <button type="button" id="btn-play-again" class="btn btn-primary" on:click=move |_| restart()>"New Game"</button>
                                            <button
                                                type="button"
                                                class="btn"
                                                on:click=move |_| {
                                                    analysis_on_sig.set(true);
                                                    session_sv.with_value(|sc| {
                                                        let mut s = sc.borrow_mut();
                                                        if s.fen_history.len() > 1 {
                                                            s.view_ply = Some(0);
                                                        }
                                                    });
                                                    redraw_sv.with_value(|f| f());
                                                }
                                            >"Review Game"</button>
                                        </div>
                                    </div>
                                </div>
                            }.into_any()
                        } else {
                            view! { <span></span> }.into_any()
                        }}
                    </div>
                </div>

                <aside class="stage-sidebar">
                    <div class="side-panel">
                        <h3>"Move History"</h3>
                        <div class="move-history-box" id="chess-move-history">
                            {move || {
                                let sans = san_sig.get();
                                if sans.is_empty() {
                                    return view! { <div style="color:var(--text-dim);padding:6px;">"No moves yet."</div> }.into_any();
                                }
                                let active_ply = view_ply_sig.get().unwrap_or(sans.len());
                                let rows = sans.chunks(2).enumerate().map(|(idx, pair)| {
                                    let w_ply = idx * 2 + 1;
                                    let b_ply = idx * 2 + 2;
                                    let w_san = pair[0].clone();
                                    let b_san = pair.get(1).cloned().unwrap_or_default();
                                    view! {
                                        <div class="move-row">
                                            <span style="color:var(--text-dim);">{format!("{}.", idx + 1)}</span>
                                            <button
                                                type="button"
                                                class=if active_ply == w_ply { "move-ply-btn active" } else { "move-ply-btn" }
                                                on:click=move |_| {
                                                    session_sv.with_value(|sc| sc.borrow_mut().view_ply = Some(w_ply));
                                                    redraw_sv.with_value(|f| f());
                                                    if analysis_on_sig.get_untracked() {
                                                        let fen = session_sv.with_value(|sc| sc.borrow().current_fen());
                                                        sf_sv.with_value(|sf| sf.analyze_fen(&fen, diff_sig.get_untracked()));
                                                    }
                                                }
                                            >{w_san}</button>
                                            {if !b_san.is_empty() {
                                                view! {
                                                    <button
                                                        type="button"
                                                        class=if active_ply == b_ply { "move-ply-btn active" } else { "move-ply-btn" }
                                                        on:click=move |_| {
                                                            session_sv.with_value(|sc| {
                                                                let mut s = sc.borrow_mut();
                                                                s.view_ply = if b_ply == s.san_history.len() { None } else { Some(b_ply) };
                                                            });
                                                            redraw_sv.with_value(|f| f());
                                                            if analysis_on_sig.get_untracked() {
                                                                let fen = session_sv.with_value(|sc| sc.borrow().current_fen());
                                                                sf_sv.with_value(|sf| sf.analyze_fen(&fen, diff_sig.get_untracked()));
                                                            }
                                                        }
                                                    >{b_san}</button>
                                                }.into_any()
                                            } else {
                                                view! { <span></span> }.into_any()
                                            }}
                                        </div>
                                    }
                                }).collect_view();
                                rows.into_any()
                            }}
                        </div>
                    </div>

                    <div class="side-panel">
                        <h3>"FEN / PGN"</h3>
                        <textarea
                            class="mono-textarea"
                            id="chess-fen-current"
                            rows="2"
                            readonly
                            prop:value=move || fen_text_sig.get()
                        />
                        <div style="display:flex;gap:6px;flex-wrap:wrap;">
                            <button
                                type="button"
                                class="btn"
                                on:click=move |_| copy_to_clipboard(fen_text_sig.get_untracked(), "FEN copied.")
                            >"Copy FEN"</button>
                            <button
                                type="button"
                                class="btn"
                                id="btn-export-pgn"
                                on:click=move |_| copy_to_clipboard(session_sv.with_value(|sc| sc.borrow().export_pgn()), "PGN copied.")
                            >"Copy PGN"</button>
                            <button type="button" class="btn" on:click=download_pgn>"Download PGN"</button>
                        </div>
                        <div style="display:flex;gap:6px;margin-top:4px;">
                            <input
                                type="text"
                                class="search-input"
                                id="chess-fen-import"
                                placeholder="Paste FEN to load..."
                                prop:value=move || fen_input_sig.get()
                                on:input=move |ev| fen_input_sig.set(event_target_value(&ev))
                            />
                            <button
                                type="button"
                                class="btn"
                                id="btn-load-fen"
                                on:click=move |_| {
                                    let raw = fen_input_sig.get_untracked();
                                    let res = session_sv.with_value(|sc| sc.borrow_mut().load_fen(&raw));
                                    match res {
                                        Ok(()) => {
                                            fen_err_sig.set(None);
                                            redraw_sv.with_value(|f| f());
                                            maybe_trigger_engine();
                                        }
                                        Err(e) => fen_err_sig.set(Some(e)),
                                    }
                                }
                            >"Load"</button>
                        </div>
                        {move || fen_err_sig.get().map(|e| view! { <div style="font-size:11px;color:var(--vermilion);">{e}</div> })}
                    </div>

                    <div class="side-panel">
                        <h3>"Stockfish Notice"</h3>
                        <p style="margin:0;font-size:11px;color:var(--text-muted);">
                            "Powered by Stockfish 19 (GPL-3.0) via lazy Web Worker (single-threaded lite WASM default for universal static-host compatibility)."
                        </p>
                    </div>
                </aside>
            </div>
        </section>
    }
}
