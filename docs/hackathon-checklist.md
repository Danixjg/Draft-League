# Breaking League: hackathon checklist

Category 2, Macro Scouting & Draft Management System. Deadline: **January 12, 2027, 11:00 am PT** (19:00 UTC; 03:00 on January 13 in UTC+8).
Based on `main` at `3689cba`, checked December 22, 2026.

**Reading of the brief:** one tool that takes a coach from "who are we playing?" to a Fearless series plan, without a spreadsheet. Everything below is ranked by how much it helps that story.

`[x]` done · `[~]` partly done · `[ ]` not done

## 0. Could disqualify the entry: do first

- [ ] **Audit every branch and its history for licensed match data**, not only `main` (`main` is clean). Remove anything found and follow the steps in Cloud9's data README.
- [ ] **Add an open-source license.** There is no `LICENSE`, and `Cargo.toml` says `UNLICENSED`. State that the license covers the code, not GRID data.
- [ ] **Give judges a build that works.** A fresh install has no trained models and no data, so it can't show real suggestions or scouting.
  - [ ] Ask the organizers whether aggregate-only model files may ship with the project. Cloud9's README allows committing "aggregate results"; its license bans anything that lets the data be rebuilt.
  - [ ] If yes, bundle them. If no, add a demo mode with invented data, and one command that fetches the data and trains.
  - [ ] Publish the Windows installer as a GitHub release.
- [~] **Show the JetBrains tools.** `.run/` has run configurations and `AGENTS.md` mentions Air, but the README never mentions JetBrains and `ui/README.md` recommends VS Code.
  - [ ] Add a README section on which JetBrains tools you used and for what. Claim only what is true.
  - [ ] Keep screenshots or recordings of RustRover, Air or Junie in use from now on.
  - [ ] Replace the template `ui/README.md`; remove `ui/.vscode/`.

## 1. Core product: the coach's workflow

### Macro scouting
- [x] Team picks, bans, bans against, win rates, with event and date filters
- [x] First-objective timings
- [x] Map habits: jungle start, invades, first gank, lane swaps, dragon setup, each with a sample size
- [ ] **Player champion pools:** each opponent player's champions, games and win rate
- [ ] Split by side (blue and red) and by patch
- [ ] A short "how to play against them" summary at the top, each line backed by a number
- [ ] Check map habits on real games: at least 80% have a known jungle start (spec 08, step 4)

### Fearless draft organizer
- [x] Best of 1, 3 and 5 with hard Fearless: picks lock for both teams, bans don't carry over
- [x] Score, undo across games, and locked champions shown by game
- [x] Suggestions skip locked champions
- [ ] **Save and reopen series.** They live in memory only and are lost when the app closes
- [ ] **Remaining pools:** what each player on both teams has left after every game
- [ ] Plan ahead: mark champions to save for later games and warn when a pick empties a role
- [ ] Separate side from pick order. The app assumes blue picks first; the 2026 First Selection rule lets teams split the two
- [ ] Coach notes on a game and on a champion

### Connect the two (the main gap)
- [ ] **Choose an opponent in Draft.** Suggestions use league-wide statistics only and ignore who you are playing
- [ ] Show opponent evidence next to a suggestion, such as "their mid picked this in 6 of 9 games"
- [ ] "Prepare against this team" button from Scout to Draft, carrying the opponent's pools
- [ ] Export the plan as a one-page printout, plus CSV import and export for teams leaving spreadsheets

### Make it read as a coaching tool
- [ ] Open on Tournament with Fearless on. It opens on Ranked Solo today
- [ ] Finish or hide the **Lessons** tab, which only says "Coming next"
- [~] **Opponent puzzles:** the backend works, but the Puzzles tab shows one hard-coded example. Connect it or hide the tab
- [ ] Update the README: it doesn't mention Fearless series, map habits or puzzles

## 2. Quality

- [x] Interface: build and type check clean, 148 tests pass
- [x] Rust: formatting and lints clean, 488 tests pass
- [ ] Run the 21 data-dependent tests and the demo rehearsal on a machine with the data
- [ ] **Measure suggestions on games 2 to 5.** Accuracy is only measured on game 1, so there is no evidence for Fearless games
- [ ] Try it with someone who coaches or plays on a team, and record what changed

## 3. Submission

- [ ] Reread the live Devpost rules: license, judge access, team size, eligibility
- [ ] Rewrite the demo around one story: scout a team, plan the series, draft game 1, adapt game 2. The current script is 10 minutes, opens on Ranked Solo and never shows Fearless
- [ ] Record a video under 3 minutes, public link
- [ ] Write the description: the coach's problem, the approach, the JetBrains tools, honest numbers
  - Lead with pick accuracy (65.1% against 22.7%). Don't lead with item builds (80.2% against 79.7%)
- [ ] Test the installer and README on a clean Windows machine
- [ ] Submit by January 11 to leave a day spare

## Leave alone until the above is done

Video lessons, item builds, post-game review and live client features work already but sit outside this category's core. Fix bugs only.

## Suggested order

| Dates | Focus |
|---|---|
| Dec 22–24 | Section 0; ask the organizers about model files |
| Dec 25–Jan 1 | Opponent in Draft, player pools, saved series |
| Jan 2–6 | Remaining pools, First Selection, export, tab clean-up |
| Jan 7–9 | Games 2–5 measurement, clean-machine test, feature freeze |
| Jan 10–11 | Video, description, submit |
