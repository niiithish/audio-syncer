# Audio Sync — Workflow Reference

## Job folder convention

Each video/lesson is one **job** = one folder under `input/`.

| File | Role |
|------|------|
| `original.mp3` | Master timeline. Sentence start times come from here. |
| `sync.mp3` | Faster (or shorter-pause) recording of the **same script in the same order**. |

Output mirrors the job name:

```
output/<job>/sync_aligned.mp3
output/<job>/segments.json
```

## Choosing a job name

- Lowercase kebab-case: `breathe-embrace`, `lesson-03-deadlift`
- Stable — do not rename after first sync (output path depends on it)
- One pair per folder; no spaces in folder names

## Adding a new job (checklist)

- [ ] Create `input/<job>/`
- [ ] Copy `original.mp3` and `sync.mp3` into it
- [ ] Confirm both are the same lesson/script
- [ ] Run `scripts/list-jobs.sh` → status `pending`
- [ ] Run `scripts/sync-one.sh <job>`
- [ ] Open `output/<job>/segments.json` — scan warnings, `schedule_delay_secs`
- [ ] Listen to aligned MP3 against original in a player (same sentence starts)

## What the tool does (short)

1. Parakeet ASR → sentence + word timestamps on both files
2. Match sentences via word alignment
3. Cut sync audio at sentence boundaries (word edges, not mid-word)
4. Place each sentence at original start time; extend gaps when sync sentence is longer than reference gap
5. Export aligned MP3 + JSON report

## Timing expectations

- ~70–150 seconds per job (Parakeet on CPU, two files)
- Batch of 20: ~30–50 minutes sequential
- First run also compiles Rust (~1–2 min once)

## Example: breathe-embrace (reference job)

```
input/breathe-embrace/original.mp3
input/breathe-embrace/sync.mp3
→ output/breathe-embrace/sync_aligned.mp3
→ output/breathe-embrace/segments.json
```