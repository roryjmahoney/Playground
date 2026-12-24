//! Deterministic resource disposal bag cancelling RAF loops, timers, listeners, and Web Workers.

use std::cell::RefCell;
use std::rc::Rc;

use wasm_bindgen::JsCast;
use wasm_bindgen::closure::Closure;

type ListenerEntry = (web_sys::EventTarget, String, js_sys::Function);

#[derive(Default)]
struct InnerBag {
    raf_id: Option<i32>,
    intervals: Vec<i32>,
    timeouts: Vec<i32>,
    listeners: Vec<ListenerEntry>,
    closures: Vec<Box<dyn std::any::Any>>,
    workers: Vec<web_sys::Worker>,
}

#[derive(Clone, Default)]
pub struct BrowserCleanupBag {
    inner: Rc<RefCell<InnerBag>>,
}

impl BrowserCleanupBag {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_raf(&self, id: i32) {
        self.inner.borrow_mut().raf_id = Some(id);
    }

    #[allow(dead_code)]
    pub fn cancel_raf(&self) {
        if let Some(id) = self.inner.borrow_mut().raf_id.take()
            && let Some(win) = web_sys::window()
        {
            let _ = win.cancel_animation_frame(id);
        }
    }

    pub fn add_interval(&self, id: i32) {
        self.inner.borrow_mut().intervals.push(id);
    }

    pub fn add_listener<T: 'static + ?Sized>(
        &self,
        target: web_sys::EventTarget,
        event: &str,
        closure: Closure<T>,
    ) {
        let js_fn: js_sys::Function = closure.as_ref().unchecked_ref::<js_sys::Function>().clone();
        let _ = target.add_event_listener_with_callback(event, &js_fn);
        let mut inner = self.inner.borrow_mut();
        inner.listeners.push((target, event.to_string(), js_fn));
        inner.closures.push(Box::new(closure));
    }

    #[allow(dead_code)]
    pub fn add_worker(&self, worker: web_sys::Worker) {
        self.inner.borrow_mut().workers.push(worker);
    }

    pub fn dispose(&self) {
        let mut inner = self.inner.borrow_mut();
        if let Some(win) = web_sys::window() {
            if let Some(id) = inner.raf_id.take() {
                let _ = win.cancel_animation_frame(id);
            }
            for id in inner.intervals.drain(..) {
                win.clear_interval_with_handle(id);
            }
            for id in inner.timeouts.drain(..) {
                win.clear_timeout_with_handle(id);
            }
        }
        for (target, event, func) in inner.listeners.drain(..) {
            let _ = target.remove_event_listener_with_callback(&event, &func);
        }
        for w in inner.workers.drain(..) {
            w.terminate();
        }
        inner.closures.clear();
    }
}
