# Architecture

## Crate Dependency Graph
```text
playground-web (Leptos 0.8 CSR)
 ├── games-arcade    ──┐
 ├── games-board     ──┼── playground-core
 ├── games-puzzle    ──┤
 └── games-original  ──┘

playground-ai-worker (separate WASM Web Worker)
 ├── games-board
 └── playground-core
```

## Pure Scene Abstraction
Games never call `web_sys::CanvasRenderingContext2d` directly. Every `GameEngine::render(&self)` returns a `SceneFrame` (`width`, `height`, `background`, `commands: Vec<DrawCmd>`, `hud: HudSnapshot`, `sounds: Vec<SoundCue>`). `playground-web` renders `DrawCmd` onto a DPR-scaled HTML5 `<canvas>` and dispatches sound cues to the Web Audio synthesizer.

## Workers & Lazy Loading
1. **Stockfish 19 Worker (`public/stockfish/`)**: Spawned exclusively when opening `/game/chess`. Waterfall: multithreaded `stockfish-19-lite.js` (if `crossOriginIsolated` and desktop non-low-resource) → universal single-threaded `stockfish-19-lite-single.js` → `stockfish-19-asm.js` → local fallback notice.
2. **Board AI Worker (`public/workers/`)**: Compiled from `crates/playground-ai-worker` via `wasm-bindgen --target no-modules` and wrapped by `board_ai_bootstrap.js`. Runs iterative-deepening Negamax/Alpha-Beta, Zobrist TT, and probability-density search off the main thread with instant cancellation via worker termination & `request_id` invalidation.

## Base-Path Routing
Both root (`/`) development and `/Playground/` GitHub Pages hosting are supported dynamically by inspecting `window.location.pathname`. `public/404.html` preserves deep links and page refreshes by redirecting to `/?p=<encoded-path>`, restored via `history.replaceState` before Leptos mounts.
