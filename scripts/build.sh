#!/usr/bin/env bash
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT/tool"
cargo build --release
echo "Built: $ROOT/tool/target/release/audio-syncer"