# Windows test log

The results of [`windows-test.md`](windows-test.md), on branch `agent/windows-check` from `agent/app-next-games`. Claude Code did the steps through RustRover's MCP server.

**Dates:** 27 December 2026 and 2 January 2027. Between the two, scrims, "How it went" on **Replay** and the clearer colours were merged into `agent/app-next-games`, and from there into this branch. The steps below say which version they are about where it matters.

| Tool | Version |
|---|---|
| Windows 11 Pro | 26H2, build 26300.10251 |
| RustRover | 2026.3.3 |
| Rust | 1.100.1 |
| Node.js / npm | 26.14.0 / 11.21.3 |
| WebView2 | 159.0.4402.78 |

Computer: Intel Core Ultra 7 270K Plus, 32 GB of memory.

## Steps

| # | Step | Result | Time |
|---|---|---|---|
| 1 | **Set up and run** | Trained, built and started the app, and its window shows the teams. The match data was already there, so **the download is not tested**. | About 1 min 45 s, from file and process times. The Rust packages may have been on this computer already. |
| | The same, after the merge | It trained a new model by itself, because the one from December was for the older version. | 33 s until the app started. The full check had already built most of it. |
| 2 | **All tests** | Passed: 264 passed, 11 ignored | 1 min, of which 17 s testing |
| | The same, after the merge | Passed: 378 passed, 13 ignored | 7 s testing |
| 3 | `scripts/check.ps1` | Failed the first time (problem 1). Green after the fix. | 1 min 33 s |
| | The same with `-Installer`, after the merge | Green | 1 min 41 s |
| | The same again, after the fix of problem 4 | Green | 1 min 4 s |
| 4 | Inspections | No real problem. See below. | Not timed |
| 5 | Window list | Eight of nine match. Half of **Pictures** is open. See below. | Not timed |
| 6 | Installer | Passed: installed, started from the Start menu, shows the teams after both folders are set, uninstalled. See below. | About 4 min, with the looking around |

### The window list

What the person at the computer reported, except where it says that Claude Code looked itself: for the last part, the person let it control the screen. The first four were tried on 27 December, the others on 2 January with the merged version.

| Check | Result |
|---|---|
| **Start** | Matches: no error, and teams show. How long they took the first time was not noted. On a later start they were there within 3 seconds. |
| **Draft** | Matches: the win chance against LYON says 31% for Cloud9. |
| **Next games** | Matches: **Game 2** shows five champions for each player. |
| **A whole game** | Matches: ten champions lock, and the chance goes up. |
| **Restart** | Matches. Claude Code did this with the installed app: four bans in game 2, closed, opened again, and the same four bans were there. Before that it was reported to match, but the app had been opened only once that day, so that report was not counted. |
| **Pictures** | The icons show. **Open:** the start without internet. It was reported to match, and not counted for the same reason. |
| **Scout** and **Replay** | Matches |
| **Settings** | Matches: both folders are right, and the results table shows. |
| **Size** | Matches. The person reported it for the smallest window and for 125% and 150%, on a screen of 2560 × 1440. Claude Code looked at the five screens in the smallest window: nothing overlaps. Smaller screens are open, see problem 5. |

### The installer

Claude Code did this by controlling the screen, with the person's leave.

- **Installing:** four pages, no administrator rights asked for. It goes to `C:\Users\…\AppData\Local\Breaking League`, 15 MB.
- **First start, from the Start menu:** the champion pictures download by themselves. The app says that the match data and the draft model are missing, and where to set them.
- **Settings:** after entering both folders and **Save**, the model loads and the teams show, without a restart.
- **Uninstalling:** the program, its Start menu entry and its place in the list of installed apps are gone. The saved draft, the settings and the pictures stay, unless **Delete the application data** is ticked. A small registry entry with the installer's language stays too.
- **Not tested:** the warning Windows may give for an installer that was downloaded. This one was built on the same computer, and it isn't signed.

## Problems

### 1. The interface check fails on a clean clone
- **Seen:** `scripts/check.ps1` stopped at `npm --prefix ui run check`: "Cannot find module 'node:fs' or its corresponding type declarations."
- **Cause:** npm 11, not Windows. `ui/src/web/module.check.ts` needs `@types/node`, which was in the lockfile only as an optional peer of other packages. With the same lockfile, npm 10 installs it and npm 11 doesn't.
- **Fix:** declare it in `ui/package.json` (222e898). The check that failed is the test for it. The new lockfile installs with npm 10 and npm 11.

### 2. PowerShell refuses to run the scripts
- **Seen:** with Windows' default settings, `scripts/check-no-data.ps1` and `npx` stop with "running scripts is disabled on this system". `check.ps1` is the same kind of file. `cargo setup` isn't affected.
- **Cause:** Windows blocks `.ps1` files by default, and in PowerShell `npx` is one. The run configurations **Tauri dev** and **UI dev server** call `npx` and `npm` the same way.
- **Fix:** the README and `AGENTS.md` say what to do, and the two run configurations use `npx.cmd` and `npm.cmd` (f775c51). `npx.cmd` was tried with the default settings. The two run configurations themselves were not run.

### 3. RustRover's `.idea` folder could be committed
- **Seen:** after opening the project, git lists `.idea/` as new.
- **Fix:** ignore it (5e62060). The shared run configurations are in `.run/`.

### 4. An installed app says to train the model, and then doesn't find it
- **Seen:** **Settings** says "Run `cargo setup` in the project folder, then press Save." That trains the model into the project's `.cache` folder, while an installed app looks in its own.
- **Fix:** in an installed app it now also says to enter that `.cache` folder (c55a22c), with a test.

### 5. The window may not fit a small laptop screen
- **Not seen, only calculated:** the smallest window is 1024 × 730 with its title bar. A screen of 1920 × 1080 at 150% has room for 1280 × 672 above the taskbar, and the window opens at 1440 × 900.
- **Left:** it needs a try at that size, and then a decision about how small the window may be.

## What RustRover's tools did

- **Run configurations:** started steps 1 and 2. RustRover asks the person to confirm each run. The request from Claude Code timed out while that window was open, but the run still started once it was confirmed.
- **Test results panel:** gave the count for step 2, because the request that started the tests had timed out.
- **Inspections:** read every Rust file of the three crates, and their settings files. After the merge they read 59 of the 60 Rust and settings files that had changed, in all crates. The one left out is the `Cargo.toml` of the whole project. While a confirmation window was open they returned nothing, marked as incomplete.
- **Not used for the last part:** RustRover was closed by then. **Restart**, the installer and the fix of problem 4 were done without it.
- **Connection:** it ends when RustRover closes. Claude Code can't restore it: the person has to reconnect it under `/mcp`.
- **Debugger:** not used. The messages were clear enough.

### Findings of the inspections

All were weak warnings.

| Finding | Where | Decision |
|---|---|---|
| Path prefix not necessary | `views/src/replay.rs` | Fixed (5a26d7e) |
| Path prefix not necessary, for all 28 commands | `app/src/lib.rs` | Left. They are the arguments of the `collect_commands!` macro, and the file doesn't import the commands, so it needs the path. |
| `assert!(a == b)` could be `assert_eq!` | `app/src/lib.rs`, `app/src/games.rs` | Left. On a failure, `assert_eq!` would print the whole bindings file, or every game. |
| Path prefix not necessary, three times | `app/src/scrim_store.rs`, in its tests | Fixed (6879d96) |
| Path prefix not necessary | `grid-adapter/src/course.rs`, in a comment | Left. It tells the reader which crate the type is from. |
| `unwrap()` could be `?` | `views/src/saved_draft.rs`, three times | Left. It is a test helper, and its tests expect an error from loading. With `?`, a mistake in the set-up would pass as that error. |
| `bincode` 3.0.0 is available | `draft-engine` and `app` | Left. Version 3.0.0 holds nothing but a compile error. |
| `specta-typescript` 0.0.16 is available | `app` | Left. An update is a change of its own, together with the other specta packages. |

## Still open

- **Pictures** after a start without internet.
- The window on a small laptop screen (problem 5).
- The download of the match data on Windows.
- Installing from a downloaded file.
