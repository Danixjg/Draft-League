# How Breaking League was built with JetBrains tools

Breaking League prepares a League of Legends team for a Fearless series. It is a desktop app of about 28,000 lines of Rust, TypeScript and Svelte, made in December 2026 and January 2027 by one person and several coding agents.

Two JetBrains tools did real work:

- **JetBrains Air, in RustRover**, ran seven agents side by side. They built the first version.
- **RustRover itself** gave an agent its run configurations, test results and inspections, to test the finished app on Windows.

## Seven agents at once, in Air

### What we tried
On 2 December one agent made the base: the shared types, the checks, and a short spec for each part of the app. On 3 December we started seven Air sessions in RustRover, one prompt each, all within three minutes (15:35 to 15:38).

| Session | Built | First version |
|---|---|---|
| Foundation | Shared types, champion data, checks | [`01`](specs/01-foundation.md) |
| Data | The reader for GRID's match files | [`02`](specs/02-data.md) |
| Draft | Ban and pick suggestions, item builds | [`03`](specs/03-draft.md) |
| App | The desktop app and its screens | [`06`](specs/06-app.md) |
| Review | Key moments of a finished game | Removed later |
| Predict | What a player does in the next minute | Removed later |
| Video | Lessons drawn over a game recording | Removed later |

The first commit came 11 minutes after the last session started. Half an hour in, Review, Predict and Draft had each committed their first version, with tests. By the next afternoon all seven were merged.

### What made it work
- **The shared types came first.** The parts only met in one small crate. Changing it took a pull request of its own. When Video needed something there, Foundation added it and that was merged before the rest.
- **Each spec said which folders its agent owned.**
- **Nobody had to wait for the data.** Review, Predict and Draft tested on invented games until the reader was ready.
- **The same checks for all.** An agent was done when formatting, lints and tests passed, not when it said so.

### What we changed
- A day later every part got a folder of its own (a git worktree). Agents that share one folder can't each be on their own branch.
- **Much of what the seven agents built is gone.** We measured each feature on matches it had never seen. Item builds were no better than the most-bought items (80.2% against 79.7%). The part for players after a game (the review, the video lessons and the next-minute predictions) was right about half the time (54%). All of it went. [The list](specs/00-overview.md#removed) says why for each.

With seven agents, building is the cheap part. Deciding what deserves to stay became the work.

## An agent inside RustRover

At the end we wanted to know: can a stranger go from a clean clone to a drafted series on Windows? Claude Code did that test connected to RustRover's own MCP server, so it used the IDE and not only a terminal. The [brief](docs/jetbrains/windows-test.md) and the full [log](docs/jetbrains/windows-test-log.md) are in this repository.

| RustRover tool | What the agent did with it | What came of it |
|---|---|---|
| Run configurations | Started **Set up and run** and **All tests** | The app trained its model, built and opened |
| Test results | Read the count after a request had timed out | 264 tests passed, and 378 after the next features were merged |
| Inspections | Read every Rust file of three crates, then 59 of the 60 Rust and settings files that had changed | Only weak warnings. Four were fixed. For the others the log says why they stayed. |

The whole test found five problems. Four are fixed, among them a check that failed on every clean clone with the newest npm. The fifth, a window that may not fit a small laptop screen, is written down.

### Where it got in the way
- RustRover asks the person to confirm each run. That is right, but the agent's request timed out while the window was open. The run still started once it was confirmed.
- While such a window was open, inspections came back empty and marked as incomplete. An agent that misses that mark could report a clean file.
- The connection ends when RustRover closes, and only the person can restore it.
- We never needed the debugger: the messages were clear enough.

## What we learned
1. **Agree on the seams before starting agents in parallel.** One evening of shared types and specs is what let seven sessions run side by side.
2. **Measure on data the feature hasn't seen, then delete.** Agents make a lot, and all of it looks finished.
3. **Give an agent the IDE's own results.** A test count or an inspection is something it can't talk itself into.
4. **Ask for a log of what happened, with what failed.** The list of things nobody tried was the most useful part of ours.
