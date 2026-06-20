# Audio Sync — Troubleshooting

## Missing model

```
parakeet model directory not found
```

Ensure voxtype model exists:

```bash
ls ~/.local/share/voxtype/models/parakeet-tdt-0.6b-v3-int8
```

Or pass `--model <path>` to the CLI.

## No aligned pairs / low similarity

- Confirm `original.mp3` and `sync.mp3` are the **same script**
- Re-export sync if content order differs
- Check for heavy background music/noise (re-record or cleaner source)

## `sync_gap` in verification

Small gaps (0.1–0.3s) between sync cuts are usually silence in the source — OK if `uncovered_sync_secs` < 1s.

## `schedule_delay_secs` on many sentences

Normal when sync was read faster with shorter pauses. Gaps in the output were extended; speech was not trimmed. Output may be slightly longer than reference.

## Sentence extends past next start (old behavior)

Fixed by scheduling — later sentences get `output_start` pushed back. If you still see overlap warnings **after** scheduling, report a bug.

## Wrong duration

- Output should be ≥ reference duration
- If much shorter: alignment failed (check `aligned_pairs` count)
- If much longer: many cascade delays — listen for excessive dead air; may indicate mismatched scripts

## ffmpeg / ffprobe errors

```bash
which ffmpeg ffprobe
```

Install if missing (Arch: `pacman -S ffmpeg`).

## Re-sync after fixing inputs

Safe to overwrite `output/<job>/sync_aligned.mp3` and `segments.json` — inputs are never modified.

## Manual inspection of cuts

In `segments.json`, for sentence N:

```json
{
  "reference_start": 10.48,
  "output_start": 10.48,
  "sync_start": 8.64,
  "sync_end": 12.24,
  "sync_text": "...",
  "schedule_delay_secs": 0.0,
  "gap_after_secs": 0.88
}
```

- Cut sync audio from `sync_start` → `sync_end`
- Place at `output_start` in the aligned file
- `gap_after_secs` is silence before the next sentence