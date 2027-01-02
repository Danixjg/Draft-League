# Breaking League

A desktop app that prepares a League of Legends team for a Fearless series against a known opponent.

- **Scout:** what a team picks, bans and gets banned, and which objectives it takes first, by event and date. **Through a series** shows how its drafts change from game 1 to games 3–5, next to the average of all teams.
- **Draft the series:** a best of 1, 3 or 5 in which every pick locks for both teams. Side and draft order are set separately, as the 2026 rules allow. Choose both teams (yours is Cloud9 to start with) and see each player's champions, and what is left of them after every game. See what each player is likely to pick in the games to come, and how likely each team is to win the series.
- **Replay a real series:** step through any series in the data and see what the app would have shown that day next to what the teams did, misses included, and then how each game went. It opens on Cloud9's latest one.
- **Suggestions with reasons:** five bans or picks each turn, with the reasons as figures side by side: how likely each is, how often it was taken lately, how often it wins, what it is good into or next to, and how the player did on it. Hover over a figure for the sentence behind it.
- **Keep your scrims:** draft a block that plays every game, save each game with one form, and find, correct or delete them on the Scrims screen. Desktop only, on one computer. They don't change the suggestions.

It does these few things and nothing else. A feature stays only if it does its job really well, and [the overview](specs/00-overview.md#removed) says what was cut and why.

Built with Rust and Tauri 2, with a thin Svelte interface. Windows is the primary target. It never touches the running game or the League client.

> Breaking League isn't endorsed by Riot Games and doesn't reflect the views or opinions of Riot Games or anyone officially involved in producing or managing Riot Games properties. Riot Games, and all associated properties are trademarks or registered trademarks of Riot Games, Inc.

## For the judges

Sky's The Limit 2026, category **League of Legends macro scouting and draft management**.

**Try it with Git and Docker only.** The match data comes from Cloud9's own repository and takes about 700 MB on disk. Building takes a minute or two, and the first start trains the model in seconds.

```powershell
git clone https://github.com/Danixjg/Draft-League.git
git clone --filter=blob:none --sparse https://github.com/cloud9esports/stl-hackathon-2026-grid-starter.git
git -C stl-hackathon-2026-grid-starter sparse-checkout set lol meta
cd Draft-League
docker compose up --build
```

Then open http://localhost:8080. For the Windows app, which also keeps a team's own scrims, follow the [quick start](#quick-start).

**Five minutes in the app:**

1. **Scout:** choose LYON and look at **Through a series**. Then click **Prepare against LYON**.
2. **Draft:** hover over the figures of a suggestion for the reason behind it. Click the first suggestion until the draft is complete, then **We won**: ten champions lock, and the chance to win the series moves.
3. **The next games:** click **Game 3** above LYON's players to see what each is likely to pick.
4. **Replay:** it opens on Cloud9's latest series. Choose **Game 2**, step through the draft to see where the app was right and wrong, then click **How it went**.

**More:** [how good the suggestions are](#how-good-the-suggestions-are), [how we used JetBrains tools](AI_SHOWCASE.md), [how the suggestions work](specs/03-draft.md).

## Quick start

### 1. Install the tools

- [Git](https://git-scm.com/downloads)
- [Rust](https://rustup.rs/) (stable). On Windows, let its installer add the Visual Studio C++ build tools.
- [Node.js](https://nodejs.org/) LTS (20 or newer)

Windows is the primary target; WebView2 ships with Windows 10 and 11. On Debian or Ubuntu, also run `sudo apt install libwebkit2gtk-4.1-dev librsvg2-dev`.

### 2. Set up and start the app

```powershell
git clone https://github.com/Danixjg/Draft-League.git
```

```powershell
cd Draft-League
```

```powershell
cargo setup
```

`cargo setup` checks the tools, downloads the match data **next to** this folder, builds the app, trains its draft model and starts it. The first run took 4 minutes on a 4-core machine, plus the download. Most of it is compiling, so allow more on a laptop. It needs about 2.5 GB of disk.

**In the browser instead:** `cargo setup --web` makes the same app as a web page and opens it. It doesn't build the desktop app. The page contains match data, so read [Publishing it](specs/12-web.md#publishing-it) before putting it online.

**With Docker instead:** `docker compose up --build` serves the web page at http://localhost:8080, with no Rust or Node.js to install. It needs the match data next to this folder ([how to get it](AGENTS.md#getting-the-data-once-per-machine)) or its folder in `STL_DATA_DIR`. [More about the container](specs/12-web.md#in-a-container).

Use `cargo setup` to start the app the next time too: it skips what is already done. `cargo setup --help` lists its options.

In **RustRover**, open the folder and run **Set up and run**.

### Good to know

- **The data** is GRID pro match data (LCK, LEC, LTA and LCS, 2025–26), about 700 MB, licensed by Cloud9 for the hackathon only. If you already have it, set `STL_DATA_DIR` to its folder.
- **The first start** reads every match, so teams appear after about 15 s. Later starts are immediate.
- **For newer matches**, run `git pull` in the data folder. The app reads them at its next start and its suggestions use them at once.
- **To retrain**, which learns again how much each reason counts, run `cargo setup --retrain`. The model goes to `.cache/models/` and its results to `.cache/metrics/`.
- **For development**, `npx --prefix ui tauri dev` runs the app with live reload after a first setup.
- **For the Windows installer**, run `npx --prefix ui tauri build`. It writes `target/release/bundle/nsis/Breaking League_0.1.0_x64-setup.exe`. The installed app needs the data and cache paths set in **Settings**.
- **If PowerShell says "running scripts is disabled on this system"** for `npx` or `scripts/check.ps1`, run `Set-ExecutionPolicy -Scope Process Bypass` and try again. That allows scripts in that window only, until you close it. `cargo setup` doesn't need it.

## How good the suggestions are

350 real games were held out: the model never learned from their series. Each of their drafts was replayed with only the games played before it, as the app would have had on that day. How often was the real choice in the top 5?

| | Breaking League | Most popular lately | Players' most-played |
|---|---|---|---|
| Picks, once the coach chooses a role | **83%** | 77% | 72% |
| Picks, any open role | **60%** | 45% | 40% |
| Bans | **60%** | 43% | 32% |

The other two columns are lists anyone could make: the champions picked or banned most in the latest 100 games, and the ones the players involved picked most.

- **2026 alone** (98 games): 79%, 59% and 57%. It also beats both lists there.
- **Fresh data matters most.** With match data a week old it is 80%, 57% and 56%; a month old, 66%, 42% and 43%. Update the data before a match.
- **Cloud9's latest 14 series** are harder: 72%, 51% and 52%. The data has few games from those months. **Replay** shows each of them turn by turn.
- **Knowing the team** adds about a point for picks and 4 for bans. Most of what a team picks is what everybody picks at the time. Their players' records still show next to every suggestion.

**The games to come.** A player's champion was among the five we named 65% of the time right before the game, 53% one game earlier, 38% two and 32% three or more. A list of popular champions comes close (64%, 52%, 40% and 30%).

**Who wins the series.** Our favourite won 72% of 111 series of 3 or 5, and was expected to win 69%. The team with the better record won 73%.

These say how well it predicts what pros do, not that following it wins games. Training writes the numbers to `.cache/metrics/draft.json`, and **Settings** shows them.

## Repository layout

| Folder | What it does |
|---|---|
| `crates/core-model` | Shared types and the held-out split |
| `crates/champions` | Champion names and icons from Riot's Data Dragon |
| `crates/grid-adapter` | Reads the GRID files: drafts, line-ups, inferred roles, objectives, gold and deaths |
| `crates/draft-engine` | Suggestions, Fearless series, opponents, training |
| `crates/scrims` | One saved scrim: its data, its text and its checks |
| `crates/views` | What each screen shows, for the desktop app and the web version |
| `crates/app` | The desktop app: Tauri commands, files, downloads |
| `crates/web` | The web version: the same screens, compiled to WebAssembly |
| `crates/setup` | `cargo setup`: from a clean clone to the running app |
| `ui/` | The Svelte interface |
| `e2e/` | The smoke test that opens every screen of the real app |

`specs/` holds the design: start with `specs/00-overview.md`. `docs/demo.md` is the script of the demo video. `AI_SHOWCASE.md` tells how it was built with JetBrains tools.

## Development

Read [`AGENTS.md`](AGENTS.md) before contributing. In short:

- Write the failing test first. Library code uses `thiserror`, never `unwrap()` or `expect()`.
- **Green** means `scripts/check.ps1` (or `scripts/check.sh`) passes on your branch merged with the latest `main`. Add `-Installer` when you touch `crates/app`, `ui/` or the Cargo files. The GitHub Actions workflow checks PRs targeting `main` when Actions is enabled. GRID-dependent tests stay local.
- Tests that need GRID data are `#[ignore]`. Run them with `cargo test --release --workspace -- --ignored`.

## Data and licensing

- **Never commit GRID data or anything derived from it:** raw files, extracts, labels, caches or the trained model. All of it lives in `.cache/` or `target/`, which git ignores. `scripts/check-no-data.ps1` checks this.
- The GRID data license allows local use only, until the hackathon ends. Everything trained on it is hackathon-only.
- Riot's champion icons are downloaded to the cache, never committed.
- A team's scrims (`*.scrim.json`) are never committed either. git ignores them, and the check scripts refuse them.
- The code is under the [MIT licence](LICENSE). That doesn't cover the match data or Riot's assets.
