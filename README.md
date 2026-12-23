# Breaking League

A desktop app that helps League of Legends players and teams win more games. It never touches the running game.

- **Champ select:** ban, pick and pick-order suggestions, live from the League client or in a sandbox. Every suggestion shows its evidence and sample size.
- **Prepare against a team:** choose an opponent to see each player's champions and what they have left through a Fearless series, with their habits behind the suggestions.
- **Builds:** item paths for your champion that adapt to the enemy composition and your lane opponent, with a pro example and real item timings.
- **Scout:** a team's most-picked and most-banned champions, first-objective timings and early map habits.
- **Post-game review:** key moments, rule-based mistake tags, and "what pros did here" for the next minute, drawn on the minimap.
- **Guided video lesson:** plays your recording, pauses at each key moment, asks what you'd do, then shows the analysis over the video.

Built with Rust and Tauri 2, with a thin Svelte UI. Windows is the primary target.

> Breaking League isn't endorsed by Riot Games and doesn't reflect the views or opinions of Riot Games or anyone officially involved in producing or managing Riot Games properties. Riot Games, and all associated properties are trademarks or registered trademarks of Riot Games, Inc.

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

`cargo setup` checks the tools, downloads the match data **next to** this folder, builds the app, trains its three models and starts it. The first run took 6 minutes on a 4-core machine with a fast connection, most of it compiling, and needs about 3 GB of disk; allow more on a laptop.

Use `cargo setup` to start the app the next time too: it skips what is already done. `cargo setup --help` lists its options.

In **RustRover**, open the folder and run **Set up and run**.

### Good to know

- **The data** is GRID pro match data (LCK, LEC, LTA and LCS, 2025–26), about 700 MB, licensed by Cloud9 for the hackathon only. If you already have it, set `STL_DATA_DIR` to its folder.
- **The first start** reads every match, so teams appear after about 20 s. Later starts are immediate.
- **To retrain**, run `cargo setup --retrain`. Models go to `.cache/models/` and their metrics to `.cache/metrics/`.
- **For development**, `npx --prefix ui tauri dev` runs the app with live reload after a first setup.
- **For the Windows installer**, run `npx --prefix ui tauri build`. It writes `target/release/bundle/nsis/Breaking League_0.1.0_x64-setup.exe`. The installed app needs the data and cache paths set in **Settings**.

## Model quality

Measured on held-out series (a series is held out if `fnv1a(series_id) % 5 == 0`, so no game leaks between train and test):

| Model | Result | Baseline |
|---|---|---|
| Draft bans (real ban in the top 5) | 32.7% | 28.1% (global presence) |
| Draft picks (real pick in the top 5) | 65.1% | 22.7% (global presence) |
| Item builds (real items in the plan) | 80.2% | 79.7% (champion's overall top items) |
| Next-minute action, accuracy | 0.543 | 0.425 (majority class), 0.339 (same as last minute) |
| Next-minute action, macro-F1 | 0.466 | 0.119, 0.291 |
| Review tags, precision on hand-labelled moments | 0.97 | target ≥ 0.8 |

**Knowing the opponent** (the same held-out series, all games, top 5). The last column uses the history of a team that isn't playing: it shows how much of the gain is just what's popular.

| Decision | With the opponent | Without | Another team's history |
|---|---|---|---|
| Our bans, game 1 | 34.2% | 32.7% | 33.3% |
| Our bans, games 2+ (Fearless) | 35.4% | 33.5% | 32.4% |
| Their picks, any role, game 1 | 39.1% | 35.1% | 37.7% |
| Their picks, any role, games 2+ | 39.0% | 34.6% | 37.1% |
| Their bans, game 1 | 39.1% | 32.7% | 38.1% |
| Their bans, games 2+ | 40.7% | 33.5% | 38.0% |

Both habits passed the test in `specs/10-opponent-draft.md`, so they move the ranking.

Retraining writes the current numbers to `.cache/metrics/*.json`, and **Settings → Models** shows them.

## Repository layout

| Crate | What it does |
|---|---|
| `crates/core-model` | Shared types and the `MatchSource` trait every data source implements |
| `crates/champions` | Champion and item data, name resolution, Data Dragon sprite sheets |
| `crates/grid-adapter` | Reads the GRID files: drafts, timelines, inferred roles, items |
| `crates/draft-engine` | Ban, pick and pick-order suggestions |
| `crates/itemization` | Composition-aware item builds |
| `crates/moments` | Key moments and mistake tags for the review |
| `crates/predict` | Next-minute "what pros did here" model |
| `crates/video` | Game-time to video-time sync and overlay geometry |
| `crates/lesson` | Guided lesson built from moments and predictions |
| `crates/lcu-client` | Read-only connection to the League client's champ select |
| `crates/app` | The Tauri backend: commands and view models |
| `crates/setup` | `cargo setup`: from a clean clone to the running app |
| `ui/` | The Svelte frontend |

`specs/` holds the design: start with `specs/00-overview.md`. `docs/demo.md` is a 10-minute demo script.

## Development

Read [`AGENTS.md`](AGENTS.md) before contributing. In short:

- Write the failing test first. Library code uses `thiserror`, never `unwrap()` or `expect()`.
- **Green** means `scripts/check.ps1` (or `scripts/check.sh`) passes on your branch merged with the latest `main`. Add `-Installer` when you touch `crates/app`, `ui/` or the Cargo files. The GitHub Actions workflow checks PRs targeting `main` when Actions is enabled. GRID-dependent tests stay local.
- Tests that need GRID data are `#[ignore]`. Run them with `cargo test --workspace -- --ignored`.
- Rehearse the demo on real data with `cargo test --release -p app --test demo_rehearsal -- --ignored --nocapture`.

## Data and licensing

- **Never commit GRID data or anything derived from it:** raw files, extracts, labels, caches or trained models. All of it lives in `.cache/` or `target/`, which git ignores. `scripts/check-no-data.ps1` checks this.
- The GRID data license allows local use only, until the hackathon ends. Everything trained on it is hackathon-only. After the hackathon, a Riot API adapter replaces the GRID source.
- Never commit video files. The app only plays recordings you choose from your own disk.
- The League client connection is read-only: it never locks in, hovers, bans or sends anything but GET requests.
