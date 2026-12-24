mod ai_client;
mod app;
mod audio;
mod base_path;
mod cleanup;
mod components;
mod game_factory;
mod renderer;
mod router;
mod stockfish;
mod storage;

use app::App;
use leptos::prelude::*;
use wasm_bindgen::JsCast;

fn main() {
    console_error_panic_hook::set_once();
    if let Some(root) = web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.get_element_by_id("playground-root"))
        .and_then(|el| el.dyn_into::<web_sys::HtmlElement>().ok())
    {
        mount_to(root, App).forget();
    }
}
