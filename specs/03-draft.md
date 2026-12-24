# 03 — Draft engine (`crates/draft-engine`)

One scoring core with two views: bans and picks. Every suggestion carries evidence with its sample size. The app offers options with reasons and never picks for the coach.

## Draft order
Bans B R B R B R, picks B R R B B R, bans R B R B, picks R B B R. A team can use a ban turn without banning (`skip_ban`): they ran out of time, or lost it to a penalty.

`DraftState` is plain data: `apply` and `undo`, no hidden state. Champions in `locked` can't be banned or picked by either team.

## Series and Fearless
`Series { best_of, games }` asks for each game's starting state. Its fields are private and deserialising checks them like `Series::new`, so every series obeys these rules:

- `best_of` is 1, 3 or 5. The series is over when a team has won the majority (results are optional) or every game was played.
- Every champion **picked** in an earlier game is locked for both teams. Bans don't carry over.
- `finish_game` records a complete draft, `next_game` gives the next one with its locks, `reopen_last_game` takes the last one back.

## Scoring
Trained on **game 1 of each valid series**, without the held-out ones:

`v(c) = presence·P + win·(W − 0.5) + response·R + role_fit·F + pool·C`

- `P` = (picks + bans) / games. `W` = (wins + 2.5) / (picks + 5).
- `R` = how much more often a champion is taken after the enemy picked another, over pairs seen at least 5 times.
- `F` = the champion's share of games in the best open role, or in the chosen one.
- `C` = the opponent's comfort on it (specs/10-opponent-draft.md), for their side only.

**Bans** are what the enemy values most; **picks** what we do. The weights come from a grid search on part of the training series.

## Training
`cargo setup` trains it (`--retrain` to do it again) and writes `.cache/models/draft.bin` and `.cache/metrics/draft.json`. Settings shows the results.

**Measured on held-out series:** was the real ban or pick in the top 5? It must beat a ranking by popularity.

```bash
cargo test --release -p draft-engine --test metrics -- --ignored --nocapture
```
