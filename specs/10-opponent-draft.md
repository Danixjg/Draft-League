# 10 — Opponent-aware draft

**Status:** built and measured on the match data on December 22, 2026: both weights ended at 2.0 (results in
the README). None of the 2,020 real picks in games 2–5 was of a champion we had locked, so hard Fearless
holds across the data.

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
Two terms are added to `v(c)` (specs/03-draft.md):

- `pool · comfort(c)`, in the **opponent's** value of a champion:
  `comfort(c)` = the highest `picks(p, c) / (games(p) + 10)` over their players `p` whose
  role is still open. The `+ 10` makes small samples count for less.
  It reaches our bans (what they want) and their likely picks, because both use that
  value.
- `ban_habit · rate(c)`, in **their** likely bans only:
  `rate(c)` = `bans(c) / (games + 10)`.

Our own picks keep today's scoring. Both weights start at 0, so an untuned model ranks
exactly as today and still shows the evidence.

The profile belongs to a **side** of the draft, not to "the enemy of `our_side`":
`draft_view` flips `our_side` to score the opponent's turn.

## The test that decides
Run whenever the model is trained, reported in `metrics/draft.json` and in Settings.

1. **Replay** every valid game of the held-out series. For games 2–5, lock the champions
   both teams picked earlier in the series.
2. **Only the past:** each team's profile uses games from series that come earlier in the
   source's order (GRID's index is ordered by scheduled start). Games of the same series
   are left out, because the app won't have them either. Earlier test series
   may be history for later test series, but never while a weight is being chosen.
3. **Measure** top-5 hits without the profile, with it, and with a **stranger's** profile
   (the latest earlier team that isn't playing), for game 1 and games 2–5 separately. Any
   team's history says what is popular, so only a gain over the stranger shows that
   knowing *this* opponent helps:

   | Decision | Profile used | Weight |
   |---|---|---|
   | Bans | the other team's pools | `pool` |
   | Picks | the picking team's pools | `pool` |
   | Bans, as "likely bans" | the banning team's habits | `ban_habit` |

4. **Choose** each weight from {0, 0.5, 1, 2, 4} on the validation series, with the other
   weights already fixed. For `pool`, count ban and pick hits together. A weight above 0
   must beat both "without" and the stranger by at least 1 percentage point; otherwise it
   is 0.
5. **Confirm** on the held-out test series with the same rule. If a weight fails there, it
   is set to 0. The report keeps all results either way.

Also reported: the share of drafts where the team had history, and how many real picks
were of a champion we had locked. That number should be near 0; if it isn't, some events
didn't use hard Fearless and must be handled before trusting games 2–5.

Settings shows, for example: "Known opponent: bans 41.0% (33.0% without), used in the
ranking" or "… no gain, shown as evidence only". Existing game-1 metrics stay as they are.

## App
- The draft holds the opponent's team id and name, saved in `draft.json`. If the match data no longer has the team, the name stays with a message.
- `DraftView` gains the opponent panel (team, games, latest date, players and pools with
  their availability). A command sets or clears the opponent.
- The team list is Scout's. The Draft screen reloads when the games finish loading.
- New evidence lines come first: "{player} picked it in 12 of 40 games, won 8" and
  "They banned it in 14 of 40 games".

## Constraints
- Match data and anything derived from it stay out of git. Test on invented games; the
  tests on real data are `#[ignore]`.
- Use only in-game names and results from the match data. Its license forbids combining
  it with other data to profile individuals.
- The app offers options with reasons. It never picks for the coach.

## Tests (write first)
- **Profile:** lineup from the latest game; a player's games for a former team count;
  only the latest 40 count; invalid games don't; an unknown team gives `None`.
- **Scoring:** weights at 0, or no opponent, give exactly today's lists. With `pool` above
  0, a champion a player often picks rises in our bans; once that player's role is filled
  it doesn't. Three games of history move a champion less than thirty at the same rate.
  The opponent on Red gives the mirror of the opponent on Blue.
- **The decision:** on invented games where teams have strong habits, `pool` ends above 0;
  where habits are random, or mislead in the test series, it ends at 0. A game never sees itself, its series or later
  games. Games 2–5 lock both teams' earlier picks.
- **App:** availability reasons; "left" counts; the opponent survives reset, next game,
  end series and restart.
- **Interface:** picker, panel, "Prepare against", and the three messages.
