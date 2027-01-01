# 13 — Replay (`crates/views/src/replay.rs`, `ui/src/screens/Replay.svelte`)

A series that was played, turn by turn: what the app would have shown that day, next to what the teams did. It answers "can I trust it?" on drafts a coach remembers, misses included.

## What it shows
- **A team and one of its series**, the latest first. It opens on Cloud9's latest one, won or lost.
- **Every turn of every game.** Click one, step with the buttons or the arrow keys, or press Play (2.5 s a turn).
- **How the game went**, as the last step of each game: the gold lead, a sentence about the team that lost, and the biggest swings. What it says and why is in [15](15-game-story.md). Play stays there for 10 seconds, because there is more to read.
- **The Draft screen's own five suggestions**, with their reasons and the real choice marked. On the other team's turn they are the likely bans or picks for that team.
- **Where the real choice was**: "LYON picked Azir: 2nd in our list, 1st for Mid." The list ranks every champion that was open, so a miss shows how far off it was.
- **The score** for the series: how many picks were in the five, how many in the five for their role, and how many bans.
- How likely each team was to win the series from there, what Fearless had locked, and what the other team's players had been playing.

## Rules
- **Only the past.** The counts come from the games before the series, and so does what is known of both teams. A game never sees itself, another game of its series, or anything later. How a game went is only shown after its draft and changes no turn.
- How much each reason counts is learned once for all (specs/03-draft.md), on the training series. So a training series helped to set those numbers, if little. Cloud9's latest series, against LYON on 3 October 2026, is held out.
- **The app's own rules play the draft** (`Sandbox`), so the replay can't show a screen the app wouldn't. A ban missing from the data is a lost ban, shown as "No ban".
- A series with a draft the rules refuse isn't offered. That is 2 of 728: GRID filed two of their actions the wrong way round.
- The team we look from is the one chosen. The habits of both teams' players count, as in Draft.

## Measured
On 24 December 2026, Cloud9's latest 14 series (43 games): 51% of picks in the five, 72% for their role, 52% of bans. That is below the 60%, 83% and 60% over all held-out games. Likely reason: the match data has 55 games from July to October 2026, after about 95 in each of April and May, and the suggestions live on recent games.

A replay takes about 50 ms on the desktop and 0.1 s in the browser.

## Tests
- `replay.rs`: the draft before every turn; places; only earlier games; the score; a lost ban; what is refused; the index; every turn is the same with and without what happened in the games.
- `game_story.rs` and `story.test.ts`: the facts, and their wording.
- `replay.test.ts` and `Replay.test.ts`: the wording, stepping over games, keys, Play, the last step with its panel for either team, and that the list can only be read.
