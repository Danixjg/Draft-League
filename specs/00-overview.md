# 00 — Overview

## Product
Breaking League prepares a team for a Fearless series against a known opponent. It never touches the running game and never talks to the League client.

- **Scout:** what a team picks, bans and gets banned, how that changes through a series, and which objectives it takes first.
- **Replay:** a real series turn by turn, with what the app would have shown that day, and how each game went after its draft.
- **Draft:** a best-of series in which picks lock game by game, with ban and pick suggestions that know the players of both teams.
- **Scrims:** a team's own practice games, saved from Draft, then found, corrected and deleted. Desktop only, on one computer.

**The bar for a feature:** it does its job really well, shown on matches it has never seen or by a coach using it, or it isn't in the app. What missed the bar is listed in [Removed](#removed), so nobody builds it again without a better idea.

The hackathon build uses GRID pro match data (LCK, LEC, LTA and LCS, 2025–26). **Everything trained on or derived from it is hackathon-only** (data licence).

## Crates

| Crate | What it does | Spec |
|---|---|---|
| `core-model` | Shared types and the held-out split | 01 |
| `champions` | Champion names and icons from Data Dragon | 01 |
| `grid-adapter` | GRID feeds → games: draft, line-ups, roles, first objectives, and how each game went | 02 |
| `draft-engine` | Suggestions, series, teams, training, the chance to win a game under way | 03, 10, 15 |
| `scrims` | One saved scrim: its data, text and checks | 14 |
| `views` | What each screen shows | 06 |
| `app` | Desktop app: Tauri commands, files, downloads | 06 |
| `web` | Web version, compiled to WebAssembly | 12 |
| `setup` | `cargo setup`: from a clean clone to the running app | README |

`ui/` is the Svelte interface, `e2e/` the smoke test. `core-model` ← `champions` ← `grid-adapter`, `draft-engine` ← `scrims` ← `views` ← `app`, `web` ← `setup`.

## Conventions
- **Rust 2021, stable toolchain.** All analysis lives in Rust; the interface only renders.
- **Windows is the primary target.** Linux must build and pass the tests. Use `std::path`; no hardcoded separators.
- **IDs are `String` newtypes.** Never join on names.
- **Time is game time** in seconds from `game.clock.currentSeconds`, which leaves pauses out.
- **Held-out split:** a series is in the test set if `fnv1a(series_id) % 5 == 0` (`core_model::split::is_test`). Split by series, never by game.
- **The model** goes in `.cache/models/` (ignored). Never commit it.

## Facts verified in the data (don't derive them again)
- 745 series, 1,741 games; 1,697 of them valid. One series (`2885343`) has two feed sessions. Skip invalid sessions in training and statistics.
- **Red can draft first** since 2026: 239 of 444 LCS and LEC games. See 03.
- Every event plays **hard Fearless**: none of the 2,020 real picks in games 2–5 was locked. In draft statistics a locked champion counts as not open, never as not wanted.
- Of the finished games, 18 have 8 or 9 bans: teams do lose a ban. 3 have no draft events.
- `seriesState` is partial unless `includesFullState: true`. Removals are explicit `!` events.
- Player `roles` is always empty; roles are inferred (02).

## Removed
In December 2026 the app was cut to what earns its place. The code is in git before that change.

| Feature | Why it went |
|---|---|
| Item builds | No better than the champion's most-bought items: 80.2% against 79.7% |
| Pick-order plan | Worse than the plain list. Of the five champions it planned, teams picked 14.9%; of the top five suggestions, 18.6% (294 held-out drafts) |
| Map habits | Too thin to act on: a jungle start in 81% of games, a lane swap known in 47%, an invade in 20% |
| Post-game review, video lessons, puzzles, next-minute predictions | Another job, for players after a game. Right about half the time (54%). What Replay says about a game ([15](15-game-story.md)) isn't this review: it shows gold, deaths and objectives, and judges nobody's play |
| Live champ select, Ranked Solo | Never tried in a real client. The suggestions come from pro drafts, and it knew neither opponent nor series |
| Champion and item library | Data Dragon and every wiki have it |
| Typed-in champion pools | A chore. The match data has the players' real pools |

## Definition of done
Failing test first → code → tests pass → formatting and lints clean → a PR that says what changed, which tests are new, and any new dependency with its reason.
