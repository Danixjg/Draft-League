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
| 4 | Inspections | No real problem. See below. | Not timed |
| 5 | Window list | Seven of nine match. **Restart** and half of **Pictures** are open. See below. | Not timed |
| 6 | Installer | Built, 3.6 MiB. Not installed yet. | In step 3 |

### The window list

What the person at the computer reported. Claude Code can't see the window. The first four were tried on 27 December, the others on 2 January with the merged version.

| Check | Result |
|---|---|
| **Start** | Matches: no error, and teams show. How long they took was not noted, and a second start is not tried yet. |
| **Draft** | Matches: the win chance against LYON says 31% for Cloud9. |
| **Next games** | Matches: **Game 2** shows five champions for each player. |
| **A whole game** | Matches: ten champions lock, and the chance goes up. |
| **Restart** | Open. It was reported to match, but the computer says otherwise: the app was opened only once that day, and its saved draft did not change. |
| **Pictures** | The icons show. The start without internet is open, for the same reason as **Restart**. |
| **Scout** and **Replay** | Matches |
| **Settings** | Matches: both folders are right, and the results table shows. |
| **Size** | Matches, at the smallest window and at 125% and 150%, on a screen of 1920 × 1080. By calculation, at 150% the smallest window is about 60 pixels taller than the room above the taskbar. |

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

## What RustRover's tools did

- **Run configurations:** started steps 1 and 2. RustRover asks the person to confirm each run. The request from Claude Code timed out while that window was open, but the run still started once it was confirmed.
- **Test results panel:** gave the count for step 2, because the request that started the tests had timed out.
- **Inspections:** read every Rust file of the three crates, and their settings files. After the merge they read 59 of the 60 Rust and settings files that had changed, in all crates. The one left out is the `Cargo.toml` of the whole project. While a confirmation window was open they returned nothing, marked as incomplete.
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

- The rest of step 5, and step 6.
- The download of the match data on Windows.
