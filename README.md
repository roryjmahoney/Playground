# Playground

A fast, zero-account, ad-free browser gaming platform written primarily in **Rust** (Edition 2024) and compiled to **WebAssembly** with **Leptos 0.8 (CSR)**, featuring **28 complete playable games** — 24 classic arcade, board, strategy, puzzle, and casual games plus 4 original games — including **Chess powered by a real Stockfish 19 WebAssembly engine**.

## Screenshots

| Homepage (Desktop `1440×900`) | Chess with Real Stockfish 19 |
| --- | --- |
| ![Playground Homepage](docs/screenshots/home-desktop.png) | ![Chess with Stockfish 19](docs/screenshots/chess-stockfish.png) |

| Arcade Action (Snake) | Original Game (Gravity Shift) | Mobile (`390×844`) |
| --- | --- | --- |
| ![Snake Gameplay](docs/screenshots/arcade-action.png) | ![Gravity Shift Gameplay](docs/screenshots/original-games.png) | ![Playground Mobile](docs/screenshots/mobile-view.png) |

## Architecture Highlights
- **Pure Rust Game Logic:** Every game runs inside independent, natively testable Rust crates (`games-arcade`, `games-board`, `games-puzzle`, `games-original`) decoupled from rendering via `playground-core::scene::SceneFrame`.
- **Real Stockfish 19 UCI Engine:** Lazy-loaded inside a dedicated Web Worker only when opening Chess, with a progressive waterfall (`stockfish-19-lite.wasm` when cross-origin isolated → universal single-threaded `stockfish-19-lite-single.wasm` → `stockfish-19-asm.js` fallback) and `stop`/`isready` cancellation barriers.
- **Dedicated Board-AI Web Worker:** Off-thread iterative-deepening Negamax/Alpha-Beta, Zobrist hashing, transposition tables, and probability-density search (`playground-ai-worker`) with instant cancellation.
- **Tactile Precision Studio UI:** Cohesive dark/light theme system with 28 bespoke `320×200` SVG gameplay thumbnails, vector controls, keyboard navigation, responsive touch docks, reduced-motion support, and local stats/saves with 24 achievements.
- **GitHub Pages Ready (`/Playground/`):** Dynamic runtime base-path routing (`base_path.rs`), static-host `404.html` deep-link restoration, and `.nojekyll`. Automatic public deployment is intentionally **disabled** (`deploy-pages.yml` is restricted to manual `workflow_dispatch` until authorized by the repository owner).

## Game Library (28 Games)
See [`GAME_CATALOG.md`](GAME_CATALOG.md) for full rules, AI details, and controls.
- **Arcade (9):** Snake, Minesweeper, Maze Chase, Brick Breaker, Falling Blocks, Paddle Duel, Asteroid Survival, Alien Defense, Obstacle Runner
- **Board & Strategy (8):** Chess (Stockfish 19 + `shakmaty`), Checkers, Four in a Row, Tic-Tac-Toe, Reversi, Fleet Battle, Dots and Boxes, Mancala
- **Puzzle & Casual (7):** Sudoku, Number Merge, Memory Match, Sliding Puzzle, Solitaire, Reaction Test, Typing Challenge
- **Original (4):** Gravity Shift, Circuit Break, Orbital Rush, PrismPulse

## Performance & Bundle Sizes
Measured from the optimized release build under `/Playground/` (cold headless Chromium homepage load: **686 ms**):

| Artifact | Raw Bytes | Gzip (`-9`) | Load Strategy |
| --- | ---: | ---: | --- |
| `playground-web_*_bg.wasm` | 1,634,503 | 479,381 | Initial shell |
| `playground-web-*.js` | 59,419 | 9,996 | Initial shell |
| `main-*.css` | 23,701 | 4,524 | Initial shell |
| `workers/ai_worker_bg.wasm` | 150,293 | 66,010 | Lazy (Board AI games) |
| `workers/ai_worker.js` | 8,459 | 2,226 | Lazy (Board AI games) |
| `stockfish/stockfish-19-lite-single.wasm` | 1,845,971 | 1,201,871 | Lazy (Chess default) |
| `stockfish/stockfish-19-lite.wasm` | 1,697,617 | 1,169,005 | Lazy (Chess when isolated) |
| `stockfish/stockfish-19-asm.js` | 3,155,722 | 1,487,335 | Lazy (Chess fallback) |
| `artifacts/playground-production-dist.tar.gz` | 4,488,265 | — | Full static deploy tarball |

Total initial shell transfer (WASM + JS + CSS, gzipped): **493,901 bytes (~482 KiB)**.

## Verification Summary
- **Rust formatting & linting:** `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, and `wasm32-unknown-unknown` Clippy pass with zero warnings.
- **Rust unit & integration tests:** **47/47 passed** (`playground-core`: 4, `games-arcade`: 14, `games-board`: 13, `games-puzzle`: 9, `games-original`: 7).
- **Playwright E2E tests:** All 28 games boot via SPA navigation, paint non-blank canvases, accept input, and restart; all 28 SVG thumbnails load cleanly; static `404.html` deep-link restoration works; off-thread `playground-ai-worker` responds; real Stockfish 19 UCI responds (`1. e4 e5`, `Eval: +0.04 (d4)`); zero horizontal overflow at `1440×900`, `820×1180`, and `390×844`; zero console, asset HTTP, or page errors.

## Quick Commands
```bash
bash scripts/setup.sh         # Install wasm32 target, trunk, wasm-bindgen-cli, binaryen, Stockfish 19
bash scripts/dev.sh           # Build AI worker & serve locally at http://127.0.0.1:8080/
bash scripts/test.sh          # fmt, clippy (native + wasm), cargo test, prod build, Playwright E2E
bash scripts/build-prod.sh    # Optimized /Playground/ bundle + tarball in artifacts/
bash scripts/preview-prod.sh  # Preview dist/ mounted at http://127.0.0.1:8090/Playground/
```

## Licensing & Stockfish Attribution
Playground is licensed under **GPL-3.0-or-later** ([`LICENSE`](LICENSE)). Chess uses unmodified upstream **Stockfish.js** (`stockfish@19.0.2`, GPL-3.0, [`public/stockfish/Copying.txt`](public/stockfish/Copying.txt)) and **`shakmaty`** (GPL-3.0-or-later). See [`LICENSES.md`](LICENSES.md) for corresponding source references and full dependency licenses.

## Documentation
- [`GAME_CATALOG.md`](GAME_CATALOG.md) — Complete list of all 28 games, modes, and controls
- [`ARCHITECTURE.md`](ARCHITECTURE.md) — Crate graph, rendering abstraction, AI workers, routing, bundle metrics
- [`DEVELOPMENT.md`](DEVELOPMENT.md) — Local workflow and guide for adding a new game
- [`ROADMAP.md`](ROADMAP.md) — Phase-by-phase completion status
- [`LICENSES.md`](LICENSES.md) — GPL-3.0, Stockfish 19, Shakmaty, and third-party notices
- [`CHANGELOG.md`](CHANGELOG.md) — Release history
- [`AGENTS.md`](AGENTS.md) — Repository engineering rules
