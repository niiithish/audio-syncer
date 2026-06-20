---
name: audio-sync
description: >
  Align faster sync audio recordings to an original reference timeline by
  sentence-level gap padding (no speed changes). Use when syncing lesson audio,
  aligning sync.mp3 to original.mp3, batch-processing videos, running
  audio-syncer, or the user mentions audio-syncer, breathe-embrace lessons,
  parakeet/voxtype transcription for timing. Triggers: /audio-sync, sync audio,
  align sync, pad sentence gaps.
---

# Audio Sync Workflow

Project root: `/home/nithish/Work/audio-syncer`

## Layout

```
audio-syncer/
├── tool/                  # Rust CLI (audio-syncer binary)
├── input/<job>/           # Source pairs per video/lesson
│   ├── original.mp3       # Reference timeline (slower, master)
│   └── sync.mp3           # Faster take to align
├── output/<job>/          # Generated artifacts
│   ├── sync_aligned.mp3
│   └── segments.json      # Cut points, gaps, delays — inspect before trusting
├── scripts/               # Batch helpers
└── .grok/skills/audio-sync/   # This skill
```

## Before syncing a new job

1. Create `input/<job-name>/` (kebab-case, e.g. `lesson-02-squat`)
2. Place **exactly** these filenames:
   - `original.mp3` — reference recording
   - `sync.mp3` — faster sync recording (same script, same order)
3. Run `scripts/list-jobs.sh` to confirm the job shows `pending`

**Do not** put source or output files in `tool/` or repo root.

## Run sync

```bash
# Build once (or scripts auto-build)
/home/nithish/Work/audio-syncer/scripts/build.sh

# One lesson
/home/nithish/Work/audio-syncer/scripts/sync-one.sh <job-name>

# All ready jobs under input/
/home/nithish/Work/audio-syncer/scripts/sync-all.sh
```

Direct CLI (when paths are non-standard):

```bash
/home/nithish/Work/audio-syncer/tool/target/release/audio-syncer \
  --reference input/<job>/original.mp3 \
  --input input/<job>/sync.mp3 \
  --output output/<job>/sync_aligned.mp3 \
  --report output/<job>/segments.json
```

Dry-run (segments report only, ~2 min ASR per file):

```bash
... audio-syncer --reference ... --input ... --output /tmp/out.mp3 --dry-run --report output/<job>/segments.json
```

## After each sync — mandatory checks

Read `output/<job>/segments.json` and verify:

| Check | Pass criteria |
|-------|---------------|
| Sentence count | `aligned_pairs` length matches expected (~50–60 for lessons) |
| Cuts | Every pair has non-empty `sync_text`, `similarity` ≥ 0.65 |
| No overlap | No `output_overlap` in tool stdout; `schedule_delay_secs` > 0 is OK |
| Duration | `output_duration_secs` ≥ `reference_duration_secs` |

Inspect delayed sentences (`schedule_delay_secs > 0.01`) — gaps were extended so speech was not trimmed.

If verification fails: read `references/troubleshooting.md`, fix input naming or re-run; do not hand-edit MP3.

## Dependencies

- `ffmpeg`, `ffprobe` on PATH
- Parakeet model (default): `~/.local/share/voxtype/models/parakeet-tdt-0.6b-v3-int8`
- Override: `--model /path/to/parakeet-tdt-0.6b-v3-int8`

## Batch of ~20 videos

1. `scripts/list-jobs.sh` — see pending vs done
2. Add missing jobs under `input/<job>/`
3. `scripts/sync-all.sh` — processes every complete input folder sequentially (~2.5 min/job)
4. Re-run `list-jobs.sh`; spot-check 2–3 `segments.json` files
5. User listens to `output/<job>/sync_aligned.mp3`

## Agent rules

- **Always** use `original.mp3` + `sync.mp3` naming in `input/<job>/`
- **Never** speed up or trim sync speech; gap extension is the fix
- **Always** write outputs to `output/<job>/`, not beside inputs
- **Always** keep `segments.json` alongside aligned MP3
- Rebuild tool after code changes: `scripts/build.sh`
- For new jobs, copy structure from `input/breathe-embrace/` (reference example)

## See also

- `references/workflow.md` — naming, job checklist
- `references/troubleshooting.md` — common failures