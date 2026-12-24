#!/usr/bin/env bash
set -euo pipefail

TRUNK_VERSION="0.22.3"
WASM_BINDGEN_VERSION="0.2.130"
BINARYEN_VERSION="version_134.a"
STOCKFISH_VERSION="19.0.2"

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
export PATH="$HOME/.cargo/bin:$PATH"
if [ -n "${GITHUB_PATH:-}" ]; then
  echo "$HOME/.cargo/bin" >> "$GITHUB_PATH"
fi

# Ensure non-interactive shells load ~/.cargo/bin
if [ -f "$HOME/.bashrc" ]; then
  sed -i '/case \$- in/,/esac/d' "$HOME/.bashrc" 2>/dev/null || true
  grep -qxF 'export PATH="$HOME/.cargo/bin:$PATH"' "$HOME/.bashrc" || \
    echo 'export PATH="$HOME/.cargo/bin:$PATH"' >> "$HOME/.bashrc"
fi

echo "==> Checking Rust WASM target..."
if ! rustup target list --installed | grep -qx "wasm32-unknown-unknown"; then
  rustup target add wasm32-unknown-unknown
fi

mkdir -p "$HOME/.cargo/bin" "$HOME/.local"

echo "==> Checking trunk v${TRUNK_VERSION}..."
if ! command -v trunk >/dev/null 2>&1 || ! trunk --version | grep -q "${TRUNK_VERSION}"; then
  curl -sSL "https://github.com/trunk-rs/trunk/releases/download/v${TRUNK_VERSION}/trunk-x86_64-unknown-linux-gnu.tar.gz" \
    | tar -xz -C "$HOME/.cargo/bin"
fi

echo "==> Checking wasm-bindgen v${WASM_BINDGEN_VERSION}..."
if ! command -v wasm-bindgen >/dev/null 2>&1 || ! wasm-bindgen --version | grep -q "${WASM_BINDGEN_VERSION}"; then
  TMP_WB="$(mktemp -d)"
  curl -sSL "https://github.com/wasm-bindgen/wasm-bindgen/releases/download/${WASM_BINDGEN_VERSION}/wasm-bindgen-${WASM_BINDGEN_VERSION}-x86_64-unknown-linux-musl.tar.gz" \
    | tar -xz -C "$TMP_WB"
  cp "$TMP_WB/wasm-bindgen-${WASM_BINDGEN_VERSION}-x86_64-unknown-linux-musl"/wasm-bindgen* "$HOME/.cargo/bin/"
  rm -rf "$TMP_WB"
fi

echo "==> Checking binaryen wasm-opt (${BINARYEN_VERSION})..."
if ! command -v wasm-opt >/dev/null 2>&1 || ! wasm-opt --version | grep -q "134"; then
  TMP_B="$(mktemp -d)"
  curl -sSL "https://github.com/WebAssembly/binaryen/releases/download/${BINARYEN_VERSION}/binaryen-${BINARYEN_VERSION}-x86_64-linux.tar.gz" \
    | tar -xz -C "$TMP_B"
  rm -rf "$HOME/.local/binaryen"
  mv "$TMP_B"/binaryen-* "$HOME/.local/binaryen"
  ln -sfn "$HOME/.local/binaryen/bin/wasm-opt" "$HOME/.cargo/bin/wasm-opt"
  rm -rf "$TMP_B"
fi

echo "==> Checking Stockfish ${STOCKFISH_VERSION} lite & asm assets..."
mkdir -p "$REPO_ROOT/public/stockfish"
if [ ! -f "$REPO_ROOT/public/stockfish/stockfish-19-lite-single.wasm" ]; then
  TMP_SF="$(mktemp -d)"
  curl -sSL "https://registry.npmjs.org/stockfish/-/stockfish-${STOCKFISH_VERSION}.tgz" \
    | tar -xz -C "$TMP_SF"
  for f in stockfish-19-lite-single.js stockfish-19-lite-single.wasm stockfish-19-lite.js stockfish-19-lite.wasm stockfish-19-asm.js Copying.txt README.md; do
    if [ -f "$TMP_SF/package/bin/$f" ]; then
      cp "$TMP_SF/package/bin/$f" "$REPO_ROOT/public/stockfish/"
    elif [ -f "$TMP_SF/package/$f" ]; then
      cp "$TMP_SF/package/$f" "$REPO_ROOT/public/stockfish/"
    fi
  done
  rm -rf "$TMP_SF"
fi

echo "==> Checking clippy & rustfmt..."
if ! rustup component list --installed | grep -q "rustfmt"; then
  rustup component add rustfmt
fi
if ! rustup component list --installed | grep -q "clippy"; then
  rustup component add clippy
fi

echo "==> Setup complete:"
rustc --version
cargo --version
trunk --version
wasm-bindgen --version
wasm-opt --version
