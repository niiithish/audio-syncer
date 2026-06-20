#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
SYNC_ONE="$ROOT/scripts/sync-one.sh"
FAILED=()
OK=0

if [[ ! -d "$ROOT/input" ]]; then
  echo "error: input/ directory not found" >&2
  exit 1
fi

JOBS=()
for dir in "$ROOT/input"/*/; do
  [[ -d "$dir" ]] || continue
  job="$(basename "$dir")"
  [[ "$job" == .* ]] && continue
  if [[ -f "$dir/original.mp3" && -f "$dir/sync.mp3" ]]; then
    JOBS+=("$job")
  fi
done

if [[ ${#JOBS[@]} -eq 0 ]]; then
  echo "No jobs found. Add folders under input/<job-name>/ with original.mp3 and sync.mp3"
  exit 1
fi

echo "Found ${#JOBS[@]} job(s): ${JOBS[*]}"
echo

for job in "${JOBS[@]}"; do
  echo "=== $job ==="
  if "$SYNC_ONE" "$job"; then
    OK=$((OK + 1))
  else
    FAILED+=("$job")
  fi
  echo
done

echo "Completed: $OK/${#JOBS[@]}"
if [[ ${#FAILED[@]} -gt 0 ]]; then
  echo "Failed: ${FAILED[*]}" >&2
  exit 1
fi