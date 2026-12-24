//! Real Stockfish 19 UCI Web Worker controller with progressive engine waterfall
//! (multithreaded lite -> universal single-threaded lite -> asm.js fallback).

use std::cell::RefCell;
use std::rc::Rc;

use playground_core::Difficulty;
use wasm_bindgen::JsCast;
use wasm_bindgen::closure::Closure;
use web_sys::{ErrorEvent, MessageEvent, Worker};

use crate::base_path::asset_url;

#[derive(Debug, Clone, Default)]
pub struct StockfishEval {
    pub depth: u32,
    /// Centipawns from White's perspective (or None if mate).
    pub cp_white: Option<i32>,
    /// Moves to mate from White's perspective (positive = White mates).
    pub mate_white: Option<i32>,
    pub pv: String,
    pub best_move: Option<String>,
    pub engine_flavor: String,
}

impl StockfishEval {
    pub fn display_score(&self) -> String {
        if let Some(m) = self.mate_white {
            if m > 0 {
                format!("M{m}")
            } else {
                format!("-M{}", m.abs())
            }
        } else if let Some(cp) = self.cp_white {
            format!("{:+.2}", (cp as f64) / 100.0)
        } else {
            "—".to_string()
        }
    }

    pub fn white_bar_percent(&self) -> f64 {
        if let Some(m) = self.mate_white {
            return if m > 0 { 98.0 } else { 2.0 };
        }
        if let Some(cp) = self.cp_white {
            let clamped = (cp as f64).clamp(-900.0, 900.0);
            50.0 + 48.0 * (clamped / 350.0).tanh()
        } else {
            50.0
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EngineStatus {
    Idle,
    Loading,
    Ready,
    Searching,
    Failed,
}

#[derive(Clone)]
pub enum StockfishEvent {
    Status(EngineStatus, String),
    Eval(StockfishEval),
    BestMove(String),
}

struct Inner {
    worker: Option<Worker>,
    status: EngineStatus,
    flavor_idx: usize,
    flavors: Vec<(&'static str, String)>,
    side_is_white: bool,
    current_eval: StockfishEval,
    pending_cmd: Option<(String, Option<Difficulty>, bool)>, // (fen, diff_for_move, analysis_only)
    search_token: u32,
    on_event: Rc<dyn Fn(StockfishEvent)>,
    _on_msg: Option<Closure<dyn FnMut(MessageEvent)>>,
    _on_err: Option<Closure<dyn FnMut(ErrorEvent)>>,
}

#[derive(Clone)]
pub struct StockfishController {
    inner: Rc<RefCell<Inner>>,
}

impl StockfishController {
    pub fn new(low_resource: bool, on_event: impl Fn(StockfishEvent) + 'static) -> Self {
        let is_isolated = web_sys::window()
            .and_then(|w| js_sys::Reflect::get(&w, &"crossOriginIsolated".into()).ok())
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        let is_mobile = web_sys::window()
            .and_then(|w| w.inner_width().ok())
            .and_then(|v| v.as_f64())
            .is_some_and(|w| w < 720.0);

        let mut flavors = Vec::new();
        if !low_resource && !is_mobile && is_isolated {
            flavors.push((
                "Stockfish 19 Lite (Threaded)",
                asset_url("stockfish/stockfish-19-lite.js"),
            ));
        }
        flavors.push((
            "Stockfish 19 Lite (Single)",
            asset_url("stockfish/stockfish-19-lite-single.js"),
        ));
        flavors.push((
            "Stockfish 19 ASM.js Fallback",
            asset_url("stockfish/stockfish-19-asm.js"),
        ));

        Self {
            inner: Rc::new(RefCell::new(Inner {
                worker: None,
                status: EngineStatus::Idle,
                flavor_idx: 0,
                flavors,
                side_is_white: true,
                current_eval: StockfishEval::default(),
                pending_cmd: None,
                search_token: 0,
                on_event: Rc::new(on_event),
                _on_msg: None,
                _on_err: None,
            })),
        }
    }

    pub fn ensure_started(&self) {
        let should_spawn = {
            let inner = self.inner.borrow();
            inner.worker.is_none() && inner.flavor_idx < inner.flavors.len()
        };
        if should_spawn {
            self.spawn_current_flavor();
        }
    }

    fn spawn_current_flavor(&self) {
        let (label, url, on_event) = {
            let mut inner = self.inner.borrow_mut();
            if inner.flavor_idx >= inner.flavors.len() {
                inner.status = EngineStatus::Failed;
                let cb = inner.on_event.clone();
                drop(inner);
                cb(StockfishEvent::Status(
                    EngineStatus::Failed,
                    "Stockfish unavailable".to_string(),
                ));
                return;
            }
            let (l, u) = inner.flavors[inner.flavor_idx].clone();
            inner.status = EngineStatus::Loading;
            inner.current_eval.engine_flavor = l.to_string();
            (l, u, inner.on_event.clone())
        };

        on_event(StockfishEvent::Status(
            EngineStatus::Loading,
            format!("Loading {label}..."),
        ));

        let Ok(worker) = Worker::new(&url) else {
            self.fallback_next_flavor();
            return;
        };

        let self_msg = self.clone();
        let on_msg = Closure::<dyn FnMut(MessageEvent)>::wrap(Box::new(move |ev: MessageEvent| {
            let text = ev.data().as_string().unwrap_or_default();
            self_msg.handle_uci_line(&text);
        }));

        let self_err = self.clone();
        let on_err = Closure::<dyn FnMut(ErrorEvent)>::wrap(Box::new(move |_ev: ErrorEvent| {
            self_err.fallback_next_flavor();
        }));

        worker.set_onmessage(Some(on_msg.as_ref().unchecked_ref()));
        worker.set_onerror(Some(on_err.as_ref().unchecked_ref()));
        let _ = worker.post_message(&"uci".into());

        let mut inner = self.inner.borrow_mut();
        inner.worker = Some(worker);
        inner._on_msg = Some(on_msg);
        inner._on_err = Some(on_err);
    }

    fn fallback_next_flavor(&self) {
        {
            let mut inner = self.inner.borrow_mut();
            if let Some(w) = inner.worker.take() {
                w.terminate();
            }
            inner._on_msg = None;
            inner._on_err = None;
            inner.flavor_idx += 1;
        }
        self.spawn_current_flavor();
    }

    fn handle_uci_line(&self, line: &str) {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            return;
        }

        if trimmed == "uciok" {
            let w_opt = self.inner.borrow().worker.clone();
            if let Some(w) = w_opt {
                let _ = w.post_message(&"setoption name Hash value 16".into());
                let _ = w.post_message(&"isready".into());
            }
            return;
        }

        if trimmed == "readyok" {
            let (label, pending, on_event) = {
                let mut inner = self.inner.borrow_mut();
                inner.status = EngineStatus::Ready;
                let label = inner
                    .flavors
                    .get(inner.flavor_idx)
                    .map(|(l, _)| (*l).to_string())
                    .unwrap_or_else(|| "Stockfish 19".to_string());
                let pending = inner.pending_cmd.take();
                (label, pending, inner.on_event.clone())
            };
            on_event(StockfishEvent::Status(EngineStatus::Ready, label));
            if let Some((fen, diff, analysis)) = pending {
                if analysis {
                    self.analyze_fen(&fen, diff.unwrap_or(Difficulty::Hard));
                } else {
                    self.request_best_move(&fen, diff.unwrap_or(Difficulty::Normal));
                }
            }
            return;
        }

        if trimmed.starts_with("info ") && trimmed.contains(" score ") {
            let mut ev_opt = None;
            {
                let mut inner = self.inner.borrow_mut();
                let side_sign = if inner.side_is_white { 1 } else { -1 };
                let tokens: Vec<&str> = trimmed.split_whitespace().collect();
                let mut i = 0;
                while i < tokens.len() {
                    match tokens[i] {
                        "depth" if i + 1 < tokens.len() => {
                            if let Ok(d) = tokens[i + 1].parse::<u32>() {
                                inner.current_eval.depth = d;
                            }
                            i += 1;
                        }
                        "score" if i + 2 < tokens.len() => {
                            if tokens[i + 1] == "cp" {
                                if let Ok(v) = tokens[i + 2].parse::<i32>() {
                                    inner.current_eval.cp_white = Some(v * side_sign);
                                    inner.current_eval.mate_white = None;
                                }
                            } else if tokens[i + 1] == "mate"
                                && let Ok(m) = tokens[i + 2].parse::<i32>()
                            {
                                inner.current_eval.mate_white = Some(m * side_sign);
                                inner.current_eval.cp_white = None;
                            }
                            i += 2;
                        }
                        "pv" => {
                            inner.current_eval.pv = tokens[i + 1..]
                                .iter()
                                .take(6)
                                .copied()
                                .collect::<Vec<_>>()
                                .join(" ");
                            if let Some(first) = tokens.get(i + 1) {
                                inner.current_eval.best_move = Some((*first).to_string());
                            }
                            break;
                        }
                        _ => {}
                    }
                    i += 1;
                }
                if inner.current_eval.depth > 0 {
                    ev_opt = Some(inner.current_eval.clone());
                }
            }
            if let Some(eval) = ev_opt {
                let cb = self.inner.borrow().on_event.clone();
                cb(StockfishEvent::Eval(eval));
            }
            return;
        }

        if let Some(rest) = trimmed.strip_prefix("bestmove ") {
            let best = rest.split_whitespace().next().unwrap_or("").to_string();
            let (was_searching, label, on_event) = {
                let mut inner = self.inner.borrow_mut();
                let was_searching = inner.status == EngineStatus::Searching;
                if was_searching {
                    inner.status = EngineStatus::Ready;
                }
                let label = inner
                    .flavors
                    .get(inner.flavor_idx)
                    .map(|(l, _)| (*l).to_string())
                    .unwrap_or_else(|| "Stockfish 19".to_string());
                (was_searching, label, inner.on_event.clone())
            };
            if !was_searching {
                return;
            }
            on_event(StockfishEvent::Status(EngineStatus::Ready, label));
            if !best.is_empty() && best != "(none)" {
                on_event(StockfishEvent::BestMove(best));
            }
        }
    }

    pub fn request_best_move(&self, fen: &str, difficulty: Difficulty) {
        self.ensure_started();
        let (worker_opt, status, on_event) = {
            let mut inner = self.inner.borrow_mut();
            inner.side_is_white = fen.split_whitespace().nth(1) != Some("b");
            inner.search_token = inner.search_token.wrapping_add(1);
            if inner.status == EngineStatus::Searching {
                inner.pending_cmd = Some((fen.to_string(), Some(difficulty), false));
                inner.status = EngineStatus::Loading;
                if let Some(w) = &inner.worker {
                    let _ = w.post_message(&"stop".into());
                    let _ = w.post_message(&"isready".into());
                }
                return;
            }
            if inner.status != EngineStatus::Ready {
                inner.pending_cmd = Some((fen.to_string(), Some(difficulty), false));
                return;
            }
            inner.current_eval.depth = 0;
            inner.status = EngineStatus::Searching;
            (inner.worker.clone(), inner.status, inner.on_event.clone())
        };
        let _ = status;
        let (skill, depth, movetime) = match difficulty {
            Difficulty::Easy => (1, 4, 250),
            Difficulty::Normal => (7, 8, 500),
            Difficulty::Hard => (14, 13, 900),
            Difficulty::Expert => (20, 18, 1500),
        };
        if let Some(w) = worker_opt {
            let _ = w.post_message(&format!("setoption name Skill Level value {skill}").into());
            let _ = w.post_message(&format!("position fen {fen}").into());
            let _ = w.post_message(&format!("go depth {depth} movetime {movetime}").into());
            on_event(StockfishEvent::Status(
                EngineStatus::Searching,
                format!("Stockfish thinking ({})", difficulty.label()),
            ));
        }
    }

    pub fn analyze_fen(&self, fen: &str, difficulty: Difficulty) {
        self.ensure_started();
        let (worker_opt, on_event) = {
            let mut inner = self.inner.borrow_mut();
            inner.side_is_white = fen.split_whitespace().nth(1) != Some("b");
            if inner.status == EngineStatus::Searching {
                inner.pending_cmd = Some((fen.to_string(), Some(difficulty), true));
                inner.status = EngineStatus::Loading;
                if let Some(w) = &inner.worker {
                    let _ = w.post_message(&"stop".into());
                    let _ = w.post_message(&"isready".into());
                }
                return;
            }
            if inner.status != EngineStatus::Ready {
                inner.pending_cmd = Some((fen.to_string(), Some(difficulty), true));
                return;
            }
            inner.current_eval.depth = 0;
            inner.status = EngineStatus::Searching;
            (inner.worker.clone(), inner.on_event.clone())
        };
        if let Some(w) = worker_opt {
            let _ = w.post_message(&"setoption name Skill Level value 20".into());
            let _ = w.post_message(&format!("position fen {fen}").into());
            let _ = w.post_message(&"go depth 14 movetime 1200".into());
            on_event(StockfishEvent::Status(
                EngineStatus::Searching,
                "Analyzing position...".to_string(),
            ));
        }
    }

    pub fn stop(&self) {
        let mut inner = self.inner.borrow_mut();
        inner.pending_cmd = None;
        let was_searching = inner.status == EngineStatus::Searching;
        if was_searching {
            inner.status = EngineStatus::Loading;
        }
        if let Some(w) = &inner.worker {
            let _ = w.post_message(&"stop".into());
            if was_searching {
                let _ = w.post_message(&"isready".into());
            }
        }
    }

    pub fn terminate(&self) {
        let mut inner = self.inner.borrow_mut();
        inner.pending_cmd = None;
        if let Some(w) = inner.worker.take() {
            let _ = w.post_message(&"stop".into());
            w.terminate();
        }
        inner._on_msg = None;
        inner._on_err = None;
        inner.status = EngineStatus::Idle;
    }
}
