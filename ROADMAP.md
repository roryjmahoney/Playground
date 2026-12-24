# Development Roadmap

- [x] **Phase 1:** Environment configuration, Rust/WASM/Trunk/binaryen toolchain, Stockfish 19.0.2 provisioning, repository initialization
- [x] **Phase 2:** Modular core framework (`playground-core`), Tactile Precision Studio CSS, Leptos 0.8 shell, History API `/Playground/` router, `BrowserCleanupBag`, Web Audio, and localStorage persistence
- [x] **Phase 3:** Nine arcade games (`games-arcade`) + 14 unit tests
- [x] **Phase 4:** Seven puzzle & casual games (`games-puzzle`) + dedicated DOM `TypingStage` + 9 unit tests
- [x] **Phase 5:** Seven competitive board & strategy games (`games-board`) + standalone WASM off-thread AI Web Worker (`playground-ai-worker`) + unit tests
- [x] **Phase 6:** Flagship Chess (`shakmaty 0.30.3`) + real Stockfish 19 UCI Web Worker (`stop`/`isready` cancellation barrier), live evaluation bar, clocks, SAN analysis, FEN/PGN import/export, save/restore
- [x] **Phase 7:** Four original games (`games-original`: Gravity Shift, Circuit Break, Orbital Rush, PrismPulse) + 7 unit tests
- [x] **Phase 8:** 28 bespoke XML-validated `320×200` SVG gameplay thumbnails, inline vector speaker control, responsive HiDPI Canvas2D sizing, mobile touch docks, and 24 achievements
- [x] **Phase 9:** Performance profiling (482 KiB gzipped initial shell, 686 ms cold load), visual browser inspection across desktop & mobile screenshots (`docs/screenshots/`), and Alien Defense framing polish
- [x] **Phase 10:** Full Playwright E2E suite (all 28 games via SPA + `404.html` deep-link + Board-AI worker + real Stockfish 19 UCI + 3 viewports + zero asset/console/page errors), GitHub Actions CI & manual-only Pages workflow, updated documentation, and `playground-production-dist.tar.gz` release packaging
