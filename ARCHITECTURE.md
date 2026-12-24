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

All continuous `requestAnimationFrame` loops are gated on `engine.is_realtime()`, and all event listeners, timers, RAF handles, and Web Workers are registered in `BrowserCleanupBag` for deterministic disposal on SPA navigation (`on_cleanup`).

## Workers & Lazy Loading
1. **Stockfish 19 Worker (`public/stockfish/`)**: Spawned exclusively when opening `/game/chess`.
   - Waterfall: multithreaded `stockfish-19-lite.js` (if `crossOriginIsolated` and desktop non-low-resource) → universal single-threaded `stockfish-19-lite-single.js` → `stockfish-19-asm.js` → local fallback notice.
   - **UCI Cancellation Barrier (`stockfish.rs`):** When a new search, analysis request, or `stop()` interrupts an active search (`EngineStatus::Searching`), the controller transitions to `EngineStatus::Loading`, sends `"stop"` followed by `"isready"`, and drops any stale `bestmove` arriving before `readyok`. Upon `readyok`, the latest queued command is dispatched with `current_eval.depth` reset to `0`.
2. **Board AI Worker (`public/workers/`)**: Compiled from `crates/playground-ai-worker` via `wasm-bindgen --target no-modules` and wrapped by `board_ai_bootstrap.js`. Runs iterative-deepening Negamax/Alpha-Beta, Zobrist TT, and probability-density search off the main thread with instant cancellation via worker termination & `request_id` invalidation.

## Base-Path Routing
Both root (`/`) development and `/Playground/` GitHub Pages hosting are supported dynamically by inspecting `window.location.pathname`. `public/404.html` preserves deep links and page refreshes by redirecting to `/?p=<encoded-path>`, restored via `history.replaceState` before Leptos mounts.

## Measured Production Bundle Sizes (`/Playground/`)
Cold homepage load in headless Chromium (`1440×900`): **686 ms** (zero console/asset errors).

| File | Raw Bytes | Gzip (`-9`) | Load Behavior |
| --- | ---: | ---: | --- |
| `dist/playground-web-f4bd720c33b70251_bg.wasm` | 1,634,503 | 479,381 | Eager (shell + 28 games) |
| `dist/playground-web-1589b1c14acf9fb6.js` | 59,419 | 9,996 | Eager (wasm-bindgen glue) |
| `dist/main-91c0472be9c0d4a5.css` | 23,701 | 4,524 | Eager (theme + layout) |
| `dist/workers/ai_worker_bg.wasm` | 150,293 | 66,010 | Lazy (board AI worker) |
| `dist/workers/ai_worker.js` | 8,459 | 2,226 | Lazy (worker glue) |
| `dist/stockfish/stockfish-19-lite-single.wasm` | 1,845,971 | 1,201,871 | Lazy (Chess default) |
| `dist/stockfish/stockfish-19-lite-single.js` | 28,360 | 11,406 | Lazy (Chess default glue) |
| `dist/stockfish/stockfish-19-lite.wasm` | 1,697,617 | 1,169,005 | Lazy (Chess threaded) |
| `dist/stockfish/stockfish-19-lite.js` | 33,556 | 13,417 | Lazy (Chess threaded glue) |
| `dist/stockfish/stockfish-19-asm.js` | 3,155,722 | 1,487,335 | Lazy (Chess ASM.js fallback) |
| `artifacts/playground-production-dist.tar.gz` | 4,488,265 | — | Complete static artifact |
