# AGENTS.md — Repository Engineering Guide

## Project Rules
- Primary language: **Rust** (Edition 2024), compiled to `wasm32-unknown-unknown` via **Trunk** + **Leptos 0.8 CSR**.
- Never commit secrets, tokens, or >50 MB Stockfish full binaries (`stockfish-19.wasm` / `stockfish-19-single.wasm`).
- Always prepend runtime base path via `base_path::asset_url()` and `base_path::route_href()` so hosting under `/Playground/` works cleanly.
- In Leptos 0.8 CSR, always use `RwSignal::new_local` and `StoredValue::new_local` for browser handles (`web_sys`, `Rc`, `Closure`, `Box<dyn GameEngine>`).
- Gate continuous `requestAnimationFrame` on `engine.is_realtime()`. Dispose all listeners, RAF handles, timers, and Web Workers inside `BrowserCleanupBag` (`on_cleanup`).
- Do NOT enable automatic GitHub Pages deployment without explicit user authorization; keep `deploy-pages.yml` on `workflow_dispatch`.
- Always run `cargo fmt --all -- --check`, `cargo clippy`, `cargo test --workspace`, and `bash scripts/build-prod.sh` before marking a milestone complete.

## Workspace Layout
- `crates/playground-core`: Traits, registry, RNG, scene commands, AI utilities, stats/save models.
- `crates/games-arcade`: 9 classic arcade games.
- `crates/games-board`: 8 board & strategy games (including `shakmaty` chess).
- `crates/games-puzzle`: 7 puzzle & casual games.
- `crates/games-original`: 4 original games.
- `crates/playground-ai-worker`: Standalone WASM Web Worker for off-thread board AI.
- `crates/playground-web`: Leptos 0.8 UI, Canvas2D renderer, Stockfish controller, audio, router.
