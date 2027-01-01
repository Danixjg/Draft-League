# 02 — Match data (`crates/grid-adapter`)

GRID event feeds → one `GameRecord` per game. The only crate that knows GRID's format.

## Input
`$STL_DATA_DIR/lol/series.csv` and `lol/events_{id}_grid.jsonl.zst`, streamed line by line. Reading all 745 series takes about 11 s on 4 cores.

## What it reads
1. **Sessions:** a feed restarts at `grid-started-feed`. A game rolled back with `series-!started-game` is dropped.
2. **Drafts:** `team-picked-character` and `team-banned-character` in event order; their `!` forms undo the latest matching action until the game starts.
3. **Teams, line-ups, winner:** from the last full `seriesState` of the session.
4. **Roles** (GRID's field is always empty): the five players get the five roles that fit best, from the jungle and support items, minion and monster shares, positions from 2:00 to 8:00, and who stays with the support, because pro teams swap lanes (`src/roles.rs`). None of these depends on the champion.
5. **First objectives** (`src/firsts.rs`): the first blood, void grub, dragon, herald, tower and Baron, with the time and the side that took it. A clock that jumps more than 5 minutes needs a second envelope to confirm it: GRID sometimes sends a wild value.
6. **How the game went** (`src/course.rs`), for Replay ([15](15-game-story.md)):
   - **Gold:** each team's `totalMoneyEarned`, in tens, every 10 seconds to the end of the game. What a team earned in a step is kept, not its total, which makes the numbers small.
   - **Deaths:** every `*-killed-player`, with the time, the side of the one who died and their place in the line-up. Also the few whose killer isn't a player.
   - **Objectives:** Baron, the Elder Dragon, other dragons, Atakhan, the Rift Herald, towers and inhibitors, with the time and the side.
   - Nothing after the win counts, and a clock that steps back writes no step twice.

**A champion the bundled list doesn't have** (`crates/champions/data/champion.json`), such as one released since: its picks and bans are left out, and so is the player who had it. The rest of the game stays, and the other four players keep their roles, because the fifth still takes one. `SeriesData::unresolved_champions` says which names, and in how many games. The app shows them (specs/06-app.md).

## Tests
- Synthetic feeds with invented values for every rule above.
- `#[ignore]`, on the real data: the whole corpus parses in under 2 minutes and agrees with Cloud9's `meta/games.csv` and `meta/rosters.csv`; three series match an independent Python reading (01); a player's inferred role differs from their usual one in at most 1% of games; every valid game with a winner has its gold, with about 28 deaths and 21 objectives a game.

Expose clean data; don't interpret it.
