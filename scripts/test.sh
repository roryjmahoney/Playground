#!/usr/bin/env bash
set -euo pipefail
REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
export PATH="$HOME/.cargo/bin:$PATH"

echo "==> Checking formatting..."
cargo fmt --manifest-path "$REPO_ROOT/Cargo.toml" --all -- --check

echo "==> Running native Clippy..."
cargo clippy --manifest-path "$REPO_ROOT/Cargo.toml" --workspace --all-targets -- -D warnings

echo "==> Running WASM Clippy..."
cargo clippy --manifest-path "$REPO_ROOT/Cargo.toml" -p playground-web -p playground-ai-worker --target wasm32-unknown-unknown -- -D warnings

echo "==> Running Rust unit & integration tests..."
cargo test --manifest-path "$REPO_ROOT/Cargo.toml" --workspace

if [ "${RUN_PROD_BUILD:-1}" = "1" ]; then
  echo "==> Building production bundle..."
  bash "$REPO_ROOT/scripts/build-prod.sh"
fi

if [ "${RUN_E2E:-1}" = "1" ] && [ -f "$REPO_ROOT/tests/e2e/test_playground.py" ]; then
  echo "==> Running Playwright E2E suite against /Playground/..."
  python3 "$REPO_ROOT/tests/e2e/test_playground.py"
fi

echo "==> All checks passed."
