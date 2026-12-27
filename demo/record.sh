#!/usr/bin/env sh
# Records Leafdict's README demo GIFs into docs/demo/ (and refreshes
# docs/window.png and docs/mdict.png) on an isolated virtual display.
# Usage: ./demo/record.sh [scene ...]
set -e
cd "$(dirname "$0")/.."
cargo build --release --locked
exec python3 demo/record.py "$@"
