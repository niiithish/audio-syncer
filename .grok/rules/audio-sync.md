# Audio Syncer project rules

- Source audio lives in `input/<job>/` only (`original.mp3`, `sync.mp3`).
- Generated audio lives in `output/<job>/` only.
- Rust code lives in `tool/`; run `scripts/build.sh` to compile.
- Use `scripts/sync-one.sh` or `scripts/sync-all.sh` — do not ad-hoc curl/wget paths.
- Load skill `.grok/skills/audio-sync/SKILL.md` for any sync/align task in this repo.
- Never commit `tool/target/` or generated MP3s under `output/` (gitignored).