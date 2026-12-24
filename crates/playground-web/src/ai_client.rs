//! Off-thread Board AI Web Worker client supporting lazy startup and instant cancellation.

use std::cell::RefCell;
use std::rc::Rc;

use playground_core::Difficulty;
use wasm_bindgen::JsCast;
use wasm_bindgen::closure::Closure;
use web_sys::{ErrorEvent, MessageEvent, Worker};

use crate::base_path::asset_url;

#[derive(Default)]
struct ClientInner {
    worker: Option<Worker>,
    next_req_id: u32,
    active_req_id: Option<u32>,
    _on_msg: Option<Closure<dyn FnMut(MessageEvent)>>,
    _on_err: Option<Closure<dyn FnMut(ErrorEvent)>>,
}

#[derive(Clone, Default)]
pub struct BoardAiWorkerClient {
    inner: Rc<RefCell<ClientInner>>,
}

impl BoardAiWorkerClient {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_busy(&self) -> bool {
        self.inner.borrow().active_req_id.is_some()
    }

    pub fn cancel(&self) {
        let mut inner = self.inner.borrow_mut();
        inner.active_req_id = None;
        if let Some(w) = inner.worker.take() {
            w.terminate();
        }
        inner._on_msg = None;
        inner._on_err = None;
    }

    pub fn request_move<F>(
        &self,
        game_id: &str,
        state_json: &str,
        difficulty: Difficulty,
        seed: u64,
        on_result: F,
    ) where
        F: Fn(Result<String, String>) + 'static,
    {
        // Always clear any stale request before starting a fresh one.
        let req_id = {
            let mut inner = self.inner.borrow_mut();
            inner.next_req_id = inner.next_req_id.wrapping_add(1);
            let id = inner.next_req_id;
            inner.active_req_id = Some(id);
            id
        };

        let on_result = Rc::new(on_result);
        let ensure_worker = {
            let mut inner = self.inner.borrow_mut();
            if inner.worker.is_none() {
                let url = asset_url("workers/board_ai_bootstrap.js");
                match Worker::new(&url) {
                    Ok(w) => {
                        let inner_rc = self.inner.clone();
                        let cb_rc = on_result.clone();
                        let on_msg = Closure::<dyn FnMut(MessageEvent)>::wrap(Box::new(
                            move |ev: MessageEvent| {
                                let data = ev.data();
                                let rid = js_sys::Reflect::get(&data, &"request_id".into())
                                    .ok()
                                    .and_then(|v| v.as_f64())
                                    .map(|f| f as u32);
                                let matches = inner_rc.borrow().active_req_id == rid;
                                if !matches {
                                    return;
                                }
                                inner_rc.borrow_mut().active_req_id = None;
                                let msg_type = js_sys::Reflect::get(&data, &"type".into())
                                    .ok()
                                    .and_then(|v| v.as_string())
                                    .unwrap_or_default();
                                if msg_type == "error" {
                                    let err = js_sys::Reflect::get(&data, &"error".into())
                                        .ok()
                                        .and_then(|v| v.as_string())
                                        .unwrap_or_else(|| "AI worker error".to_string());
                                    cb_rc(Err(err));
                                } else if let Ok(s) = js_sys::JSON::stringify(&data) {
                                    cb_rc(Ok(String::from(s)));
                                }
                            },
                        ));
                        let inner_err = self.inner.clone();
                        let cb_err = on_result.clone();
                        let on_err = Closure::<dyn FnMut(ErrorEvent)>::wrap(Box::new(
                            move |ev: ErrorEvent| {
                                if inner_err.borrow().active_req_id.is_some() {
                                    inner_err.borrow_mut().active_req_id = None;
                                    cb_err(Err(ev.message()));
                                }
                            },
                        ));
                        w.set_onmessage(Some(on_msg.as_ref().unchecked_ref()));
                        w.set_onerror(Some(on_err.as_ref().unchecked_ref()));
                        inner._on_msg = Some(on_msg);
                        inner._on_err = Some(on_err);
                        inner.worker = Some(w);
                    }
                    Err(err) => {
                        inner.active_req_id = None;
                        on_result(Err(format!("Failed to start AI worker: {err:?}")));
                        return;
                    }
                }
            }
            inner.worker.clone()
        };

        if let Some(w) = ensure_worker {
            // Rebind callback closure to capture the latest on_result
            let inner_rc = self.inner.clone();
            let cb_rc = on_result.clone();
            let on_msg =
                Closure::<dyn FnMut(MessageEvent)>::wrap(Box::new(move |ev: MessageEvent| {
                    let data = ev.data();
                    let rid = js_sys::Reflect::get(&data, &"request_id".into())
                        .ok()
                        .and_then(|v| v.as_f64())
                        .map(|f| f as u32);
                    let matches = inner_rc.borrow().active_req_id == rid;
                    if !matches {
                        return;
                    }
                    inner_rc.borrow_mut().active_req_id = None;
                    let msg_type = js_sys::Reflect::get(&data, &"type".into())
                        .ok()
                        .and_then(|v| v.as_string())
                        .unwrap_or_default();
                    if msg_type == "error" {
                        let err = js_sys::Reflect::get(&data, &"error".into())
                            .ok()
                            .and_then(|v| v.as_string())
                            .unwrap_or_else(|| "AI worker error".to_string());
                        cb_rc(Err(err));
                    } else if let Ok(s) = js_sys::JSON::stringify(&data) {
                        cb_rc(Ok(String::from(s)));
                    }
                }));
            w.set_onmessage(Some(on_msg.as_ref().unchecked_ref()));
            self.inner.borrow_mut()._on_msg = Some(on_msg);

            let obj = js_sys::Object::new();
            let _ = js_sys::Reflect::set(&obj, &"request_id".into(), &req_id.into());
            let _ = js_sys::Reflect::set(&obj, &"game_id".into(), &game_id.into());
            let _ = js_sys::Reflect::set(&obj, &"state_json".into(), &state_json.into());
            let _ = js_sys::Reflect::set(&obj, &"difficulty".into(), &difficulty.slug().into());
            let _ = js_sys::Reflect::set(&obj, &"seed".into(), &(seed as f64).into());
            if let Err(err) = w.post_message(&obj) {
                self.inner.borrow_mut().active_req_id = None;
                on_result(Err(format!("Failed to post to AI worker: {err:?}")));
            }
        }
    }
}
