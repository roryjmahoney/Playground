# Development Guide

## Prerequisites
Run `bash scripts/setup.sh` once on any new Linux/cloud environment. It idempotently installs:
- Rust `wasm32-unknown-unknown` target, `rustfmt`, `clippy`
- `trunk` v0.22.3
- `wasm-bindgen-cli` v0.2.130
- `binaryen` (`wasm-opt` version 134)
- `stockfish@19.0.2` lite-single, lite, and asm.js assets in `public/stockfish/`

## Daily Commands
- **Dev server:** `bash scripts/dev.sh`
- **Format / lint / test / build / E2E:** `bash scripts/test.sh`
- **Production build (`/Playground/`):** `bash scripts/build-prod.sh`
- **Preview production build locally:** `bash scripts/preview-prod.sh`

## Adding a New Game
1. Add a `GameMetadata` entry to `crates/playground-core/src/registry.rs`.
2. Implement `playground_core::game::GameEngine` in the appropriate category crate (`games-arcade`, `games-board`, `games-puzzle`, or `games-original`).
3. Register the constructor in `crates/playground-web/src/game_factory.rs` (and `crates/playground-ai-worker/src/lib.rs` if it uses off-thread board AI).
4. Add a bespoke `320x200` SVG thumbnail at `public/thumbnails/<game-id>.svg`.
5. Add unit tests covering legal/illegal moves, win/loss transitions, restart, and generators/AI.
