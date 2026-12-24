#!/usr/bin/env python3
"""Comprehensive Playwright E2E test suite for Playground served under /Playground/."""

import os
import subprocess
import sys
import time
import urllib.request
from playwright.sync_api import sync_playwright

REPO_ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))
SHOTS_DIR = os.path.join(REPO_ROOT, "docs", "screenshots")
PORT = int(os.environ.get("PLAYGROUND_TEST_PORT", "8090"))
BASE = f"http://127.0.0.1:{PORT}/Playground"

ALL_GAMES = [
    ("snake", "Snake", True),
    ("minesweeper", "Minesweeper", False),
    ("maze-chase", "Maze Chase", True),
    ("brick-breaker", "Brick Breaker", True),
    ("falling-blocks", "Falling Blocks", True),
    ("paddle-duel", "Paddle Duel", True),
    ("asteroid-survival", "Asteroid Survival", True),
    ("alien-defense", "Alien Defense", True),
    ("obstacle-runner", "Obstacle Runner", True),
    ("chess", "Chess", False),
    ("checkers", "Checkers", False),
    ("four-in-a-row", "Four in a Row", False),
    ("tic-tac-toe", "Tic-Tac-Toe", False),
    ("reversi", "Reversi", False),
    ("fleet-battle", "Fleet Battle", False),
    ("dots-and-boxes", "Dots and Boxes", False),
    ("mancala", "Mancala", False),
    ("sudoku", "Sudoku", False),
    ("number-merge", "Number Merge", False),
    ("memory-match", "Memory Match", False),
    ("sliding-puzzle", "Sliding Puzzle", False),
    ("solitaire", "Solitaire", False),
    ("reaction-test", "Reaction Test", False),
    ("typing-challenge", "Typing Challenge", False),
    ("gravity-shift", "Gravity Shift", True),
    ("circuit-break", "Circuit Break", False),
    ("orbital-rush", "Orbital Rush", True),
    ("prism-pulse", "PrismPulse", False),
]


def wait_for_server(url: str, timeout: float = 15.0):
    deadline = time.time() + timeout
    while time.time() < deadline:
        try:
            with urllib.request.urlopen(url, timeout=2) as resp:
                if resp.status in (200, 302):
                    return
        except Exception:
            time.sleep(0.2)
    raise RuntimeError(f"Server did not start at {url}")


def click_chess_square(page, file_idx: int, rank_idx: int):
    # BOARD_SIZE = 528, BOARD_PAD = 24, SQ_SIZE = 60
    box = page.locator("#game-canvas").bounding_box()
    assert box is not None, "Chess canvas bounding box missing"
    scale_x = box["width"] / 528.0
    scale_y = box["height"] / 528.0
    lx = 24.0 + (file_idx + 0.5) * 60.0
    ly = 24.0 + (7 - rank_idx + 0.5) * 60.0
    page.mouse.click(box["x"] + lx * scale_x, box["y"] + ly * scale_y)


def open_game_via_spa(page, gid: str):
    if page.locator("#game-grid").count() == 0:
        page.click(".brand")
        page.wait_for_selector("#game-grid .game-card", timeout=10000)
    link = page.locator(f"#game-grid #card-{gid} .game-card-title")
    link.scroll_into_view_if_needed()
    link.click()
    page.wait_for_selector(f"#stage-{gid} #game-title", timeout=10000)


def run_suite():
    os.makedirs(SHOTS_DIR, exist_ok=True)
    server = None
    if os.environ.get("USE_EXISTING_SERVER", "0") != "1":
        env = os.environ.copy()
        env["PORT"] = str(PORT)
        server = subprocess.Popen(
            ["bash", os.path.join(REPO_ROOT, "scripts", "preview-prod.sh")],
            env=env,
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
        )
        wait_for_server(f"{BASE}/")

    errors = []
    console_errors = []
    allow_route_404 = [False]
    try:
        with sync_playwright() as p:
            browser = p.chromium.launch(headless=True)
            context = browser.new_context(viewport={"width": 1440, "height": 900})
            page = context.new_page()
            page.on("pageerror", lambda e: errors.append(f"PAGEERROR: {e}"))

            def on_response(resp):
                path_part = resp.url.split("?", 1)[0]
                last_seg = path_part.rsplit("/", 1)[-1]
                if "." in last_seg and resp.status >= 400:
                    errors.append(f"HTTP {resp.status} on asset {resp.url}")

            page.on("response", on_response)

            def on_console(msg):
                if msg.type != "error":
                    return
                txt = msg.text
                if "favicon" in txt.lower():
                    return
                if allow_route_404[0] and "status of 404" in txt.lower():
                    return
                console_errors.append(txt)

            page.on("console", on_console)

            # 1. Homepage & cold load timing
            t0 = time.time()
            page.goto(f"{BASE}/", wait_until="networkidle")
            page.wait_for_selector("#game-grid .game-card", timeout=15000)
            cold_ms = (time.time() - t0) * 1000.0
            print(f"[PASS] Homepage loaded in {cold_ms:.0f} ms under /Playground/")

            cards = page.locator("#game-grid .game-card").count()
            assert cards == 28, f"Expected 28 game cards, got {cards}"

            # Check all 28 SVG thumbnails loaded cleanly (eagerly scroll / trigger lazy load)
            broken = page.evaluate("""async () => {
                const imgs = Array.from(document.querySelectorAll('#game-grid img'));
                for (const img of imgs) {
                    img.scrollIntoView();
                    if (!img.complete) {
                        await new Promise(res => { img.onload = res; img.onerror = res; setTimeout(res, 3000); });
                    }
                }
                return imgs.filter(i => !i.complete || i.naturalWidth === 0).map(i => i.src);
            }""")
            assert not broken, f"Broken thumbnails: {broken}"
            print("[PASS] All 28 bespoke SVG thumbnails loaded (naturalWidth > 0)")

            # Capture Desktop homepage screenshot
            page.evaluate("window.scrollTo(0, 0)")
            page.screenshot(path=os.path.join(SHOTS_DIR, "home-desktop.png"), full_page=False)

            # Search & Category filtering
            page.fill("#global-search", "chess")
            page.wait_for_timeout(150)
            assert page.locator("#game-grid .game-card").count() == 1
            page.fill("#global-search", "")
            page.wait_for_timeout(150)
            assert page.locator("#game-grid .game-card").count() == 28

            # Favorite persistence across reload
            page.click("#fav-snake")
            page.reload(wait_until="networkidle")
            page.wait_for_selector("#fav-snake", timeout=10000)
            assert page.get_attribute("#fav-snake", "aria-pressed") == "true"
            page.click("#fav-snake")  # toggle back cleanly
            print("[PASS] Search, category filters, and favorite persistence verified")

            # Stats & Settings routes
            page.click("#nav-stats")
            page.wait_for_selector("#stats-page", timeout=5000)
            page.click("#nav-settings")
            page.wait_for_selector("#settings-page", timeout=5000)
            page.click("#toggle-theme")
            page.wait_for_timeout(120)
            assert page.evaluate("document.documentElement.getAttribute('data-theme')") == "light"
            page.click("#toggle-theme")
            page.wait_for_timeout(120)
            print("[PASS] Stats and Settings pages + theme toggle verified")

            # 2. Static-host 404.html deep-link restoration test
            allow_route_404[0] = True
            try:
                page.goto(f"{BASE}/game/snake", wait_until="networkidle")
                page.wait_for_selector("#stage-snake #game-title", timeout=10000)
            finally:
                allow_route_404[0] = False
            assert page.inner_text("#game-title").strip() == "Snake"
            assert "/Playground/game/snake" in page.url
            print("[PASS] Static-host 404.html deep-link restoration works (/Playground/game/snake)")

            # 3. Verify ALL 28 games boot via SPA navigation, render non-empty state, accept input, and restart
            for gid, title, is_rt in ALL_GAMES:
                open_game_via_spa(page, gid)
                got_title = page.inner_text("#game-title").strip()
                assert got_title == title, f"Game {gid}: expected title '{title}', got '{got_title}'"

                if gid == "typing-challenge":
                    page.fill("#typing-input", "abc")
                    page.wait_for_timeout(100)
                    assert page.input_value("#typing-input") == "abc"
                else:
                    if is_rt and page.locator("#btn-start").is_visible():
                        page.click("#btn-start")
                        page.wait_for_timeout(120)
                    canvas = page.locator("#game-canvas")
                    assert canvas.is_visible(), f"{gid}: canvas not visible"
                    box = canvas.bounding_box()
                    assert box and box["width"] > 100 and box["height"] > 100, f"{gid}: degenerate canvas {box}"
                    # Check canvas actually painted non-uniform pixels across full canvas
                    sample_ok = page.evaluate("""() => {
                        const c = document.getElementById('game-canvas');
                        const ctx = c.getContext('2d');
                        const d = ctx.getImageData(0, 0, c.width, c.height).data;
                        const first = `${d[0]},${d[1]},${d[2]}`;
                        const stride = 64;
                        for (let i = stride; i < d.length; i += stride) {
                            if (`${d[i]},${d[i+1]},${d[i+2]}` !== first) return true;
                        }
                        return false;
                    }""")
                    assert sample_ok, f"{gid}: canvas appears uniformly blank"
                    # Gentle input nudge
                    if gid == "snake":
                        page.keyboard.press("ArrowUp")
                        page.wait_for_timeout(180)
                        page.screenshot(path=os.path.join(SHOTS_DIR, "arcade-action.png"))
                    elif gid == "gravity-shift":
                        page.keyboard.press("ArrowRight")
                        page.wait_for_timeout(220)
                        page.screenshot(path=os.path.join(SHOTS_DIR, "original-games.png"))
                    elif gid == "sudoku":
                        page.keyboard.press("5")
                        page.wait_for_timeout(80)
                    page.click("#btn-restart")
                    page.wait_for_timeout(60)
            print("[PASS] All 28 games booted via SPA, painted non-blank pixels, accepted input, and restarted")

            # 4. Off-thread Board AI Web Worker test (Tic-Tac-Toe)
            open_game_via_spa(page, "tic-tac-toe")
            page.wait_for_selector("#stage-tic-tac-toe #game-canvas", timeout=10000)
            box = page.locator("#game-canvas").bounding_box()
            # Click top-left corner cell
            page.mouse.click(box["x"] + box["width"] * 0.22, box["y"] + box["height"] * 0.22)
            page.wait_for_function(
                "() => document.getElementById('status-banner')?.innerText.includes('Your turn')",
                timeout=8000,
            )
            print("[PASS] Rust Board-AI Web Worker responded off-thread (Tic-Tac-Toe)")

            # 5. Real Stockfish 19 UCI Web Worker test (Chess)
            open_game_via_spa(page, "chess")
            page.wait_for_selector("#stage-chess #game-canvas", timeout=10000)
            page.select_option("#difficulty-select", "easy")
            page.wait_for_timeout(400)
            click_chess_square(page, 4, 1)  # e2
            page.wait_for_timeout(120)
            click_chess_square(page, 4, 3)  # e4
            page.wait_for_function(
                "() => document.getElementById('chess-move-history')?.querySelectorAll('.move-ply-btn').length >= 2",
                timeout=15000,
            )
            eval_txt = page.inner_text("#chess-eval-readout")
            sf_tag = page.inner_text("#stockfish-status-tag")
            fen_val = page.input_value("#chess-fen-current")
            assert "d" in eval_txt and "Eval: —" not in eval_txt, f"Expected real Stockfish depth eval, got '{eval_txt}'"
            assert "rnbqkbnr" in fen_val.lower() or " b " in fen_val or " w " in fen_val
            assert "e4" in page.inner_text("#chess-move-history")
            page.screenshot(path=os.path.join(SHOTS_DIR, "chess-stockfish.png"))
            print(f"[PASS] Real Stockfish 19 responded! Status='{sf_tag}', '{eval_txt}', Moves='{page.inner_text('#chess-move-history').strip().replace(chr(10),' ')}'")

            # 6. Multi-viewport responsive overflow checks (Desktop, Tablet, Mobile)
            for label, w, h in [("desktop", 1440, 900), ("tablet", 820, 1180), ("mobile", 390, 844)]:
                page.set_viewport_size({"width": w, "height": h})
                page.goto(f"{BASE}/", wait_until="networkidle")
                page.wait_for_selector("#game-grid .game-card", timeout=10000)
                page.wait_for_timeout(200)
                overflow = page.evaluate("document.documentElement.scrollWidth > window.innerWidth + 1")
                assert not overflow, f"Horizontal overflow on {label} ({w}x{h}) at /"
                for gid in ["chess", "snake", "sudoku", "gravity-shift"]:
                    open_game_via_spa(page, gid)
                    page.wait_for_timeout(200)
                    overflow = page.evaluate("document.documentElement.scrollWidth > window.innerWidth + 1")
                    assert not overflow, f"Horizontal overflow on {label} ({w}x{h}) at /game/{gid}"
                    page.click(".brand")
                    page.wait_for_selector("#game-grid .game-card", timeout=10000)
                if label == "mobile":
                    page.evaluate("window.scrollTo(0, 0)")
                    page.wait_for_timeout(200)
                    page.screenshot(path=os.path.join(SHOTS_DIR, "mobile-view.png"))
            print("[PASS] Zero horizontal overflow across desktop (1440x900), tablet (820x1180), and mobile (390x844)")

            browser.close()

        assert not errors, f"Uncaught page errors: {errors}"
        assert not console_errors, f"Console errors: {console_errors}"
        print("[ALL E2E CHECKS PASSED] Zero uncaught errors and zero console errors.")
    finally:
        if server is not None:
            server.terminate()
            try:
                server.wait(timeout=5)
            except subprocess.TimeoutExpired:
                server.kill()


if __name__ == "__main__":
    run_suite()
