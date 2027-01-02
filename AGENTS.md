# AGENTS.md — Breaking League (app repo)

Prepares a League of Legends team for a Fearless series against a known opponent. Rust workspace + Tauri 2 desktop app (thin TypeScript/Svelte UI), built by agents in parallel (JetBrains Air). Primary target: Windows.

## Read first
1. `specs/00-overview.md` — what the app does, the bar for a feature, conventions, facts about the data.
2. The spec of the crate you change.

**If we do something, we do it really well.** A feature has to do its job on matches it has never seen, or for a coach using it. If it doesn't, remove it: no half-working screens, no hidden switches, no code without a caller. `specs/00-overview.md` lists what was removed and why.

## Getting the data (once per machine)
Clone Cloud9's data repo **next to** this repo, never inside it, League files only:
```bash
git clone --filter=blob:none --sparse https://github.com/cloud9esports/stl-hackathon-2026-grid-starter.git
git -C stl-hackathon-2026-grid-starter sparse-checkout set lol meta
```
`git -C stl-hackathon-2026-grid-starter pull` brings in new data. Never copy, upload or re-host it; the license allows local use only, until the hackathon ends. `meta/*.csv` also holds VALORANT rows: filter on `title == "lol"`.

## Worktree per lane
Each lane works in its own git worktree next to the main checkout, never by switching branches in it:
```bash
git worktree add ../Breaking-League-<lane> -b agent/<lane>-<topic> origin/main
```
`Breaking-League/` (main) is for integration only. One branch per PR, cut from fresh `origin/main`; after a merge, start the next branch from the new `main`. All worktrees share `../stl-hackathon-2026-grid-starter`. The git stash is shared too: don't use bare `git stash`.

## Commands
| What | Command |
|---|---|
| Everything, from a clean clone (data, model, app) | `cargo setup` (`--no-launch`, `--retrain`) |
| Web version, in `target/web` | `cargo setup --web` (contains match data: read specs/12-web.md before publishing) |
| Web version in a container, at `http://localhost:8080` | `docker compose up --build` (needs the match data; the image holds none: specs/12-web.md) |
| Desktop app (dev) | `npx --prefix ui tauri dev` |
| **Green check** | `scripts/check.ps1` (Windows) or `scripts/check.sh`; `-Installer` / `--installer` adds the NSIS build |
| Windows installer | `npm --prefix ui ci` then `npx --prefix ui tauri build` |
| Champions of the latest patch | `cargo run -p champions --features refresh --bin refresh`, then rebuild |
| Golden fixtures | `python tools/fixtures/make_expected.py` → `.cache/fixtures/expected/` |
| Data tests | `cargo test --release --workspace -- --ignored` (after the fixtures; `STL_DATA_DIR` if the clone isn't the sibling) |
| Smoke test | `npm --prefix e2e ci` then `npm --prefix e2e test` (needs `tauri-driver`; see `e2e/run.mjs`) |
| Pre-commit check | `scripts/check-no-data.sh` or `scripts/check-no-data.ps1` |

Windows blocks PowerShell scripts by default, `npx` included. Run `Set-ExecutionPolicy -Scope Process Bypass` first: it lasts until you close the window.

A PR that adds a command adds a row here.

## Rules (all agents)
- **Never commit GRID data or anything derived from it** (`.zst`, `.jsonl`, `meta/` copies, extracts, trained models, caches), and never commit video files. Data lives in a sibling clone of Cloud9's repo; read it via `STL_DATA_DIR` (default `../stl-hackathon-2026-grid-starter`). Derived output goes in `target/` or `.cache/` (both ignored). Check `git diff --cached --name-only` before every commit; never `git add -A`.
- **Test data:** synthetic fixtures with invented values can be committed. Anything derived from GRID (golden summaries, labels, excerpts) lives in `.cache/` and is never committed; tests that need it are `#[ignore]` and run locally.
- **TDD.** Write the failing test first, then the code. No PR without tests.
- **Green = `scripts/check.ps1` (or `check.sh`) passes on your branch merged with the latest `main`.** It runs the no-data check, the UI build, type check and tests, `cargo fmt --check`, clippy `-D warnings` (default and `--all-features`) and `cargo test`. Add `-Installer` when you touch `crates/app`, `ui/` or the Cargo files. CI is configured for PRs targeting `main` and manual runs. Include local results in the PR description, especially if Actions is disabled. The project opens and builds in RustRover (`cargo tauri dev`).
- No `unwrap()`/`expect()` in library code; use `thiserror` errors. Binaries may use `anyhow`.
- Change `core-model` in a PR of its own: every crate builds on it.
- New dependencies must be listed in your PR description with the reason.
- Branch `agent/<lane>-<topic>`, one per PR; small PRs into `main`. Merge your own PR (`gh pr merge --merge`) once the check script is green on the latest `main` and no review thread is unresolved; don't wait for a bot review. Fix real findings with a test; bot comments that arrive after the merge go in a follow-up PR.
