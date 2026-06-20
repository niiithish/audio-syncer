#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"

printf "%-30s %-8s %-8s %-8s\n" "JOB" "INPUT" "OUTPUT" "STATUS"
printf "%-30s %-8s %-8s %-8s\n" "---" "-----" "------" "------"

for dir in "$ROOT/input"/*/; do
  [[ -d "$dir" ]] || continue
  job="$(basename "$dir")"
  [[ "$job" == .* ]] && continue

  has_in="no"
  [[ -f "$dir/original.mp3" && -f "$dir/sync.mp3" ]] && has_in="yes"

  has_out="no"
  [[ -f "$ROOT/output/$job/sync_aligned.mp3" ]] && has_out="yes"

  if [[ "$has_in" == "yes" && "$has_out" == "yes" ]]; then
    status="done"
  elif [[ "$has_in" == "yes" ]]; then
    status="pending"
  else
    status="incomplete"
  fi

  printf "%-30s %-8s %-8s %-8s\n" "$job" "$has_in" "$has_out" "$status"
done