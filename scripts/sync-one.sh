#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
BIN="$ROOT/tool/target/release/audio-syncer"

usage() {
  cat <<'EOF'
Usage: scripts/sync-one.sh <job-name>

Sync one lesson/job. Expects:
  input/<job-name>/original.mp3   (reference timeline)
  input/<job-name>/sync.mp3     (faster take to align)

Writes:
  output/<job-name>/sync_aligned.mp3
  output/<job-name>/segments.json

Example:
  scripts/sync-one.sh breathe-embrace
EOF
}

if [[ $# -ne 1 ]]; then
  usage
  exit 1
fi

JOB="$1"
IN_DIR="$ROOT/input/$JOB"
OUT_DIR="$ROOT/output/$JOB"
REFERENCE="$IN_DIR/original.mp3"
INPUT="$IN_DIR/sync.mp3"
OUTPUT="$OUT_DIR/sync_aligned.mp3"
REPORT="$OUT_DIR/segments.json"

for f in "$REFERENCE" "$INPUT"; do
  if [[ ! -f "$f" ]]; then
    echo "error: missing required file: $f" >&2
    exit 1
  fi
done

if [[ ! -x "$BIN" ]]; then
  echo "Building audio-syncer..." >&2
  (cd "$ROOT/tool" && cargo build --release)
fi

mkdir -p "$OUT_DIR"

echo "Syncing job: $JOB"
"$BIN" \
  --reference "$REFERENCE" \
  --input "$INPUT" \
  --output "$OUTPUT" \
  --report "$REPORT"

echo "Done: $OUTPUT"