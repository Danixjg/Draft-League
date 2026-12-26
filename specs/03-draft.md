# 03 — Draft engine (`crates/draft-engine`)

One scoring core with two views: bans and picks. Every suggestion carries evidence with its sample size. The app offers options with reasons and never picks for the coach.

## Draft order
Bans 1 2 1 2 1 2, picks 1 2 2 1 1 2, bans 2 1 2 1, picks 2 1 1 2, where team 1 drafts first. A team can use a ban turn without banning (`skip_ban`): they ran out of time, or lost it to a penalty.

**Side and draft order are separate** (First Selection, since 2026). The team that has the choice takes a side or a place in the draft order, and the other team chooses the rest. After game 1 the loser of the last game has it. In the 2026 match data red drafted first in 143 of 212 LCS games and 96 of 232 LEC games; before 2026, never. `DraftState::arrange` changes either at any time and keeps what was entered. All but 2 of the 1,718 complete real drafts can be entered turn by turn; in those two, GRID filed two neighbouring actions the wrong way round.

`DraftState` is plain data: `apply` and `undo`, no hidden state. Champions in `locked` can't be banned or picked by either team.

## Series and Fearless
`Series { best_of, games }` asks for each game's starting state. Its fields are private and deserialising checks them like `Series::new`, so every series obeys these rules:

- `best_of` is 1, 3 or 5. The series is over when a team has won the majority (results are optional) or every game was played.
- Every champion **picked** in an earlier game is locked for both teams. Bans don't carry over, but the draft remembers who made them, because teams repeat them.
- `finish_game` records a complete draft, `next_game` gives the next one with its locks, `reopen_last_game` takes the last one back.

## Scoring
A suggestion's score is how likely a pro team is to take that champion now.

**Picks in a role.** Four reasons, all logarithms, with learned weights. A team's first three picks and its last two have their own, because the last ones follow what is popular less:

| Reason | What it is | First three | Last two |
|---|---|---|---|
| Lately | How often it is picked in the role when it is open. A game counts half after 14 days, about a patch | 1.00 | 0.72 |
| Player | How often the player in that role picks it. A game counts half after 28 days. Unknown player: the usual rate | 0.46 | 0.37 |
| Lane | How much more often than usual it is played into the lane opponent's champion | 0.65 | 0.42 |
| Partner | The same next to the bot champion for a support, and the other way round | 1.58 | 0.82 |

"When it is open" matters: a champion that is always banned, or locked by the series, isn't unpopular.

**Picks in any role** add up the open roles, each weighted by how often pros fill it at that point of the draft.

**Bans** weigh how often the champion is banned when it is open, how often it is picked in the other team's open roles, and how often their players pick it. Two more reasons know the teams:

- **What others ban against them.** A ban counts half after 28 days. An unknown team starts from the usual rate.
- **What this team banned earlier in the series.** Of a team's first three bans in one game, 6 in 10 come back in the next when they are still open. Of its last two, 2 in 10 do. So the two have their own weights.

A team's first three bans and its last two have their own weights, as for picks.

**The score is honest up to about 40%.** Over all held-out turns, what it calls 12% happens 10 to 14% of the time, and 35% happens 30 to 33%. Above 40% it is too sure when any role is open (it says 47%, it happens 27%), so the interface never shows a higher figure than "more than 25%" there.

**Reasons shown** are plain counts a coach can check: the player's games, the lane and the partner, the latest 100 games, games won, roles, bans of others against the team, and the game in which this team banned it before. Win rate and what a team usually bans don't move the ranking: on the validation series they didn't help.

## Training
`cargo setup` trains it (`--retrain` to do it again) and writes `.cache/models/draft.bin` and `.cache/metrics/draft.json`. Settings shows the results.

- The **weights** are fitted on the training series (a conditional logit, `logit.rs`). Every draft is seen with only the games before it. Held-out series are left out entirely.
- The settings around them (the half-lives, the smoothing) were chosen on a fifth of the training series. The results barely move with them.
- The **counts** in the saved model come from every game, held-out ones too: a coach drafts with everything played so far. When the app has read the match data, it counts again, so newer games take effect without training.

**Measured on the held-out series** (`evaluate.rs`): is the real ban or pick in the top 5? It must beat two lists anyone could make, in every cut: all games, this year's, first and later games, and with match data a week or a month old.

```bash
cargo test --release -p draft-engine --test metrics -- --ignored --nocapture
```

**What this replaced** (December 2026). The first model counted all games alike, however old, and only first games of the training series. On the 690 held-out picks since March 2026, with the role known, it had the real one in the top 5 62% of the time, behind a list of the players' most-played champions. It is 77% now. Over all held-out games, picks in any role went from 39% to 60%, and bans from 35% to 55%.

**The two ban reasons that know the teams** came later that month. Bans went from 55% to 60%, and in later games of a series from 56% to 64%.
