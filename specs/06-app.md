# 06 — App (`crates/app`, `crates/views`, `ui/`)

## Stack
- **Tauri 2.** `crates/app` owns all state; pure functions in `crates/views` turn it into what the screens show, tested without a window. The web version runs on the same functions (specs/12-web.md). `ui/` (TypeScript, Vite, Svelte 5) renders what the backend returns.
- **Commands and types** are generated into `ui/src/lib/bindings.ts` with `tauri-specta`, so the two sides can't drift: `UPDATE_BINDINGS=1 cargo test -p app bindings`.
- **Icons** come from the cached sprite sheets through Tauri's asset protocol. `<Icon name size>` draws a circle with a ring in the team's colour, greyscale when banned, initials while a sheet is missing. Always set `aria-label`.
- **Won is green and lost is orange** (`--won`, `--lost`), apart from the colours of the sides, because red can win. Never by colour alone: the word, or a filled dot and a ring.

## Start-up
- A missing or outdated model doesn't stop the app: suggestions come without statistics, a banner says so, and Settings says why.
- Missing icons download in the background.
- The first start reads every match on several threads. The result is kept in `.cache/games/scout.bin` until a match file or the app itself changes (`games_cache.rs`). The names of unknown champions are kept with it, so every start can tell about them.

## Screens
1. **Draft:**
   - Two columns with 5 bans and 5 picks each, the current turn highlighted.
   - Top 5 bans or picks for the side to move, each with its reasons. Picks are for any open role, or one the coach chooses.
   - Above them, what the match data lacks (`DataNotice.svelte`):
     - **Its age:** the date of the latest match the suggestions know. From 14 days on this is a warning with the number of days (specs/03-draft.md says why 14). The age goes by the coach's own calendar.
     - **Its gaps:** champions this app doesn't know, with the number of games each was in, and that the app needs a newer champion list (`match_data.rs`). Series that could not be read are told in the same place. Scout says this too, beside the number of games.
   - **Reasons are figures, not sentences**, in columns so the five can be compared: a bar for how likely (against the first), a count and bar for the latest 100 games, wins "of n", the matchup as an icon and "1.4×", the player's picks with a dot per game, how often others ban it against them, and the game in which this team banned it before. A column without anything in it isn't shown. A share under 20 games is shown as wins, not as a percentage. Every figure has its full sentence on hover and for screen readers (`reasons.rs`).
   - Series bar: start a best of 1, 3 or 5, record each result, see what is locked and who played it. With both teams known, how likely each is to win the series from here, as one split bar.
   - Opponent bar: each of their players' champions, or of ours, with a dot per game, filled when won; a tag for what is gone ("Game 1", "Banned"); a bar for what is left of the pool (specs/10-opponent-draft.md). More than ten games are shown as wins "of n". In a series, **Game 2**, **Game 3** and so on show the five champions each player is likely to pick then, and how often that was right in tests (specs/03-draft.md).
   - "We are … on … and draft …" sets our team (any in the data, Cloud9 to start with), the side and the order. Changing them keeps the bans and picks. After a loss, the series bar says who has First Selection.
   - Opens on game 1 of a best of 3, blue side, drafting first. "No ban" for a lost ban. Undo goes back through earlier games.
   - **Scrim: play every game** starts a block that goes on after a team has won most of its games. Once a game is finished, in a scrim or any other series, **Save as scrim** opens a form, filled in by the app and corrected by the coach (specs/14-scrims.md). Ending a scrim asks first if that would lose a game: a finished one that isn't saved, or a drafted one without a result.
   - Every change is saved to `draft.json` next to the settings and restored at start (`saved_draft.rs`), with which games were saved as scrims. A file that can't be restored is kept as `draft.json.bad`.
2. **Scout:** opens on the opponent, or on the team with most games. Choose a team → most picked, most banned, banned against them, first objectives. The three lists share one scale, so a bar can be compared across them. Objectives have how often the team took the first one, and a line to when it usually falls. Filters: event and dates.
   - **Through a series** (`stages.rs`) shows how the drafts change from game 1 to games 3–5, when Fearless has taken most favourites: how many picks were one of the player's five favourites, how many were new to the player's latest 40 games, how many bans of the game before came again, and the top picks and bans. Every team changes, so a line marks the average of all teams in the same games. A player counts from 20 known games.
   "Prepare against" makes it the opponent in Draft.
3. **Scrims:** the saved games, newest first, with filters for opponent, patch, our player, champion and what decided the game, the wins, and how the lost ones were lost. A row opens the whole game, to correct or delete it. Below the list: where the files are, and those that can't be read. They are in `scrims/` next to the settings, one per game.
4. **Replay:** a real series turn by turn, with the real choices marked in the suggestions of that day (specs/13-replay.md).
5. **Settings:** match data and cache folders, your name (for the scrims you enter), the model with its held-out results, champion icons.

Scrims are for the desktop app only: the web version has neither the screen nor the option.

The footer on every screen carries Riot's required notice.

## Tests (write first)
- View models in Rust; component logic with Vitest.
- One smoke test (`e2e/`, WebdriverIO and `tauri-driver`) opens each screen of the real app.
