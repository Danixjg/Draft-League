# Brief: test the app on Windows, in RustRover

For Claude Code on a Windows computer, connected to RustRover's own MCP server. Until now this version ran on Linux only, and Windows is where coaches will use it.

**Goal:** find out whether a stranger can go from a clean clone to a drafted series on Windows, fix what stops them, and write down what happened.

## Before you start
1. Read `AGENTS.md` and `specs/00-overview.md`. Their rules hold here.
2. Check that RustRover's tools are connected (`/mcp`). If they aren't, stop and say so. Don't carry on in a plain terminal: working inside the IDE is part of the task.
3. Work on a branch of your own: `agent/windows-check`, from `agent/app-next-games`, or from `main` once that is merged.

Use RustRover's tools where it has them: its run configurations to build and start, its inspections to read the code, its debugger when a failure isn't clear from the message. Use the terminal for the rest.

## The test
Do the steps in order. Note the time each takes and anything a stranger would stumble over.

| # | Do | It should |
|---|---|---|
| 1 | Run **Set up and run** | Find or download the match data, train, build and open the app. If the data is there already, say so: the download is then not tested. |
| 2 | Run **All tests** | Pass. On Linux 264 Rust tests do. |
| 3 | Run `scripts/check.ps1` | End with "Green: all checks passed." |
| 4 | Inspect `crates/draft-engine`, `crates/views` and `crates/app` | Show no real problem. Judge each finding: fix it, or say why not. |
| 5 | Go through the window list below with the person | Match it. |
| 6 | Run `scripts/check.ps1 -Installer`, install the result, start it from the Start menu | Open. After setting both folders in **Settings**, show the teams. Then uninstall it. |

### The window list
You can't see the window, so ask the person to do these, a few at a time, and to tell you what they see. Don't tick one they haven't tried.

- **Start:** the window opens without an error, and teams appear within half a minute. A second start shows them at once.
- **Draft:** we are Cloud9. Choose LYON as the opponent. The series is a best of 3 (**Reset** and start one if an older draft shows). The series bar shows a win chance, and with the match data of 24 December 2026 it says 31% for Cloud9.
- **Next games:** **Game 2** in the opponent panel shows five champions for each player.
- **A whole game:** click the first suggestion 20 times, then **We won**. Ten champions lock, and the chance goes up.
- **Restart:** close the app in the middle of game 2 and open it. The draft is as it was.
- **Pictures:** champion icons show, also after a start without internet.
- **Scout** and **Replay:** LYON's tables fill. Cloud9's latest series plays through with the arrow keys.
- **Settings:** the results table shows, and both folders are right.
- **Size:** nothing overlaps at the smallest window, or at 125% and 150% display scaling.

## When something fails
Find the cause before changing anything. Then write a test that fails for that reason, fix it, and run the step again. If a fix is bigger than an afternoon, describe the problem and leave it.

## Write it down
Create `docs/jetbrains/windows-test-log.md`. The judges ask what each JetBrains tool did, so only write what happened:

- Versions of Windows, RustRover, Rust, Node and WebView2, and the date.
- Each step: passed, failed or not tried, and how long it took.
- What each RustRover tool was used for, and what it found. If one was no help, say that.
- Each problem: what the person saw, the cause, the fix and its commit.
- What is still open.

Leave out the person's name and home folder: write `C:\Users\…`.

## Rules that matter most
- **Match data never goes into git**, nor anything made from it: no caches, no models, no screenshots with teams' numbers. Run `scripts/check-no-data.ps1` before every commit and add files by name.
- Leave `.mcp.json` out if RustRover made one. It only fits this computer.
- Don't push to `main`. Push your branch, and open a draft pull request into the branch you started from.

## Done when
Every step has a result in the log, every problem is fixed or described, `scripts/check.ps1` is green, and the branch is pushed.
