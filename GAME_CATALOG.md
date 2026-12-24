# Game Catalog (28 Complete Playable Games)

Every game is implemented in pure Rust inside its category crate, decoupled from browser APIs via `playground-core::scene::SceneFrame`, and equipped with responsive controls, rules instructions, pause/restart, and local high-score/record tracking.

## Arcade Games (`crates/games-arcade` — 9 Games)

| # | Game | Slug | Modes | Key Features & AI | Controls |
|---|---|---|---|---|---|
| 1 | **Snake** | `snake` | Solo | 4 arena layouts (`Open Wrap`, `Walled Vault`, `Cross Pillars`, `Twin Tunnels`), 2-input buffered direction queue, escalating speed, timed bonus diamonds | WASD / Arrows / Swipe / D-pad |
| 2 | **Minesweeper** | `minesweeper` | Solo | Guaranteed first-click 3×3 safe opening, flood fill, right-click/`F`/mode-toggle flagging, chording, 4 sizes (`9×9`, `16×16`, `22×16`, `30×16`) + Mobile `10×14` | Click, Right-click/`F`, Arrows+Space |
| 3 | **Maze Chase** | `maze-chase` | Solo | Original circuit mazes (4 layouts), Spark Drone vs 4 hunter drone AIs (Direct Pursuit, Interceptor, Flanker, Sweeper), Overcharge power nodes, warp tunnels | WASD / Arrows / Swipe / D-pad |
| 4 | **Brick Breaker** | `brick-breaker` | Solo | 8 handcrafted stages, swept sub-step collision, armored & steel bumper bricks, 6 capsule power-ups (`Multi-Ball`, `Wide`, `Laser`, `Slow`, `Catch`, `+1`) | Mouse / Drag / A-D / Space |
| 5 | **Falling Blocks** | `falling-blocks` | Solo | 7-bag generator, SRS rotation & wall kicks, Hold slot, Next-3 preview, ghost landing, capped lock delay, back-to-back & combo scoring | Arrows, Z/X, Space, C/Shift, Touch Dock |
| 6 | **Paddle Duel** | `paddle-duel` | Vs AI, Local 2P | Predictive spin-aware AI across 4 tiers, shared-screen 2P (dual keyboard & split multi-touch), Classic & Center Bumper courts | W/S vs Up/Down (or left/right touch) |
| 7 | **Asteroid Survival** | `asteroid-survival` | Solo | Newtonian drift, procedural jagged fracturing rocks (3 tiers), sniper saucers, recharging phase-shield dash, escalating waves | A/D rotate, W thrust, Space fire, Shift/E dash |
| 8 | **Alien Defense** | `alien-defense` | Solo | 5 original enemy classes (Scout, Striker, Bastion, Splitter, every-5th-wave Boss Carrier), phase shields, wave-clear weapon upgrades | A/D / Drag, hold Space to fire |
| 9 | **Obstacle Runner** | `obstacle-runner` | Solo | Variable jump arc, 90 ms coyote time, 100 ms jump buffer, fast-fall ducking, validated fair obstacle spacing | Space / Up / Tap, Down / S duck |

## Board & Strategy Games (`crates/games-board` — 8 Games)

All non-chess board AIs execute lazily inside the dedicated Rust/WASM Web Worker (`playground-ai-worker`). Chess executes a real **Stockfish 19 UCI Web Worker**.

| # | Game | Slug | Modes | AI Algorithm / Features | Controls |
|---|---|---|---|---|---|
| 10 | **Chess** | `chess` | Vs Stockfish, Local 2P | Full FIDE rules via `shakmaty 0.30.3` (castling, en passant, promotion picker, checkmate, stalemate, threefold, 50-move, insufficient material); real Stockfish 19 UCI (`Skill 1/7/14/20`), live evaluation bar, PV analysis arrow, Fischer clocks, SAN history scrubbing, FEN import/export, PGN export/download, auto-save | Click/Tap piece→square, `F` flip, `U` undo |
| 11 | **Checkers** | `checkers` | Vs AI, Local 2P | 8×8 American Draughts, mandatory captures, multi-jump chain continuation, American crown-stops-turn rule, 40-ply quiet draw, alpha-beta AI | Click/Tap piece→target |
| 12 | **Four in a Row** | `four-in-a-row` | Vs AI, Local 2P | Dual `u64` bitboards (`O(1)` shift win check), iterative-deepening Negamax + Alpha-Beta + Zobrist Transposition Table + center/threat ordering | Click column or keys `1-7` |
| 13 | **Tic-Tac-Toe** | `tic-tac-toe` | Vs AI, Local 2P | `3×3` Classic (**Expert is exact unbeatable full-tree Minimax**) + `4×4` Tactical mode | Click/Tap cell |
| 14 | **Reversi** | `reversi` | Vs AI, Local 2P | 8-ray flanking/flipping, automatic pass rule, alpha-beta TT AI with corner/mobility heuristics & **exact ≤10-empty endgame solver** | Click/Tap legal dot |
| 15 | **Fleet Battle** | `fleet-battle` | Vs AI, Local 2P | 10×10 naval tactics, interactive/random deployment, pass-device 2P curtain, **probability-density configuration heatmap AI** with parity filter | Click grid, `R` rotate during deploy |
| 16 | **Dots and Boxes** | `dots-and-boxes` | Vs AI, Local 2P | `4×4`, `5×5`, and `6×6` grids, bonus turns on capture, double-cross chain sacrifice endgame AI | Click/Tap segment |
| 17 | **Mancala** | `mancala` | Vs AI, Local 2P | Documented Kalah (6 pits, 4 seeds), bonus turn on own store, opposite capture, end sweep, multi-turn alpha-beta AI | Click/Tap pit |

## Puzzle & Casual Games (`crates/games-puzzle` — 7 Games)

| # | Game | Slug | Key Features | Controls |
|---|---|---|---|---|
| 18 | **Sudoku** | `sudoku` | Bitmask MRV solver verifying strictly unique solutions across 4 difficulties, pencil notes, smart hints, conflict checks, undo, save/resume | Click/Arrows, `1-9`, `N` notes, `H` hint, numpad |
| 19 | **Number Merge** | `number-merge` | `3×3`, `4×4`, `5×5` grids, exact single-merge-per-slide rule, undo stack, 2048 milestone + Keep Playing endless mode, save/resume | WASD / Arrows / Swipe / D-pad |
| 20 | **Memory Match** | `memory-match` | `4×3`, `4×4`, `5×4`, `6×4` grids, shape+symbol color-independent emblems, fast-dismiss mismatch timer, streak combos | Click / Arrows + Enter |
| 21 | **Sliding Puzzle** | `sliding-puzzle` | Inversion+blank-row parity verified solvable `3×3`, `4×4`, `5×5` boards, multi-tile row/col slide, save/resume | Click aligned tile / Arrows |
| 22 | **Solitaire** | `solitaire` | Complete Klondike (`Draw 1` & `Draw 3`), smart auto-move, undo stack, Replay Deal, Auto-Finish, save/resume | Click card/stock, `U` undo |
| 23 | **Reaction Test** | `reaction-test` | `performance.now()` millisecond precision across Signal Flash (5 rounds + false-start detection), Target Acquisition (15), Directional Reflex (10) | Click / Space / Arrows |
| 24 | **Typing Challenge** | `typing-challenge` | Native DOM & mobile keyboard support; 15s/30s/60s sprints, Prose quotes, Rust code drills; live Net/Raw WPM & accuracy; lazy-loaded JSON corpus | Keyboard, `Tab` quick restart |

## Original Playground Games (`crates/games-original` — 4 Games)

| # | Game | Slug | Concept & Mechanics | Controls |
|---|---|---|---|---|
| 25 | **Gravity Shift** | `gravity-shift` | 4-way vector-gravity chamber puzzler: 12 handcrafted chambers + Endless Vault, mid-air shift charges, Flux Orbs, laser switches, key shards, save/resume | WASD / Arrows / Swipe / D-pad, `R` reset |
| 26 | **Circuit Break** | `circuit-break` | Energy routing & thermal-overload puzzle: 12 solvable-by-construction topologies, generators, dampeners (`-1`), receivers, max-load overload detection, undo, save/resume | Click conduit to rotate 90°, `U` undo, `R` reset |
| 27 | **Orbital Rush** | `orbital-rush` | Concentric 4-ring reflex arcade: Resonance Node combos, Warp Gates, telegraphed radial Solar Flares, counter-orbiting shards, Phase Boost invulnerability | W/S switch rings, D/Space boost, A brake |
| 28 | **PrismPulse** | `prism-pulse` | Chromatic laser optics lab: 3-bit additive RGB beam mixing (`R/G/B/Y/M/C/W`), reversible mirror/splitter cycle, loop-guarded raycaster, 10 labs, undo, save/resume | Click amber-framed optic to cycle, `U` undo, `R` reset |
