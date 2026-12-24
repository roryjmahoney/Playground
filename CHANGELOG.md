# Changelog

## 1.0.0 (2026-12-24)
- **Platform Shell (`playground-core`, `playground-web`):** Built Leptos 0.8 CSR frontend in Rust (Edition 2024) with Tactile Precision Studio dark/light themes, runtime `/Playground/` base-path routing, static-host `404.html` deep-link recovery, `BrowserCleanupBag` lifecycle disposal, Web Audio synth, inline vector speaker toggle, search/category/mode filters, random game discovery, favorites, recently played, 24 achievements, and `localStorage` persistence/save-resume.
- **28 Complete Playable Games:**
  - *Arcade (9):* Snake, Minesweeper, Maze Chase, Brick Breaker, Falling Blocks, Paddle Duel, Asteroid Survival, Alien Defense (with framed playfield), Obstacle Runner.
  - *Board & Strategy (8):* Chess (`shakmaty 0.30.3`), Checkers, Four in a Row, Tic-Tac-Toe, Reversi, Fleet Battle, Dots and Boxes, Mancala.
  - *Puzzle & Casual (7):* Sudoku, Number Merge, Memory Match, Sliding Puzzle, Solitaire, Reaction Test, Typing Challenge (with dedicated DOM input stage and lazy JSON corpus).
  - *Original (4):* Gravity Shift, Circuit Break, Orbital Rush, PrismPulse.
- **Real Stockfish 19 UCI Integration:** Lazy-loaded Stockfish 19 Web Worker waterfall (`lite` threaded when cross-origin isolated → universal `lite-single` WASM default → `asm.js` fallback), UCI `stop`/`isready` cancellation barrier rejecting stale `bestmove` events, live evaluation bar, PV arrow, Fischer clocks, SAN history review, promotion picker, FEN import/export, PGN export/download, and GPL-3.0 notices (`public/stockfish/Copying.txt`).
- **Off-Thread Rust Board-AI Worker (`playground-ai-worker`):** Separate lazy-loaded WASM worker (`147 KiB` raw / `64.5 KiB` gzipped) running iterative-deepening Negamax/Alpha-Beta, Zobrist TT, and probability-density AI with request cancellation.
- **Artwork & Responsive Design:** 28 bespoke XML-validated `320×200` SVG gameplay thumbnails, responsive HiDPI Canvas2D rendering, mobile touch controls/docks, and verified zero horizontal overflow across desktop (`1440×900`), tablet (`820×1180`), and mobile (`390×844`).
- **Testing, CI & Packaging:** 47/47 Rust unit & integration tests, zero Clippy warnings on native and `wasm32-unknown-unknown`, Playwright E2E suite verifying all 28 games + Board-AI worker + real Stockfish 19 UCI + strict asset/console/page error checks, GitHub Actions CI workflow (`ci.yml`), manual-only GitHub Pages workflow (`deploy-pages.yml` on `workflow_dispatch`), and `playground-production-dist.tar.gz` release package.
