#!/usr/bin/env bash
set -euo pipefail
REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
export PATH="$HOME/.cargo/bin:$PATH"

BUILD_PROFILE=release TRUNK_PROFILE=release bash "$REPO_ROOT/scripts/build-worker.sh"

cd "$REPO_ROOT"
trunk build --release --public-url /Playground/ --dist "$REPO_ROOT/dist"

# Ensure static assets required by GitHub Pages exist at dist root
cp -f "$REPO_ROOT/public/.nojekyll" "$REPO_ROOT/dist/.nojekyll"
cp -f "$REPO_ROOT/public/404.html" "$REPO_ROOT/dist/404.html"

# Sanity checks for /Playground/ subdirectory paths
grep -q '/Playground/' "$REPO_ROOT/dist/index.html" || {
  echo "ERROR: dist/index.html missing /Playground/ base path!" >&2
  exit 1
}

test -f "$REPO_ROOT/dist/workers/ai_worker.js"
test -f "$REPO_ROOT/dist/workers/ai_worker_bg.wasm"
test -f "$REPO_ROOT/dist/stockfish/stockfish-19-lite-single.js"
test -f "$REPO_ROOT/dist/stockfish/stockfish-19-lite-single.wasm"
test -f "$REPO_ROOT/dist/stockfish/Copying.txt"

mkdir -p "$REPO_ROOT/artifacts"
tar -czf "$REPO_ROOT/artifacts/playground-production-dist.tar.gz" -C "$REPO_ROOT/dist" .

echo "==> Production build complete. Bundle summary:"
ls -lh "$REPO_ROOT/dist"/*.wasm "$REPO_ROOT/dist/workers/ai_worker_bg.wasm" "$REPO_ROOT/dist/stockfish/stockfish-19-lite-single.wasm" "$REPO_ROOT/artifacts/playground-production-dist.tar.gz"
