#!/usr/bin/env bash
set -euo pipefail
REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
export PATH="$HOME/.cargo/bin:$PATH"
TRUNK_PROFILE=debug bash "$REPO_ROOT/scripts/build-worker.sh"
cd "$REPO_ROOT"
exec trunk serve --port "${PORT:-8080}"
