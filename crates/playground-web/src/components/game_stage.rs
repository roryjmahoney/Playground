//! Generic responsive Canvas2D game host managing lifecycle, input normalization,
//! RAF gating (`is_realtime`), off-thread AI worker dispatch, stats/saves, mobile controls,
//! and leak-free cleanup via `BrowserCleanupBag`.

use std::cell::RefCell;
use std::rc::Rc;

use leptos::prelude::*;
use playground_core::{
    CardinalDir, Difficulty, GameCommand, GameConfig, GameEngine, GameMetadata, GameMode,
    GameModeKind, GameStatus, HudSnapshot, InputFrame, MobileControlKind, PlatformProfile,
    StageLayout,
};
use wasm_bindgen::JsCast;
use wasm_bindgen::closure::Closure;
use web_sys::{HtmlCanvasElement, KeyboardEvent, MouseEvent, TouchEvent};

use crate::ai_client::BoardAiWorkerClient;
use crate::audio::play_cue;
use crate::base_path::route_href;
use crate::cleanup::BrowserCleanupBag;
use crate::game_factory::create_game;
use crate::renderer::render_scene;
use crate::router::{Route, navigate};
use crate::storage::{
    clear_game_snapshot, has_saved_game, load_game_snapshot, now_perf_ms, now_unix_secs,
    random_seed, save_game_snapshot, save_profile,
};

#[derive(Default)]
struct InputCollector {
    keys_pressed: Vec<String>,
    keys_held: Vec<String>,
    keys_released: Vec<String>,
    pointer_pos: Option<(f64, f64)>,
    pointer_just_down: Option<(f64, f64, u8)>,
    pointer_down: bool,
    pointer_just_up: Option<(f64, f64)>,
    touches: Vec<(f64, f64)>,
    swipe: Option<CardinalDir>,
    virtual_actions: Vec<String>,
    touch_start: Option<(f64, f64)>,
}

impl InputCollector {
    fn drain(&mut self) -> InputFrame {
        InputFrame {
            keys_pressed: std::mem::take(&mut self.keys_pressed),
            keys_held: self.keys_held.clone(),
            keys_released: std::mem::take(&mut self.keys_released),
            pointer_pos: self.pointer_pos,
            pointer_just_down: self.pointer_just_down.take(),
            pointer_down: self.pointer_down,
            pointer_just_up: self.pointer_just_up.take(),
            touches: self.touches.clone(),
            swipe: self.swipe.take(),
            virtual_actions: std::mem::take(&mut self.virtual_actions),
            text_input: Vec::new(),
            now_ms: now_perf_ms(),
        }
    }
}

fn client_to_logical(
    canvas: &HtmlCanvasElement,
    client_x: f64,
    client_y: f64,
    logical_w: f64,
    logical_h: f64,
) -> (f64, f64) {
    let rect = canvas.get_bounding_client_rect();
    let rw = rect.width().max(1.0);
    let rh = rect.height().max(1.0);
    (
        ((client_x - rect.left()) / rw) * logical_w,
        ((client_y - rect.top()) / rh) * logical_h,
    )
}

#[component]
pub fn GameStage(
    meta: &'static GameMetadata,
    route_sig: RwSignal<Route>,
    profile_sig: RwSignal<PlatformProfile>,
    toast_sig: RwSignal<Vec<String>>,
) -> impl IntoView {
    let game_id = meta.id;
    let initial_profile = profile_sig.get_untracked();
    let initial_diff = initial_profile
        .per_game
        .get(game_id)
        .map(|g| g.preferred_difficulty)
        .unwrap_or(Difficulty::Normal);
    let initial_mode = if meta.modes.contains(&GameModeKind::VsComputer) {
        GameMode::VsComputer
    } else if meta.modes.contains(&GameModeKind::Local2P) {
        GameMode::Local2P
    } else {
        GameMode::Solo
    };

    let config = GameConfig {
        mode: initial_mode,
        difficulty: initial_diff,
        colorblind_assist: initial_profile.settings.colorblind_assist,
        reduced_motion: initial_profile.settings.reduced_motion,
        light_theme: initial_profile.settings.light_theme,
    };

    let engine_opt = create_game(game_id, &config, random_seed());
    let Some(engine_box) = engine_opt else {
        return view! {
            <section class="stage-page">
                <div class="breadcrumb">
                    <a href={route_href("/")} on:click=move |ev| { ev.prevent_default(); navigate(route_sig, Route::Home); }>"← All Games"</a>
                    <span>"/"</span>
                    <span>{meta.title}</span>
                </div>
                <div class="stage-main-card">
                    <h1>{meta.title}</h1>
                    <p>{format!("{} is scheduled in the upcoming implementation phase.", meta.title)}</p>
                </div>
            </section>
        }.into_any();
    };

    let canvas_ref = NodeRef::<leptos::html::Canvas>::new();
    let stage_ref = NodeRef::<leptos::html::Div>::new();

    let engine_cell: Rc<RefCell<Box<dyn GameEngine>>> = Rc::new(RefCell::new(engine_box));
    let input_cell: Rc<RefCell<InputCollector>> = Rc::new(RefCell::new(InputCollector::default()));
    let cleanup = BrowserCleanupBag::new();
    let ai_client = BoardAiWorkerClient::new();

    let hud_sig = RwSignal::new_local(HudSnapshot::default());
    let status_sig = RwSignal::new_local(engine_cell.borrow().status());
    let mode_sig = RwSignal::new_local(initial_mode);
    let diff_sig = RwSignal::new_local(initial_diff);
    let has_save_sig = RwSignal::new_local(meta.supports_save && has_saved_game(game_id));
    let fps_sig = RwSignal::new_local(0u32);
    let logical_size_cell = Rc::new(RefCell::new((640.0f64, 480.0f64)));
    let recorded_terminal = Rc::new(RefCell::new(false));
    let session_start_ms = now_perf_ms();
    let last_frame_ms = Rc::new(RefCell::new(session_start_ms));
    let ai_error_sig = RwSignal::new_local(Option::<String>::None);
    let raf_active = Rc::new(RefCell::new(false));
    let fps_counter = Rc::new(RefCell::new((0u32, now_perf_ms())));

    // Helper: flush profile toast notifications
    let push_toasts = move |new_achs: Vec<String>| {
        if !new_achs.is_empty() {
            toast_sig.update(|list| {
                for aid in new_achs {
                    let title = playground_core::ACHIEVEMENTS
                        .iter()
                        .find(|a| a.id == aid)
                        .map(|a| a.title)
                        .unwrap_or("Achievement Unlocked");
                    list.push(format!("Achievement Unlocked: {title}"));
                }
            });
        }
    };

    // Helper: record match result & sounds
    type OutcomeCbSlot = Rc<RefCell<Option<Rc<dyn Fn(playground_core::TickOutcome)>>>>;
    type UnitCbSlot = Rc<RefCell<Option<Rc<dyn Fn()>>>>;
    let handle_outcome: OutcomeCbSlot = Rc::new(RefCell::new(None));
    let pump_ai: UnitCbSlot = Rc::new(RefCell::new(None));
    let sync_render: UnitCbSlot = Rc::new(RefCell::new(None));
    let ensure_raf: UnitCbSlot = Rc::new(RefCell::new(None));

    {
        let engine_cell = engine_cell.clone();
        let logical_size_cell = logical_size_cell.clone();
        let recorded_terminal = recorded_terminal.clone();
        let sync_fn = Rc::new(move || {
            let scene = engine_cell.borrow().render();
            *logical_size_cell.borrow_mut() = (scene.width, scene.height);
            hud_sig.set(scene.hud.clone());
            let status = engine_cell.borrow().status();
            status_sig.set(status.clone());
            if let Some(canvas) = canvas_ref.get_untracked() {
                render_scene(&canvas, &scene);
            }
            if status.is_terminal() && !*recorded_terminal.borrow() {
                *recorded_terminal.borrow_mut() = true;
                clear_game_snapshot(game_id);
                has_save_sig.set(false);
                let mode = mode_sig.get_untracked();
                let diff = diff_sig.get_untracked();
                let (won, score, time_ms) = match &status {
                    GameStatus::Won { score, time_ms, .. } => (Some(true), *score, *time_ms),
                    GameStatus::Lost { score, .. } => (Some(false), *score, None),
                    GameStatus::Draw { .. } => (None, None, None),
                    _ => (None, None, None),
                };
                let mut prof = profile_sig.get_untracked();
                let achs = prof.record_match_result(
                    game_id,
                    mode == GameMode::VsComputer,
                    mode == GameMode::Local2P,
                    diff,
                    won,
                    score,
                    time_ms,
                    now_unix_secs(),
                );
                save_profile(&prof);
                profile_sig.set(prof);
                push_toasts(achs);
            } else if !status.is_terminal() {
                *recorded_terminal.borrow_mut() = false;
            }
        });
        *sync_render.borrow_mut() = Some(sync_fn);
    }

    {
        let engine_cell = engine_cell.clone();
        let ai_client = ai_client.clone();
        let sync_render = sync_render.clone();
        let handle_outcome = handle_outcome.clone();
        let pump_fn = Rc::new(move || {
            if !meta.uses_ai_worker || ai_client.is_busy() {
                return;
            }
            let pending = engine_cell.borrow().pending_ai_state();
            if let Some((diff, state_json)) = pending {
                ai_error_sig.set(None);
                let eng = engine_cell.clone();
                let sr = sync_render.clone();
                let ho = handle_outcome.clone();
                ai_client.request_move(game_id, &state_json, diff, random_seed(), move |res| {
                    match res {
                        Ok(json) => {
                            let outcome = eng.borrow_mut().apply_ai_action(&json);
                            if let Some(f) = ho.borrow().as_ref() {
                                f(outcome);
                            }
                            if let Some(s) = sr.borrow().as_ref() {
                                s();
                            }
                        }
                        Err(err) => {
                            ai_error_sig.set(Some(err));
                        }
                    }
                });
            }
        });
        *pump_ai.borrow_mut() = Some(pump_fn);
    }

    {
        let engine_cell = engine_cell.clone();
        let sync_render = sync_render.clone();
        let pump_ai = pump_ai.clone();
        let ensure_raf = ensure_raf.clone();
        let ho_fn = Rc::new(move |outcome: playground_core::TickOutcome| {
            let sound_on = profile_sig.get_untracked().settings.sound_enabled;
            for cue in outcome.sounds {
                play_cue(cue, sound_on);
            }
            if let Some(msg) = outcome.toast {
                toast_sig.update(|l| l.push(msg));
            }
            if outcome.request_save
                && meta.supports_save
                && let Some(json) = engine_cell.borrow().save_state()
            {
                save_game_snapshot(game_id, &json);
                has_save_sig.set(true);
            }
            if outcome.dirty
                && let Some(s) = sync_render.borrow().as_ref()
            {
                s();
            }
            if let Some(p) = pump_ai.borrow().as_ref() {
                p();
            }
            if let Some(r) = ensure_raf.borrow().as_ref() {
                r();
            }
        });
        *handle_outcome.borrow_mut() = Some(ho_fn);
    }

    {
        let engine_cell = engine_cell.clone();
        let input_cell = input_cell.clone();
        let cleanup_raf = cleanup.clone();
        let last_frame_ms = last_frame_ms.clone();
        let raf_active = raf_active.clone();
        let sync_render = sync_render.clone();
        let handle_outcome = handle_outcome.clone();
        let fps_counter = fps_counter.clone();

        type RafCbSlot = Rc<RefCell<Option<Closure<dyn FnMut(f64)>>>>;
        let raf_cb_holder: RafCbSlot = Rc::new(RefCell::new(None));
        let holder_for_start = raf_cb_holder.clone();
        let ensure_fn = Rc::new(move || {
            let should_run = {
                let eng = engine_cell.borrow();
                eng.is_realtime() && eng.status().is_playing()
            };
            if !should_run || *raf_active.borrow() {
                return;
            }
            *raf_active.borrow_mut() = true;
            *last_frame_ms.borrow_mut() = now_perf_ms();

            if holder_for_start.borrow().is_none() {
                let eng = engine_cell.clone();
                let inp = input_cell.clone();
                let lf = last_frame_ms.clone();
                let ra = raf_active.clone();
                let sr = sync_render.clone();
                let ho = handle_outcome.clone();
                let cl = cleanup_raf.clone();
                let holder_next = holder_for_start.clone();
                let fc = fps_counter.clone();

                let closure = Closure::<dyn FnMut(f64)>::wrap(Box::new(move |_ts: f64| {
                    let now = now_perf_ms();
                    let dt = ((now - *lf.borrow()) / 1000.0).clamp(0.0, 0.05);
                    *lf.borrow_mut() = now;

                    // FPS tracking
                    {
                        let mut c = fc.borrow_mut();
                        c.0 += 1;
                        if now - c.1 >= 500.0 {
                            fps_sig.set(((c.0 as f64) * 1000.0 / (now - c.1)) as u32);
                            c.0 = 0;
                            c.1 = now;
                        }
                    }

                    let frame = inp.borrow_mut().drain();
                    let outcome = eng.borrow_mut().tick(dt, &frame);
                    if outcome.dirty
                        && let Some(s) = sr.borrow().as_ref()
                    {
                        s();
                    }
                    if (!outcome.sounds.is_empty()
                        || outcome.request_save
                        || outcome.toast.is_some())
                        && let Some(h) = ho.borrow().as_ref()
                    {
                        let mut copy = outcome;
                        copy.dirty = false;
                        h(copy);
                    }

                    let keep = eng.borrow().is_realtime() && eng.borrow().status().is_playing();
                    if keep {
                        if let Some(win) = web_sys::window()
                            && let Some(cb) = holder_next.borrow().as_ref()
                            && let Ok(id) = win.request_animation_frame(cb.as_ref().unchecked_ref())
                        {
                            cl.set_raf(id);
                        }
                    } else {
                        *ra.borrow_mut() = false;
                    }
                }));
                *holder_for_start.borrow_mut() = Some(closure);
            }

            if let Some(win) = web_sys::window()
                && let Some(cb) = holder_for_start.borrow().as_ref()
                && let Ok(id) = win.request_animation_frame(cb.as_ref().unchecked_ref())
            {
                cleanup_raf.set_raf(id);
            }
        });
        *ensure_raf.borrow_mut() = Some(ensure_fn);
    }

    let send_command = {
        let engine_cell = engine_cell.clone();
        let ai_client = ai_client.clone();
        let handle_outcome = handle_outcome.clone();
        let sync_render = sync_render.clone();
        Rc::new(move |cmd: GameCommand| {
            if matches!(
                cmd,
                GameCommand::Restart(_)
                    | GameCommand::Undo
                    | GameCommand::SetDifficulty(_)
                    | GameCommand::SetMode(_)
            ) {
                ai_client.cancel();
            }
            let outcome = engine_cell.borrow_mut().apply_command(cmd);
            if let Some(s) = sync_render.borrow().as_ref() {
                s();
            }
            if let Some(h) = handle_outcome.borrow().as_ref() {
                let mut c = outcome;
                c.dirty = false;
                h(c);
            }
        })
    };

    let trigger_virtual = {
        let input_cell = input_cell.clone();
        let engine_cell = engine_cell.clone();
        let handle_outcome = handle_outcome.clone();
        Rc::new(move |action: &'static str| {
            {
                let mut col = input_cell.borrow_mut();
                col.virtual_actions.push(action.to_string());
            }
            let is_rt = engine_cell.borrow().is_realtime();
            if !is_rt || !engine_cell.borrow().status().is_playing() {
                let frame = input_cell.borrow_mut().drain();
                let outcome = engine_cell.borrow_mut().tick(0.0, &frame);
                if let Some(h) = handle_outcome.borrow().as_ref() {
                    h(outcome);
                }
            }
        })
    };

    let trigger_virtual_hold = {
        let input_cell = input_cell.clone();
        Rc::new(move |key: &'static str, down: bool| {
            let mut col = input_cell.borrow_mut();
            if down {
                if !col.keys_held.iter().any(|k| k == key) {
                    col.keys_held.push(key.to_string());
                }
                col.keys_pressed.push(key.to_string());
            } else {
                col.keys_held.retain(|k| k != key);
                col.keys_released.push(key.to_string());
            }
        })
    };

    // Initial mount effects: record recent open, attach keyboard listeners, periodic timer for non-realtime clocks
    {
        let cleanup = cleanup.clone();
        let engine_cell = engine_cell.clone();
        let input_cell = input_cell.clone();
        let handle_outcome = handle_outcome.clone();
        let sync_render = sync_render.clone();
        let ensure_raf = ensure_raf.clone();
        let ai_client = ai_client.clone();
        let send_cmd_cleanup = send_command.clone();

        let cleanup_effect = cleanup.clone();
        Effect::new(move |_| {
            let cleanup = cleanup_effect.clone();
            // Record open in profile
            let mut prof = profile_sig.get_untracked();
            let achs = prof.record_play_started(game_id, now_unix_secs());
            save_profile(&prof);
            profile_sig.set(prof);
            push_toasts(achs);

            if let Some(sr) = sync_render.borrow().as_ref() {
                sr();
            }
            if let Some(r) = ensure_raf.borrow().as_ref() {
                r();
            }

            if let Some(win) = web_sys::window() {
                let win_target: web_sys::EventTarget = win.clone().into();
                // Keydown
                {
                    let ic = input_cell.clone();
                    let ec = engine_cell.clone();
                    let ho = handle_outcome.clone();
                    let sc = send_cmd_cleanup.clone();
                    let cb = Closure::<dyn FnMut(KeyboardEvent)>::wrap(Box::new(
                        move |ev: KeyboardEvent| {
                            if let Some(target) = ev.target()
                                && let Some(el) = target.dyn_ref::<web_sys::Element>()
                            {
                                let tag = el.tag_name();
                                if tag == "INPUT" || tag == "TEXTAREA" || tag == "SELECT" {
                                    return;
                                }
                            }
                            let key = ev.key();
                            if matches!(
                                key.as_str(),
                                "ArrowUp" | "ArrowDown" | "ArrowLeft" | "ArrowRight" | " "
                            ) {
                                ev.prevent_default();
                            }
                            if (key == "p" || key == "P")
                                && !ev.repeat()
                                && ec.borrow().is_realtime()
                            {
                                sc(GameCommand::TogglePause);
                                return;
                            }
                            {
                                let mut col = ic.borrow_mut();
                                if !ev.repeat() {
                                    col.keys_pressed.push(key.clone());
                                }
                                if !col.keys_held.iter().any(|k| k == &key) {
                                    col.keys_held.push(key.clone());
                                }
                            }
                            if !ec.borrow().is_realtime() {
                                let frame = ic.borrow_mut().drain();
                                let outcome = ec.borrow_mut().tick(0.0, &frame);
                                if let Some(h) = ho.borrow().as_ref() {
                                    h(outcome);
                                }
                            }
                        },
                    ));
                    cleanup.add_listener(win_target.clone(), "keydown", cb);
                }
                // Keyup
                {
                    let ic = input_cell.clone();
                    let cb = Closure::<dyn FnMut(KeyboardEvent)>::wrap(Box::new(
                        move |ev: KeyboardEvent| {
                            let key = ev.key();
                            let mut col = ic.borrow_mut();
                            col.keys_held.retain(|k| k != &key);
                            col.keys_released.push(key);
                        },
                    ));
                    cleanup.add_listener(win_target, "keyup", cb);
                }

                // Lightweight 250ms ticker solely for non-realtime game timers (Minesweeper/Sudoku/Memory/Reaction)
                if !engine_cell.borrow().is_realtime() {
                    let ec = engine_cell.clone();
                    let sr = sync_render.clone();
                    let cb = Closure::<dyn FnMut()>::wrap(Box::new(move || {
                        if ec.borrow().status().is_playing() {
                            let out = ec.borrow_mut().tick(0.25, &InputFrame::default());
                            if out.dirty
                                && let Some(s) = sr.borrow().as_ref()
                            {
                                s();
                            }
                        }
                    }));
                    if let Ok(id) = win.set_interval_with_callback_and_timeout_and_arguments_0(
                        cb.as_ref().unchecked_ref(),
                        250,
                    ) {
                        cleanup.add_interval(id);
                    }
                    cb.forget();
                }
            }
        });

        let cleanup_sv = StoredValue::new_local(cleanup.clone());
        let ai_sv = StoredValue::new_local(ai_client.clone());
        on_cleanup(move || {
            ai_sv.with_value(|c| c.cancel());
            cleanup_sv.with_value(|c| c.dispose());
            let elapsed_secs = ((now_perf_ms() - session_start_ms) / 1000.0).max(0.0);
            if elapsed_secs >= 1.0 {
                let mut prof = profile_sig.get_untracked();
                let _ = prof.add_playtime(game_id, elapsed_secs, now_unix_secs());
                save_profile(&prof);
                profile_sig.set(prof);
            }
        });
    }

    // Canvas mouse/touch handlers
    let on_pointer_down = {
        let input_cell = input_cell.clone();
        let engine_cell = engine_cell.clone();
        let logical_size_cell = logical_size_cell.clone();
        let handle_outcome = handle_outcome.clone();
        move |ev: MouseEvent| {
            ev.prevent_default();
            let Some(canvas) = canvas_ref.get_untracked() else {
                return;
            };
            let (lw, lh) = *logical_size_cell.borrow();
            let pos =
                client_to_logical(&canvas, ev.client_x() as f64, ev.client_y() as f64, lw, lh);
            let btn = ev.button() as u8;
            {
                let mut col = input_cell.borrow_mut();
                col.pointer_pos = Some(pos);
                col.pointer_just_down = Some((pos.0, pos.1, btn));
                col.pointer_down = true;
            }
            if !engine_cell.borrow().is_realtime() || !engine_cell.borrow().status().is_playing() {
                let frame = input_cell.borrow_mut().drain();
                let out = engine_cell.borrow_mut().tick(0.0, &frame);
                if let Some(h) = handle_outcome.borrow().as_ref() {
                    h(out);
                }
            }
        }
    };

    let on_pointer_move = {
        let input_cell = input_cell.clone();
        let logical_size_cell = logical_size_cell.clone();
        move |ev: MouseEvent| {
            let Some(canvas) = canvas_ref.get_untracked() else {
                return;
            };
            let (lw, lh) = *logical_size_cell.borrow();
            let pos =
                client_to_logical(&canvas, ev.client_x() as f64, ev.client_y() as f64, lw, lh);
            input_cell.borrow_mut().pointer_pos = Some(pos);
        }
    };

    let on_pointer_up = {
        let input_cell = input_cell.clone();
        let logical_size_cell = logical_size_cell.clone();
        move |ev: MouseEvent| {
            let Some(canvas) = canvas_ref.get_untracked() else {
                return;
            };
            let (lw, lh) = *logical_size_cell.borrow();
            let pos =
                client_to_logical(&canvas, ev.client_x() as f64, ev.client_y() as f64, lw, lh);
            let mut col = input_cell.borrow_mut();
            col.pointer_down = false;
            col.pointer_just_up = Some(pos);
        }
    };

    let on_touch_start = {
        let input_cell = input_cell.clone();
        let engine_cell = engine_cell.clone();
        let logical_size_cell = logical_size_cell.clone();
        let handle_outcome = handle_outcome.clone();
        move |ev: TouchEvent| {
            let Some(canvas) = canvas_ref.get_untracked() else {
                return;
            };
            let (lw, lh) = *logical_size_cell.borrow();
            let list = ev.touches();
            let mut pts = Vec::new();
            for i in 0..list.length() {
                if let Some(t) = list.get(i) {
                    pts.push(client_to_logical(
                        &canvas,
                        t.client_x() as f64,
                        t.client_y() as f64,
                        lw,
                        lh,
                    ));
                }
            }
            if let Some(&first) = pts.first() {
                let mut col = input_cell.borrow_mut();
                col.touches = pts;
                col.touch_start = Some(first);
                col.pointer_pos = Some(first);
                col.pointer_just_down = Some((first.0, first.1, 0));
                col.pointer_down = true;
            }
            if !engine_cell.borrow().is_realtime() {
                let frame = input_cell.borrow_mut().drain();
                let out = engine_cell.borrow_mut().tick(0.0, &frame);
                if let Some(h) = handle_outcome.borrow().as_ref() {
                    h(out);
                }
            }
        }
    };

    let on_touch_move = {
        let input_cell = input_cell.clone();
        let logical_size_cell = logical_size_cell.clone();
        move |ev: TouchEvent| {
            if let Some(canvas) = canvas_ref.get_untracked() {
                ev.prevent_default();
                let (lw, lh) = *logical_size_cell.borrow();
                let list = ev.touches();
                let mut pts = Vec::new();
                for i in 0..list.length() {
                    if let Some(t) = list.get(i) {
                        pts.push(client_to_logical(
                            &canvas,
                            t.client_x() as f64,
                            t.client_y() as f64,
                            lw,
                            lh,
                        ));
                    }
                }
                let mut col = input_cell.borrow_mut();
                if let Some(&first) = pts.first() {
                    col.pointer_pos = Some(first);
                }
                col.touches = pts;
            }
        }
    };

    let on_touch_end = {
        let input_cell = input_cell.clone();
        let engine_cell = engine_cell.clone();
        let logical_size_cell = logical_size_cell.clone();
        let handle_outcome = handle_outcome.clone();
        move |ev: TouchEvent| {
            let Some(canvas) = canvas_ref.get_untracked() else {
                return;
            };
            let (lw, lh) = *logical_size_cell.borrow();
            let list = ev.touches();
            let mut pts = Vec::new();
            for i in 0..list.length() {
                if let Some(t) = list.get(i) {
                    pts.push(client_to_logical(
                        &canvas,
                        t.client_x() as f64,
                        t.client_y() as f64,
                        lw,
                        lh,
                    ));
                }
            }
            let changed = ev.changed_touches();
            let mut maybe_swipe = None;
            if let Some(t) = changed.get(0) {
                let end =
                    client_to_logical(&canvas, t.client_x() as f64, t.client_y() as f64, lw, lh);
                let mut col = input_cell.borrow_mut();
                if let Some(start) = col.touch_start.take() {
                    let dx = end.0 - start.0;
                    let dy = end.1 - start.1;
                    if dx.abs().max(dy.abs()) > 26.0 {
                        maybe_swipe = Some(if dx.abs() > dy.abs() {
                            if dx > 0.0 {
                                CardinalDir::Right
                            } else {
                                CardinalDir::Left
                            }
                        } else if dy > 0.0 {
                            CardinalDir::Down
                        } else {
                            CardinalDir::Up
                        });
                    }
                }
                col.pointer_just_up = Some(end);
                col.pointer_down = !pts.is_empty();
                col.touches = pts;
                if let Some(sw) = maybe_swipe {
                    col.swipe = Some(sw);
                }
            }
            if maybe_swipe.is_some() && !engine_cell.borrow().is_realtime() {
                let frame = input_cell.borrow_mut().drain();
                let out = engine_cell.borrow_mut().tick(0.0, &frame);
                if let Some(h) = handle_outcome.borrow().as_ref() {
                    h(out);
                }
            }
        }
    };

    let layout_class = match meta.stage_layout {
        StageLayout::ArcadeCabinet => "stage-layout layout-arcade",
        StageLayout::BoardTable => "stage-layout layout-board",
        StageLayout::PuzzleDesk => "stage-layout layout-puzzle",
        StageLayout::PrecisionInstrument => "stage-layout layout-instrument",
    };

    let cmd_sv = StoredValue::new_local(send_command.clone());
    let engine_sv = StoredValue::new_local(engine_cell.clone());
    let sync_sv = StoredValue::new_local(sync_render.clone());
    let pump_sv = StoredValue::new_local(pump_ai.clone());

    let personal_best = Memo::new(move |_| {
        let p = profile_sig.get();
        p.per_game.get(game_id).and_then(|g| g.high_score)
    });
    let show_fps = Memo::new(move |_| profile_sig.get().settings.show_fps);
    let is_fav = Memo::new(move |_| profile_sig.get().favorites.contains(game_id));
    let is_realtime = engine_cell.borrow().is_realtime();

    view! {
        <section class="stage-page" id={format!("stage-{game_id}")}>
            <div class="stage-topbar">
                <div>
                    <div class="breadcrumb">
                        <a href={route_href("/")} on:click=move |ev| { ev.prevent_default(); navigate(route_sig, Route::Home); }>"Playground"</a>
                        <span>"/"</span>
                        <a
                            href={route_href(&format!("/category/{}", meta.category.slug()))}
                            on:click=move |ev| { ev.prevent_default(); navigate(route_sig, Route::Category(meta.category)); }
                        >{meta.category.label()}</a>
                        <span>"/"</span>
                        <span>{meta.title}</span>
                    </div>
                    <div class="stage-title-row">
                        <h1 id="game-title">{meta.title}</h1>
                        <span class="meta-tag">{meta.category.label()}</span>
                    </div>
                </div>
                <div class="toolbar-group">
                    <button
                        type="button"
                        class=move || if is_fav.get() { "btn btn-active" } else { "btn" }
                        on:click=move |_| {
                            let mut next = profile_sig.get_untracked();
                            let _ = next.toggle_favorite(game_id, now_unix_secs());
                            save_profile(&next);
                            profile_sig.set(next);
                        }
                    >{move || if is_fav.get() { "★ Favorited" } else { "☆ Favorite" }}</button>
                    <button
                        type="button"
                        class="btn"
                        id="btn-fullscreen"
                        on:click=move |_| {
                            if let Some(el) = stage_ref.get_untracked() {
                                let _ = el.request_fullscreen();
                            }
                        }
                    >"Fullscreen"</button>
                </div>
            </div>

            <div class={layout_class}>
                <div class="stage-main-card" node_ref=stage_ref>
                    <div class="stage-toolbar">
                        <div class="toolbar-group">
                            {if meta.modes.len() > 1 {
                                view! {
                                    <select
                                        id="mode-select"
                                        class="select-field"
                                        aria-label="Game mode"
                                        on:change=move |ev| {
                                            let val = event_target_value(&ev);
                                            let m = if val == "2p" { GameMode::Local2P } else { GameMode::VsComputer };
                                            mode_sig.set(m);
                                            cmd_sv.with_value(|f| f(GameCommand::SetMode(m)));
                                        }
                                    >
                                        <option value="ai" selected=move || mode_sig.get() == GameMode::VsComputer>"Vs AI"</option>
                                        <option value="2p" selected=move || mode_sig.get() == GameMode::Local2P>"Local 2P"</option>
                                    </select>
                                }.into_any()
                            } else {
                                view! { <span></span> }.into_any()
                            }}

                            {if meta.supports_difficulty {
                                view! {
                                    <select
                                        id="difficulty-select"
                                        class="select-field"
                                        aria-label="Difficulty"
                                        on:change=move |ev| {
                                            let d = Difficulty::parse_slug(&event_target_value(&ev));
                                            diff_sig.set(d);
                                            cmd_sv.with_value(|f| f(GameCommand::SetDifficulty(d)));
                                        }
                                    >
                                        <option value="easy" selected=move || diff_sig.get() == Difficulty::Easy>"Easy"</option>
                                        <option value="normal" selected=move || diff_sig.get() == Difficulty::Normal>"Normal"</option>
                                        <option value="hard" selected=move || diff_sig.get() == Difficulty::Hard>"Hard"</option>
                                        <option value="expert" selected=move || diff_sig.get() == Difficulty::Expert>"Expert"</option>
                                    </select>
                                }.into_any()
                            } else {
                                view! { <span></span> }.into_any()
                            }}

                            {move || {
                                let snap = hud_sig.get();
                                if snap.variants.is_empty() {
                                    view! { <span></span> }.into_any()
                                } else {
                                    let active = snap.active_variant.unwrap_or_default();
                                    view! {
                                        <select
                                            id="variant-select"
                                            class="select-field"
                                            aria-label={snap.variant_label.unwrap_or_else(|| "Variant".to_string())}
                                            on:change=move |ev| {
                                                let v = format!("variant:{}", event_target_value(&ev));
                                                cmd_sv.with_value(|f| f(GameCommand::Custom(v)));
                                            }
                                        >
                                            {snap.variants.into_iter().map(|(vid, vlabel)| {
                                                let sel = vid == active;
                                                view! { <option value={vid} selected=sel>{vlabel}</option> }
                                            }).collect_view()}
                                        </select>
                                    }.into_any()
                                }
                            }}
                        </div>

                        <div class="toolbar-group">
                            {move || {
                                let snap = hud_sig.get();
                                snap.extra_actions.into_iter().map(|act| {
                                    let aid = act.id.clone();
                                    let cls = if act.active { "btn btn-active" } else { "btn" };
                                    view! {
                                        <button
                                            type="button"
                                            id={format!("action-{}", act.id)}
                                            class={cls}
                                            disabled=act.disabled
                                            on:click=move |_| {
                                                let id_c = aid.clone();
                                                cmd_sv.with_value(|f| f(GameCommand::Custom(id_c)));
                                            }
                                        >{act.label}</button>
                                    }
                                }).collect_view()
                            }}
                            {if meta.supports_undo {
                                view! {
                                    <button
                                        type="button"
                                        id="btn-undo"
                                        class="btn"
                                        disabled=move || !hud_sig.get().can_undo
                                        on:click=move |_| cmd_sv.with_value(|f| f(GameCommand::Undo))
                                    >"Undo"</button>
                                }.into_any()
                            } else {
                                view! { <span></span> }.into_any()
                            }}
                            {if game_id == "sudoku" {
                                view! {
                                    <button
                                        type="button"
                                        id="btn-hint"
                                        class="btn"
                                        on:click=move |_| cmd_sv.with_value(|f| f(GameCommand::Hint))
                                    >"Hint"</button>
                                }.into_any()
                            } else {
                                view! { <span></span> }.into_any()
                            }}
                            {if is_realtime {
                                view! {
                                    <button
                                        type="button"
                                        id="btn-pause"
                                        class="btn"
                                        on:click=move |_| cmd_sv.with_value(|f| f(GameCommand::TogglePause))
                                    >{move || if matches!(status_sig.get(), GameStatus::Paused) { "Resume" } else { "Pause" }}</button>
                                }.into_any()
                            } else {
                                view! { <span></span> }.into_any()
                            }}
                            <button
                                type="button"
                                id="btn-restart"
                                class="btn"
                                on:click=move |_| {
                                    clear_game_snapshot(game_id);
                                    has_save_sig.set(false);
                                    cmd_sv.with_value(|f| f(GameCommand::Restart(random_seed())));
                                }
                            >"Restart"</button>
                            {move || if has_save_sig.get() && matches!(status_sig.get(), GameStatus::Ready) {
                                view! {
                                    <button
                                        type="button"
                                        id="btn-resume-save"
                                        class="btn btn-active"
                                        on:click=move |_| {
                                            if let Some(json) = load_game_snapshot(game_id) {
                                                let loaded = engine_sv.with_value(|ec| ec.borrow_mut().load_state(&json));
                                                if loaded {
                                                    sync_sv.with_value(|sr| {
                                                        if let Some(s) = sr.borrow().as_ref() { s(); }
                                                    });
                                                    pump_sv.with_value(|pa| {
                                                        if let Some(p) = pa.borrow().as_ref() { p(); }
                                                    });
                                                    toast_sig.update(|l| l.push("Saved game restored.".to_string()));
                                                }
                                            }
                                        }
                                    >"Resume Save"</button>
                                }.into_any()
                            } else {
                                view! { <span></span> }.into_any()
                            }}
                        </div>
                    </div>

                    <div class="hud-strip">
                        {move || hud_sig.get().metrics.into_iter().map(|m| {
                            view! {
                                <div class="hud-metric">
                                    <span class="hud-label">{m.label}</span>
                                    <span class="hud-value">{m.value}</span>
                                </div>
                            }
                        }).collect_view()}
                        {move || personal_best.get().map(|hs| view! {
                            <div class="hud-metric">
                                <span class="hud-label">"Best"</span>
                                <span class="hud-value">{hs.to_string()}</span>
                            </div>
                        })}
                        {move || if show_fps.get() && is_realtime {
                            view! {
                                <div class="hud-metric">
                                    <span class="hud-label">"FPS"</span>
                                    <span class="hud-value">{move || fps_sig.get().to_string()}</span>
                                </div>
                            }.into_any()
                        } else {
                            view! { <span></span> }.into_any()
                        }}
                    </div>

                    {move || {
                        let snap = hud_sig.get();
                        let banner = ai_error_sig.get()
                            .map(|e| (format!("AI notice: {e}"), false))
                            .or_else(|| snap.turn_label.map(|t| (t, snap.ai_thinking)))
                            .or_else(|| snap.status_banner.map(|s| (s, snap.ai_thinking)));
                        banner.map(|(txt, thinking)| view! {
                            <div class=if thinking { "banner-line thinking" } else { "banner-line" } id="status-banner">
                                <span>{txt}</span>
                                {if thinking { view! { <span>"Thinking..."</span> }.into_any() } else { view! { <span></span> }.into_any() }}
                            </div>
                        })
                    }}

                    <div class="canvas-frame">
                        <canvas
                            node_ref=canvas_ref
                            id="game-canvas"
                            class="game-canvas"
                            on:mousedown=on_pointer_down
                            on:mousemove=on_pointer_move
                            on:mouseup=on_pointer_up
                            on:contextmenu=move |ev: MouseEvent| ev.prevent_default()
                            on:touchstart=on_touch_start
                            on:touchmove=on_touch_move
                            on:touchend=on_touch_end
                        />

                        {move || {
                            match status_sig.get() {
                                GameStatus::Ready if is_realtime => view! {
                                    <div class="stage-overlay" id="overlay-ready">
                                        <div class="overlay-panel">
                                            <h2>{meta.title}</h2>
                                            <p>{meta.tagline}</p>
                                            <div class="overlay-actions">
                                                <button
                                                    type="button"
                                                    id="btn-start"
                                                    class="btn btn-primary"
                                                    on:click=move |_| cmd_sv.with_value(|f| f(GameCommand::Start))
                                                >"Play Now"</button>
                                            </div>
                                        </div>
                                    </div>
                                }.into_any(),
                                GameStatus::Paused => view! {
                                    <div class="stage-overlay" id="overlay-paused">
                                        <div class="overlay-panel">
                                            <h2>"Paused"</h2>
                                            <div class="overlay-actions">
                                                <button
                                                    type="button"
                                                    class="btn btn-primary"
                                                    on:click=move |_| cmd_sv.with_value(|f| f(GameCommand::Resume))
                                                >"Resume"</button>
                                                <button
                                                    type="button"
                                                    class="btn"
                                                    on:click=move |_| cmd_sv.with_value(|f| f(GameCommand::Restart(random_seed())))
                                                >"Restart"</button>
                                            </div>
                                        </div>
                                    </div>
                                }.into_any(),
                                GameStatus::Won { summary, score, .. } => view! {
                                    <div class="stage-overlay" id="overlay-gameover">
                                        <div class="overlay-panel">
                                            <h2 style="color:var(--jade);">"Victory"</h2>
                                            <p>{summary}</p>
                                            {score.map(|s| view! { <p style="font-weight:700;color:var(--text);">{format!("Score: {s}")}</p> })}
                                            <div class="overlay-actions">
                                                <button
                                                    type="button"
                                                    id="btn-play-again"
                                                    class="btn btn-primary"
                                                    on:click=move |_| cmd_sv.with_value(|f| f(GameCommand::Restart(random_seed())))
                                                >"Play Again"</button>
                                            </div>
                                        </div>
                                    </div>
                                }.into_any(),
                                GameStatus::Lost { summary, score } => view! {
                                    <div class="stage-overlay" id="overlay-gameover">
                                        <div class="overlay-panel">
                                            <h2 style="color:var(--vermilion);">"Game Over"</h2>
                                            <p>{summary}</p>
                                            {score.map(|s| view! { <p style="font-weight:700;color:var(--text);">{format!("Score: {s}")}</p> })}
                                            <div class="overlay-actions">
                                                <button
                                                    type="button"
                                                    id="btn-play-again"
                                                    class="btn btn-primary"
                                                    on:click=move |_| cmd_sv.with_value(|f| f(GameCommand::Restart(random_seed())))
                                                >"Play Again"</button>
                                            </div>
                                        </div>
                                    </div>
                                }.into_any(),
                                GameStatus::Draw { summary } => view! {
                                    <div class="stage-overlay" id="overlay-gameover">
                                        <div class="overlay-panel">
                                            <h2>"Draw"</h2>
                                            <p>{summary}</p>
                                            <div class="overlay-actions">
                                                <button
                                                    type="button"
                                                    id="btn-play-again"
                                                    class="btn btn-primary"
                                                    on:click=move |_| cmd_sv.with_value(|f| f(GameCommand::Restart(random_seed())))
                                                >"Play Again"</button>
                                            </div>
                                        </div>
                                    </div>
                                }.into_any(),
                                _ => view! { <span></span> }.into_any(),
                            }
                        }}
                    </div>

                    {render_mobile_dock(meta.mobile_controls, trigger_virtual, trigger_virtual_hold)}
                </div>

                <aside class="stage-sidebar">
                    <div class="side-panel">
                        <h3>"Controls"</h3>
                        <ul class="control-list">
                            {meta.controls_desktop.iter().map(|(k, v)| view! {
                                <li>
                                    <span class="key-cap">{*k}</span>
                                    <span>{*v}</span>
                                </li>
                            }).collect_view()}
                        </ul>
                        <p style="margin:4px 0 0;font-size:12px;color:var(--text-muted);">{format!("Touch: {}", meta.controls_mobile)}</p>
                    </div>
                    <div class="side-panel">
                        <h3>"How to Play"</h3>
                        <ul class="rules-list">
                            {meta.rules_summary.iter().map(|r| view! { <li>{*r}</li> }).collect_view()}
                        </ul>
                    </div>
                </aside>
            </div>
        </section>
    }.into_any()
}

fn render_mobile_dock(
    kind: MobileControlKind,
    tap: Rc<dyn Fn(&'static str)>,
    hold: Rc<dyn Fn(&'static str, bool)>,
) -> impl IntoView {
    match kind {
        MobileControlKind::None | MobileControlKind::DualPaddle => view! { <div></div> }.into_any(),
        MobileControlKind::Dpad => {
            let t1 = tap.clone();
            let t2 = tap.clone();
            let t3 = tap.clone();
            let t4 = tap.clone();
            view! {
                <div class="mobile-dock">
                    <div class="dpad-grid">
                        <span></span>
                        <button type="button" class="touch-btn" aria-label="Up" on:click=move |_| t1("up")>"▲"</button>
                        <span></span>
                        <button type="button" class="touch-btn" aria-label="Left" on:click=move |_| t2("left")>"◄"</button>
                        <button type="button" class="touch-btn" aria-label="Down" on:click=move |_| t3("down")>"▼"</button>
                        <button type="button" class="touch-btn" aria-label="Right" on:click=move |_| t4("right")>"►"</button>
                    </div>
                </div>
            }.into_any()
        }
        MobileControlKind::FallingBlocks => {
            let t1 = tap.clone();
            let t2 = tap.clone();
            let t3 = tap.clone();
            let t4 = tap.clone();
            let t5 = tap.clone();
            let t6 = tap.clone();
            view! {
                <div class="mobile-dock">
                    <div class="touch-strip">
                        <button type="button" class="touch-btn" on:click=move |_| t1("left")>"◄"</button>
                        <button type="button" class="touch-btn" on:click=move |_| t2("rotate_ccw")>"↺"</button>
                        <button type="button" class="touch-btn" on:click=move |_| t3("rotate_cw")>"↻"</button>
                        <button type="button" class="touch-btn" on:click=move |_| t4("right")>"►"</button>
                        <button type="button" class="touch-btn" on:click=move |_| t5("drop")>"Drop"</button>
                        <button type="button" class="touch-btn" on:click=move |_| t6("hold")>"Hold"</button>
                    </div>
                </div>
            }.into_any()
        }
        MobileControlKind::Spaceship => {
            let h1 = hold.clone();
            let h2 = hold.clone();
            let h3 = hold.clone();
            let h4 = hold.clone();
            let h5 = hold.clone();
            let h6 = hold.clone();
            let h7 = hold.clone();
            let h8 = hold.clone();
            let h9 = hold.clone();
            let t1 = tap.clone();
            view! {
                <div class="mobile-dock">
                    <div class="touch-strip">
                        <button type="button" class="touch-btn" on:pointerdown=move |_| h1("ArrowLeft", true) on:pointerup=move |_| h2("ArrowLeft", false) on:pointerleave=move |_| h9("ArrowLeft", false)>"↺"</button>
                        <button type="button" class="touch-btn" on:pointerdown=move |_| h3("ArrowRight", true) on:pointerup=move |_| h4("ArrowRight", false)>"↻"</button>
                        <button type="button" class="touch-btn" on:pointerdown=move |_| h5("ArrowUp", true) on:pointerup=move |_| h6("ArrowUp", false)>"Thrust"</button>
                        <button type="button" class="touch-btn" on:pointerdown=move |_| h7(" ", true) on:pointerup=move |_| h8(" ", false)>"Fire"</button>
                        <button type="button" class="touch-btn" on:click=move |_| t1("dash")>"Dash"</button>
                    </div>
                </div>
            }.into_any()
        }
        MobileControlKind::Shooter => {
            let h1 = hold.clone();
            let h2 = hold.clone();
            let h3 = hold.clone();
            let h4 = hold.clone();
            let h5 = hold.clone();
            let h6 = hold.clone();
            view! {
                <div class="mobile-dock">
                    <div class="touch-strip">
                        <button type="button" class="touch-btn" on:pointerdown=move |_| h1("ArrowLeft", true) on:pointerup=move |_| h2("ArrowLeft", false)>"◄ Left"</button>
                        <button type="button" class="touch-btn" on:pointerdown=move |_| h3(" ", true) on:pointerup=move |_| h4(" ", false)>"Fire"</button>
                        <button type="button" class="touch-btn" on:pointerdown=move |_| h5("ArrowRight", true) on:pointerup=move |_| h6("ArrowRight", false)>"Right ►"</button>
                    </div>
                </div>
            }.into_any()
        }
        MobileControlKind::Runner => {
            let h1 = hold.clone();
            let h2 = hold.clone();
            let t1 = tap.clone();
            view! {
                <div class="mobile-dock">
                    <div class="touch-strip">
                        <button type="button" class="touch-btn" on:pointerdown=move |_| h1("ArrowDown", true) on:pointerup=move |_| h2("ArrowDown", false)>"Duck"</button>
                        <button type="button" class="touch-btn btn-primary" on:click=move |_| t1("jump")>"Jump"</button>
                    </div>
                </div>
            }.into_any()
        }
        MobileControlKind::Orbital => {
            let t1 = tap.clone();
            let t2 = tap.clone();
            let t3 = tap.clone();
            let t4 = tap.clone();
            view! {
                <div class="mobile-dock">
                    <div class="touch-strip">
                        <button type="button" class="touch-btn" on:click=move |_| t1("down")>"Inner"</button>
                        <button type="button" class="touch-btn" on:click=move |_| t2("up")>"Outer"</button>
                        <button type="button" class="touch-btn" on:click=move |_| t3("left")>"Brake"</button>
                        <button type="button" class="touch-btn btn-primary" on:click=move |_| t4("right")>"Boost"</button>
                    </div>
                </div>
            }.into_any()
        }
    }
}
