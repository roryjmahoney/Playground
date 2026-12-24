//! Lightweight History API router compatible with `/Playground/` subdirectory hosting.

use leptos::prelude::*;
use playground_core::GameCategory;
use wasm_bindgen::JsCast;
use wasm_bindgen::closure::Closure;

use crate::base_path::{route_href, strip_base};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Route {
    Home,
    Category(GameCategory),
    Game(String),
    Stats,
    Settings,
}

impl Route {
    pub fn parse(pathname: &str) -> Self {
        let rel = strip_base(pathname);
        let trimmed = rel.trim_end_matches('/');
        if trimmed.is_empty() || trimmed == "/" {
            return Self::Home;
        }
        if trimmed == "/stats" {
            return Self::Stats;
        }
        if trimmed == "/settings" {
            return Self::Settings;
        }
        if let Some(slug) = trimmed.strip_prefix("/category/")
            && let Some(cat) = GameCategory::parse_slug(slug)
        {
            return Self::Category(cat);
        }
        if let Some(id) = trimmed.strip_prefix("/game/")
            && !id.is_empty()
        {
            return Self::Game(id.to_string());
        }
        Self::Home
    }

    pub fn to_subpath(&self) -> String {
        match self {
            Self::Home => "/".to_string(),
            Self::Category(cat) => format!("/category/{}", cat.slug()),
            Self::Game(id) => format!("/game/{id}"),
            Self::Stats => "/stats".to_string(),
            Self::Settings => "/settings".to_string(),
        }
    }
}

pub fn current_route_from_browser() -> Route {
    let pathname = web_sys::window()
        .and_then(|w| w.location().pathname().ok())
        .unwrap_or_else(|| "/".to_string());
    Route::parse(&pathname)
}

pub fn navigate(route_sig: RwSignal<Route>, next: Route) {
    let href = route_href(&next.to_subpath());
    if let Some(win) = web_sys::window() {
        if let Ok(history) = win.history() {
            let _ = history.push_state_with_url(&wasm_bindgen::JsValue::NULL, "", Some(&href));
        }
        win.scroll_to_with_x_and_y(0.0, 0.0);
    }
    route_sig.set(next);
}

pub fn attach_popstate_listener(route_sig: RwSignal<Route>) {
    let Some(win) = web_sys::window() else {
        return;
    };
    let cb = Closure::<dyn FnMut(web_sys::Event)>::wrap(Box::new(move |_| {
        route_sig.set(current_route_from_browser());
    }));
    let _ = win.add_event_listener_with_callback("popstate", cb.as_ref().unchecked_ref());
    cb.forget();
}
