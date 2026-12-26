# 10 — Opponent-aware draft

**Status:** built. The scoring and the test described here were replaced in December 2026 by the ones in specs/03-draft.md. What it taught still holds: a known opponent adds 1 to 2 points to how often the real pick or ban is in the top 5, because most of what a team picks is what everybody picks at the time.

## Why
Scout knows an opponent's habits and Draft plans a Fearless series, but they don't
meet: suggestions treat every opponent as an average pro team. A coach should choose
the next opponent once and have the whole series planned around that team.

## Goals
- Choose an opponent in Draft, or with "Prepare against" in Scout.
- See each opposing player's champions, and what they have left as bans and Fearless
  locks remove them.
- See the opponent's habits as evidence on every suggestion they affect.
- Let those habits change the ranking **only if a test on past drafts shows it helps**.
- Measure suggestions on games 2–5, not only game 1.

## Not in this version
- Editing the opponent's lineup, comparing several opponents, a profile of our own team.
- A demo mode without match data. Without data there are no teams to choose.

## What would make it a failure
- A ranking that moved because of the opponent, with no line saying why.
- A habit shown without its number of games.
- Accuracy numbers that used games played after the draft being tested.

## Approaches considered
1. **Evidence only.** Show the habits, keep today's order. Low risk, but the top ban can
   still ignore the opponent.
2. **Test-gated ranking (chosen).** Evidence always; the ranking uses it only if it
   passes the test below. More work, and it falls back to approach 1.
3. **A model per team.** Most tailored, but too few games per team, and hard to explain.

## What the coach sees
Numbers are invented.

```
Series    Game 2 of 3 · 1–0
Opponent  [Team X ▾]  48 games, latest 2026-10-03
  Top  Player A  K'Sante 9 (6W)  Gnar 5 (3W)  Jax 4 (1W) …      8 of 11 left
  Mid  Player B  Ahri 12 (8W)  [Azir 7: locked, game 1] …       5 of 9 left

Suggested bans for Blue
  1 Ahri   Player B picked it in 12 of 40 games, won 8
           Picked or banned in 68% of games, n = 412
```

- Each player's six most-played champions show, most picks first. Unavailable ones are
  greyed with the reason: banned, picked, or locked in game N. "N left" counts the
  player's whole pool.
- Wins show only next to the number of picks, never alone.
- On the opponent's turn, the list (already scored from their side) shows what they
  will probably do, headed "Likely bans" or "Likely picks" for that team.
- Messages: "Match data is still loading", "Opponents need the match data (Settings)",
  "No games for this team".
- The opponent is kept through Reset, the next game and End series, and saved with the
  draft. "None" removes it and gives today's behaviour exactly.

## The profile (`crates/draft-engine/src/opponent.rs`)
A pure function from games, oldest first, and a team id. It is computed when needed and
never stored in the model file.

- **Lineup:** the team's five players in its latest valid game, with their roles there.
- **Player pool:** champions picked in the player's latest `POOL_GAMES = 40` valid games,
  **for any team**, with picks, wins and games whose result is known.
- **Team bans:** how often the team banned each champion in its latest 40 valid games.
- All games of a series count, not only game 1: later Fearless games show how deep a
  pool goes.
- A player without a known role is listed but doesn't affect the ranking.
- `None` when the team has no valid game.

## Scoring
See specs/03-draft.md. The players' picks move our bans and their likely picks. What others ban against the team moves our bans. What the team usually bans is shown and moves nothing: it didn't help to predict its bans. What it banned earlier in the series does.

The profile belongs to a **side** of the draft, not to "the enemy of `our_side`": `draft_view` flips `our_side` to score the opponent's turn. Our own picks don't use it.

## App
- The draft holds the opponent's team id and name, saved in `draft.json`. If the match data no longer has the team, the name stays with a message.
- `DraftView` gains the opponent panel (team, games, latest date, players and pools with
  their availability). A command sets or clears the opponent.
- The team list is Scout's. The Draft screen reloads when the games finish loading.
- Their habits have their own column: a player's picks, or on their ban turn how often they ban it.

## Constraints
- Match data and anything derived from it stay out of git. Test on invented games; the
  tests on real data are `#[ignore]`.
- Use only in-game names and results from the match data. Its license forbids combining
  it with other data to profile individuals.
- The app offers options with reasons. It never picks for the coach.

## Tests
- **Profile** (`tests/opponent.rs`): line-up from the latest game; a player's games for a former team count; only the latest 40 count; invalid games don't; an unknown team gives `None`.
- **Ranking** (`tests/against.rs`): a champion a player often picks rises in our bans, not once that player's role is filled; few or old games move it less; the opponent on Red mirrors the opponent on Blue.
- **App:** availability reasons; "left" counts; the opponent survives reset, next game, end series and restart.
- **Interface:** picker, panel, "Prepare against", and the three messages.
