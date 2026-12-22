# Opponent-aware draft implementation plan

**Goal:** a coach chooses an opponent once; Draft shows their players' pools and habits,
and uses them in the ranking only if a replay of held-out drafts shows it helps.

**Architecture:** `draft-engine` gets a pure profile built from games (`opponent.rs`),
two scoring terms, and a replay that measures and gates them (`replay.rs`). The app
builds the profile from the games it already loads and passes it to the draft view.

**Spec:** `specs/10-opponent-draft.md`

## Global constraints
- `POOL_GAMES = 40`, shrink `+ 10`, weights from {0, 0.5, 1, 2, 4}, gain ≥ 1 percentage point.
- No opponent, or both weights 0, gives exactly today's lists.
- No GRID data or anything derived from it in git. No new dependencies.
- No `unwrap`/`expect` in library code. Failing test first.

## Review focus
- A player who played for both teams of the same draft's history: pool follows the player.
- A lineup player without a role: listed, never scored.
- An opponent whose id isn't in the loaded data: name kept, message, no crash.
- A champion in two players' pools: evidence names both, comfort takes the highest.
- Picks with an unknown result: never counted as losses.

## Branch 1: `agent/draft-opponent-engine` (from `main`)

- [ ] **Task 1: profile.** `crates/draft-engine/src/opponent.rs`, tests in `tests/opponent.rs`.
  `PoolEntry { champion, picks, wins, known_results }`,
  `PlayerPool { player, name, role: Option<Role>, games, champions }` (most picks first),
  `OpponentProfile { team, name, games, lineup, bans }`,
  `OpponentProfile::build(games: &[&GameRecord], team: &TeamId) -> Option<Self>` (games oldest first),
  `comfort(&self, c, roles) -> f32`, `ban_rate(&self, c) -> f32`.
- [ ] **Task 2: scoring and evidence.** `model.rs`, `plan.rs`. `Weights` gains `pool` and
  `ban_habit` (default 0); `MODEL_FORMAT = 3`; `Opponent { side, profile }`;
  `suggest_bans_against`, `suggest_picks_against`, `plan_pick_order_against` take
  `Option<Opponent>` and the existing methods pass `None`. Evidence kinds
  `PickedBy { player, wins, known_results }` and `BannedByTeam`, first in the list.
- [ ] **Task 3: replay and gate.** `replay.rs`: `tune_opponent(&mut DraftModel, games, champions, k)
  -> OpponentReport`, called by `fit`, stored as `DraftReport.opponent`, printed by `train`.

## Branch 2: `agent/app-opponent` (from branch 1 and `agent/app-save-draft`)

- [ ] **Task 4: sandbox and saving.** `Sandbox.opponent: Option<TeamRef { id, name }>`; kept
  through reset, next game and end series; saved in `draft.json`, optional when loading.
- [ ] **Task 5: view and commands.** `opponent_view.rs`: panel with availability, "left" counts
  and messages; `draft_set_opponent` command; evidence text; Settings metrics line.
- [ ] **Task 6: interface.** Picker and panel in Draft, "Prepare against" in Scout,
  "Likely bans/picks" heading. Check in the running app.
- [ ] **Task 7: real data (needs the match data).** Retrain, run the `#[ignore]` tests,
  update README numbers and `docs/demo.md`.
