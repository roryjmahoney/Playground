# Third-Party Licenses & Notices

## Playground
Licensed under the **GNU General Public License v3.0 or later (GPL-3.0-or-later)** (`LICENSE`), ensuring full license compatibility with Stockfish and Shakmaty.

## Stockfish & stockfish.js (GPL-3.0)
- **Project:** Stockfish.js (`stockfish@19.0.2`, wrapping Stockfish 19)
- **Authors:** Stockfish developers & Nathan Rugg (`nmrugg`)
- **License:** GNU General Public License v3.0 (`public/stockfish/Copying.txt`)
- **Included files (unmodified upstream binaries from npm `stockfish@19.0.2`):**
  - `public/stockfish/stockfish-19-lite-single.js`
  - `public/stockfish/stockfish-19-lite-single.wasm`
  - `public/stockfish/stockfish-19-lite.js`
  - `public/stockfish/stockfish-19-lite.wasm`
  - `public/stockfish/stockfish-19-asm.js`
- **Corresponding source code:**
  - `stockfish.js`: https://github.com/nmrugg/stockfish.js (tag `v19.0.2`)
  - Upstream Stockfish: https://github.com/official-stockfish/Stockfish
- **Modifications:** None. Full 99 MB NNUE builds are excluded to stay within static web hosting limits; only lite-single, lite, and asm.js builds are redistributed verbatim.

## Rust Crates
- `shakmaty` — GPL-3.0-or-later (https://github.com/niklasf/shakmaty)
- `leptos` — MIT (https://github.com/leptos-rs/leptos)
- `wasm-bindgen`, `js-sys`, `web-sys` — MIT OR Apache-2.0
- `serde`, `serde_json` — MIT OR Apache-2.0
- `console_error_panic_hook` — MIT OR Apache-2.0
- `getrandom` — MIT OR Apache-2.0
