# Playground

A fast, zero-account, ad-free browser gaming platform written primarily in **Rust** and compiled to **WebAssembly** with **Leptos 0.8 (CSR)**, featuring **28 complete playable games** — 24 classic arcade, board, strategy, puzzle, and casual games plus 4 original games — including **Chess powered by a real Stockfish 19 WebAssembly engine**.

> Status: Active autonomous build in progress (see [`ROADMAP.md`](ROADMAP.md)).

## Architecture Highlights
- **Pure Rust Game Logic:** Every game runs inside independent, natively testable Rust crates (`games-arcade`, `games-board`, `games-puzzle`, `games-original`) decoupled from rendering via `playground-core::scene::SceneFrame`.
- **Real Stockfish 19 UCI Engine:** Lazy-loaded inside a dedicated Web Worker with multithreaded WASM, universal single-threaded WASM (`stockfish-19-lite-single.wasm`), and ASM.js fallback.
- **Dedicated Board-AI Web Worker:** Off-thread iterative-deepening Alpha-Beta, Zobrist hashing, transposition tables, and probability-density search with instant cancellation.
- **GitHub Pages Ready:** Built for `https://roryjmahoney.github.io/Playground/` with dynamic base-path routing and `404.html` SPA deep-link recovery.

## Quick Commands
```bash
bash scripts/setup.sh         # Install wasm32 target, trunk, wasm-bindgen-cli, binaryen, Stockfish
bash scripts/dev.sh           # Build AI worker & serve locally at http://127.0.0.1:8080/
bash scripts/test.sh          # fmt, clippy (native + wasm), cargo test, prod build, Playwright E2E
bash scripts/build-prod.sh    # Optimized /Playground/ bundle + tarball in artifacts/
bash scripts/preview-prod.sh  # Preview dist/ mounted at http://127.0.0.1:8090/Playground/
```

## Documentation
- [`GAME_CATALOG.md`](GAME_CATALOG.md) — Complete list of all 28 games, modes, and controls
- [`ARCHITECTURE.md`](ARCHITECTURE.md) — Crate graph, rendering abstraction, AI workers, routing
- [`DEVELOPMENT.md`](DEVELOPMENT.md) — Local workflow and guide for adding a new game
- [`ROADMAP.md`](ROADMAP.md) — Phase-by-phase progress tracker
- [`LICENSES.md`](LICENSES.md) — GPL-3.0, Stockfish 19, Shakmaty, and third-party notices
- [`CHANGELOG.md`](CHANGELOG.md) — Version history
