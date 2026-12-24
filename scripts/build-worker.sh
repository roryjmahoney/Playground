#!/usr/bin/env bash
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
export PATH="$HOME/.cargo/bin:$PATH"

OUT_DIR="$REPO_ROOT/public/workers"
mkdir -p "$OUT_DIR"

PROFILE_FLAG=""
PROFILE_DIR="debug"
if [ "${TRUNK_PROFILE:-release}" = "release" ] || [ "${BUILD_PROFILE:-}" = "release" ]; then
  PROFILE_FLAG="--release"
  PROFILE_DIR="release"
fi

echo "==> Building playground-ai-worker ($PROFILE_DIR)..."
cargo build --manifest-path "$REPO_ROOT/Cargo.toml" \
  -p playground-ai-worker \
  --target wasm32-unknown-unknown \
  $PROFILE_FLAG

WASM_IN="$REPO_ROOT/target/wasm32-unknown-unknown/$PROFILE_DIR/playground_ai_worker.wasm"
rm -f "$OUT_DIR/ai_worker.js" "$OUT_DIR/ai_worker_bg.wasm" "$OUT_DIR/ai_worker.d.ts" "$OUT_DIR/ai_worker_bg.wasm.d.ts"

wasm-bindgen "$WASM_IN" \
  --target no-modules \
  --no-typescript \
  --out-dir "$OUT_DIR" \
  --out-name ai_worker

if [ "$PROFILE_DIR" = "release" ] && command -v wasm-opt >/dev/null 2>&1; then
  echo "==> Optimizing ai_worker_bg.wasm with wasm-opt -Oz..."
  wasm-opt -Oz \
    --enable-bulk-memory \
    --enable-bulk-memory-opt \
    --enable-nontrapping-float-to-int \
    --enable-sign-ext \
    --enable-mutable-globals \
    --enable-reference-types \
    --enable-multivalue \
    "$OUT_DIR/ai_worker_bg.wasm" -o "$OUT_DIR/ai_worker_bg.wasm.opt"
  mv "$OUT_DIR/ai_worker_bg.wasm.opt" "$OUT_DIR/ai_worker_bg.wasm"
fi

ls -lh "$OUT_DIR"/ai_worker*
