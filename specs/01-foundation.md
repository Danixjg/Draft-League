# 01 — Shared types, champions, checks

## `core-model`
Pure types, no I/O: ids, `Draft`, `GameRecord` (event, date, teams, draft, line-ups with roles, winner, first objectives, and its course: gold every 10 seconds, deaths and objectives) and the held-out split. All are `Serialize + Deserialize + Clone + Debug + PartialEq`. The `specta` feature adds TypeScript types for the app. Every other crate builds on it, so change it in a PR of its own.

**Tests:** serde round-trip for every type; `is_test` is stable (golden values) and selects about 20% of the series.

## `champions`
Maps every spelling of a champion ("Wukong", "K'Sante", "Nunu & Willump") to its Data Dragon id.

- A snapshot of Riot's `champion.json` is vendored, so tests and the app work offline. `cargo run -p champions --features refresh --bin refresh` updates it to the latest patch.
- Data Dragon packs the 48×48 icons into a few sprite sheets; `champion.json` says where each one is. The app downloads the sheets into `.cache/ddragon/{version}/sprite/` on first start. They are Riot assets: never commit them.

**Tests:** every champion in the match data's `meta/characters.csv` resolves (`#[ignore]`, needs the data); every icon lies on its sheet.

## Checks
- `scripts/check.sh` and `scripts/check.ps1` define "green"; CI runs the same on Windows and Linux, plus the smoke test and the installer on Windows.
- `scripts/check-no-data.sh` / `.ps1` refuse to commit match data, caches, videos and scrim files.

## Golden fixtures
`tools/fixtures/make_expected.py` is an independent Python reading of three real series, checked against Cloud9's own `meta/` tables:

- `2980509`: a best-of-3 with every game valid;
- `2885343`: two feed sessions, the second an unfinished fragment;
- `2754536`: a finished game that GRID marks `valid: false`.

They are extracts of licensed data, so they go to `.cache/fixtures/expected/` and are never committed. Tests that read them are `#[ignore]`:

```bash
STL_DATA_DIR=../stl-hackathon-2026-grid-starter python tools/fixtures/make_expected.py
```

```bash
cargo test --release --workspace -- --ignored
```
