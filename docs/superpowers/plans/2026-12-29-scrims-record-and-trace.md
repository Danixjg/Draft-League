# Scrims, step 1: record and trace. Implementation plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A coach saves the scrims drafted in the app with one form, and finds, opens, corrects and deletes them on a new Scrims screen, on one computer.

**Architecture:** A new crate `scrims` owns one saved game: its data, its text and its checks. `views` turns the draft into a form, the form into games, and games into the screen; `app` keeps one file per game in the app's own config folder. A series gets a "play every game" option, and the draft remembers which of its games were saved.

**Tech stack:** Rust 2021, serde, thiserror, Tauri 2 with tauri-specta, Svelte 5, Vitest. No new dependency.

**Spec:** [specs/14-scrims.md](../../../specs/14-scrims.md), step 1 of its "Order of work". Also read `specs/00-overview.md`, `specs/06-app.md` and `AGENTS.md`.

**Later plans, not here:** team folder and submitting (2), new champions without a rebuild (3), counting scrims in suggestions (4), "Add a game" and five-man ranked (5), the check (6). So this step has no team folder, no "Scrims of" setting, no **Kind** filter, no **Add a game** button, no "Goes to" line in the form, and names unreadable files on the Scrims screen only. It changes no suggestion. The file has no `kind` yet: step 5 adds it, and a file without one is a scrim.

## Global constraints

- "A file holds only what the team entered" and "No match data in it, not even GRID's ids."
- One file per game, named `<date>-<id>.scrim.json`, with a format number.
- "A file that can't be read, or is from a newer version, is named … It is never changed or deleted."
- "**Delete** asks first and moves the file to `deleted/`".
- "Wins always show next to the number of games."
- No suggestion changes: every existing test on suggestions passes unchanged.
- No `unwrap()`/`expect()` in library code. Test data is invented. No new dependency. `core-model` stays as it is.
- Never `git add -A`. Before every commit: add files by name, run `scripts/check-no-data.ps1`, look at `git diff --cached --name-only`.
- Commits end with `Co-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>`.
- After changing a command or a type the interface sees: `UPDATE_BINDINGS=1 cargo test -p app bindings`, and commit `ui/src/lib/bindings.ts` with it. `crates/app` compiles only after `npm --prefix ui ci` and `npm --prefix ui run build`.

## Review focus

1. **Saving fails halfway** (disk full, folder locked), then the coach tries again → every game exists once. Task 4.
2. **The app is closed between two games of a block** → the next save goes on with the same block, and the button still knows what was saved. Task 3.
3. **A saved game is undone, redrafted and saved again** → the same file, with both entries in its log. Tasks 3 and 4.
4. **No match data and no model** → the form still opens, with empty names to type. Task 3.
5. **The Settings screen is saved after the first scrim** → the coach's name isn't wiped: the generated `Settings` type makes every field optional, so nothing warns. Task 4.

## Files

| File | New? | What it is responsible for |
|---|---|---|
| `crates/draft-engine/src/series.rs` | | A series that plays every game |
| `crates/scrims/{Cargo.toml,src/lib.rs}` | new | One saved game: data, text, checks, file name |
| `crates/views/src/sandbox.rs`, `saved_draft.rs` | | Which games of the block were saved, and keeping that over a restart |
| `crates/views/src/scrim_form.rs` | new | Draft → form → games; a saved game → form → corrected game |
| `crates/views/src/scrims.rs` | new | The list, its filters, and one opened game |
| `crates/app/src/scrim_store.rs` | new | The folder: read, save, delete |
| `crates/app/src/{state,commands,settings,lib}.rs` | | Saving in the right order, the coach's name, commands |
| `ui/src/lib/ScrimForm.svelte`, `ui/src/lib/scrims.ts` | new | The form, used by both screens; labels and swapping |
| `ui/src/screens/draft/SeriesBar.svelte`, `ui/src/screens/Draft.svelte` | | The option, the save button, the question before ending |
| `ui/src/screens/Scrims.svelte` | new | The screen |

---

### Task 1: A series that plays every game

**Files:**
- Modify: `crates/draft-engine/src/series.rs`, `crates/views/src/{sandbox.rs,draft_view.rs}`, `crates/app/src/commands.rs`, `crates/web/src/page.rs`, `ui/src/screens/draft/SeriesBar.svelte`, `ui/src/screens/Draft.svelte`, `ui/src/lib/draft.ts`
- Test: `crates/draft-engine/tests/series.rs`, tests in `sandbox.rs` and `saved_draft.rs`, `ui/src/lib/draft.test.ts`, `ui/src/screens/draft/SeriesBar.test.ts`

**Interfaces — produces:**
- `Series::scrim(games: u8) -> Result<Series, SeriesError>` (1, 3 or 5, like `new`) and `Series::every_game(&self) -> bool`, stored as `every_game`, false when missing.
- `Sandbox::start_scrim(&mut self, games: u8) -> Result<(), String>`; `start_series` stays.
- `SeriesView.scrim: bool`.
- Command `draft_series_start(best_of: u8, scrim: bool)`, in the web version too. `SeriesBar`'s `onstart: (bestOf: number, scrim: boolean) => void`.

- [ ] **Step 1: Set up the branch.** This branch builds on pull request 1, which changes the same files.

```bash
git switch -c agent/app-scrims-record
git merge --no-edit origin/agent/stale-data-warning
npm --prefix ui ci && npm --prefix ui run build
```

- [ ] **Step 2: Write the failing engine tests**

```rust
#[test]
fn a_scrim_goes_on_until_every_game_is_played() {
    let mut s = Series::scrim(3).unwrap();
    for n in 1..=3 {
        assert!(!s.is_over(), "game {n}");
        let g = complete(s.next_game(Side::Blue), &format!("S{n}x"));
        s.finish_game(&g, Some(true)).unwrap();
    }
    assert!(s.is_over() && s.every_game());
    assert_eq!(s.score(), (3, 0));
    assert_eq!(Series::scrim(2), Err(SeriesError::BestOf(2)));
}

#[test]
fn a_series_saved_before_scrims_existed_is_an_ordinary_one() {
    let s: Series = serde_json::from_str(r#"{"best_of":3,"games":[]}"#).unwrap();
    assert!(!s.every_game());
}
```

- [ ] **Step 3:** `cargo test -p draft-engine --test series` → fails: no function `scrim`.
- [ ] **Step 4: Implement `Series::scrim` and `every_game`.** `is_over` is true once all games are played; a majority ends it only when `every_game` is false. Rerun: passes.
- [ ] **Step 5: Write the failing view tests**

In `sandbox.rs`:

```rust
#[test]
fn a_scrim_goes_on_at_two_nil_with_all_locks() {
    let c = champs();
    let mut s = Sandbox::new(Side::Blue);
    s.start_scrim(3).unwrap();
    for _ in 0..2 {
        finish_draft(&mut s, &c);
        s.next_game(Some(true)).unwrap();
    }
    let v = s.series_view(&c).unwrap();
    assert!(v.scrim && !v.over);
    assert_eq!((v.game, v.wins), (3, 2));
    assert_eq!(v.we_choose, None, "the two teams agree on sides themselves");
    assert_eq!(s.state.locked.len(), 20);
}
```

In `a_series_between_known_teams_shows_our_chance`, add at the end: after `s.start_scrim(3)`, `chance(&s)` is `None`. In `saved_draft.rs`, a scrim at 2–0 with one ban in game 3 round-trips.

In `draft.test.ts`:

```ts
expect(seriesLabel(series({ scrim: true }))).toBe('Scrim game 2 of 3 · 1–0')
expect(seriesLabel(series({ scrim: true, over: true }))).toBe('Scrim over · 1–0')
```

In `SeriesBar.test.ts`, with no series: tick the checkbox labelled "Scrim: play every game", press **Start**, and `onstart` was called with `(3, true)`; without ticking, `(3, false)`. With `scrim: true` the last button reads "End scrim".

- [ ] **Step 6:** `cargo test -p views` and `npm --prefix ui test` → the new ones fail.
- [ ] **Step 7: Implement.** `start_scrim`, `SeriesView.scrim`; `we_choose` and `chance` are `None` for a scrim. The command and the web version's `DraftSeriesStart { best_of, scrim }` choose between `start_series` and `start_scrim`. The start button becomes **Start** and the checkbox is hidden when `WEB`. Regenerate the bindings.
- [ ] **Step 8:** `cargo test -p views -p app -p web` and `npm --prefix ui test` pass; `npm --prefix ui run check` is clean.
- [ ] **Step 9: Commit** "Let a scrim play every game".

---

### Task 2: One saved game

**Files:**
- Create: `crates/scrims/Cargo.toml`, `crates/scrims/src/lib.rs`
- Modify: `Cargo.toml` (workspace dependency), `.gitignore`, `scripts/{check-no-data.sh,check-no-data.ps1,check.sh,check.ps1}`, `.github/workflows/ci.yml`
- Test: `crates/scrims/tests/scrim.rs`

**Interfaces — produces** (all types derive `Serialize, Deserialize, Clone, Debug, PartialEq, Eq`):

```rust
pub const FORMAT: u32 = 1;
pub const EXTENSION: &str = ".scrim.json";

pub struct Scrim {
    pub format: u32,
    pub id: String,            // "<block>-<game>"
    pub block: String,         // the games drafted in one go
    pub game: u8,              // from 1
    pub date: String,          // YYYY-MM-DD
    pub patch: Option<String>,
    pub us: String,
    pub them: String,
    pub our_side: Side,
    pub draft: Vec<Taken>,     // every ban and pick in order; the first team is the first one's
    pub picks: Vec<Played>,
    pub we_won: Option<bool>,
    pub note: String,
    pub log: Vec<Entry>,       // entered, then every change
}
pub struct Taken { pub side: Side, pub kind: ActionKind, pub champion: Option<ChampionId> } // None: no ban
pub struct Played { pub side: Side, pub role: Role, pub champion: ChampionId, pub player: Option<String> }
pub struct Entry { pub by: String, pub at: String } // at: UTC, 2026-12-29T18:42:00.000Z

pub fn id(block: &str, game: u8) -> String;
impl Scrim {
    pub fn file_name(&self) -> String;
    pub fn state(&self) -> Result<DraftState, ScrimError>; // replayed through the rules
    pub fn check(&self) -> Result<(), ScrimError>;
}
pub fn to_text(scrim: &Scrim) -> Result<String, ScrimError>; // checks, then pretty JSON
pub fn from_text(text: &str) -> Result<Scrim, ScrimError>;   // format first, then the rest, then checks
```

`ScrimError`'s texts are read by the coach, so they are fixed here:

| When | Text |
|---|---|
| format above `FORMAT` | `it was saved by a newer version of this app` |
| not this kind of text | `it can't be read ({0})` |
| `day(date)` is `None` | `the date must look like 2026-12-29` |
| `them` is blank | `it doesn't say who the scrim was against` |
| the rules refuse the draft | `its draft breaks the rules: {0}` |
| fewer than 20 turns | `its draft isn't finished` |
| not one champion per role and side, or not the picked ones | `each team needs its five picks, one in each role` |
| one of our five has a blank player | `it doesn't say who played {role}` (`Top`, …) |
| no entry, or a blank name in one | `it doesn't say who entered it` |

- [ ] **Step 1: Write the failing tests.** A helper `scrim()` returns a whole invented game: block `b1`, game 2, 2026-12-29, "Team Y" on red against "Team X", red drafts first, one skipped ban, players "Player A" to "Player E".

```rust
#[test]
fn a_game_reads_back_the_same() {
    let s = scrim();
    assert_eq!(from_text(&to_text(&s).unwrap()).unwrap(), s);
    assert_eq!(s.file_name(), "2026-12-29-b1-2.scrim.json");
    assert_eq!(s.state().unwrap().first, Side::Red);
}

#[test]
fn a_newer_file_says_so_whatever_else_is_in_it() {
    let e = from_text(r#"{"format":2,"kind":"something new"}"#).unwrap_err();
    assert_eq!(e.to_string(), "it was saved by a newer version of this app");
}

#[test]
fn a_champion_this_app_does_not_know_is_kept() {
    let text = to_text(&scrim()).unwrap().replace("Gnar", "Brandnew");
    assert!(from_text(&text).is_ok());
}
```

And one table test, `what_is_wrong_with_a_game_is_said_plainly`: each row changes `scrim()` once and names the exact text from the table above (blank `them`; date `29.12.2026`; last turn removed; a champion banned twice; two champions in Mid; a pick that wasn't drafted; our Mid without a player; empty log; text `{broken`, checked by its beginning).

- [ ] **Step 2:** `cargo test -p scrims` → fails to compile.
- [ ] **Step 3: Implement the crate.** Dependencies: `core-model`, `draft-engine` (for `DraftState` and `NO_BAN`), `serde`, `serde_json`, `thiserror`, all already in the workspace. Rerun: passes.
- [ ] **Step 4: Keep these files out of git.** Add `*.scrim.json` to `.gitignore` with the comment `# A team's own scrims (specs/14-scrims.md)`, and add `|\.scrim\.json$` to the pattern in the five places that have it (`check-no-data.sh`, `check-no-data.ps1`, `check.sh`, `check.ps1`, `ci.yml`).
- [ ] **Step 5: Prove it.** Create `x.scrim.json`, `git add -f x.scrim.json`, run both `check-no-data` scripts: each exits 1 and names the file. Then `git rm --cached -f x.scrim.json` and delete it.
- [ ] **Step 6: Commit** "Add the scrims crate: one saved game and its checks".

---

### Task 3: From the draft to the form to the games

**Files:**
- Create: `crates/views/src/scrim_form.rs`
- Modify: `crates/views/src/{lib.rs,sandbox.rs,saved_draft.rs,draft_view.rs}`, `crates/views/Cargo.toml`
- Test: in those files

**Interfaces:**
- Consumes: `Scrim`, `Taken`, `Played`, `Entry`, `id` (Task 2); `Sandbox::start_scrim` (Task 1).
- Produces:

```rust
// sandbox.rs
/// The games of the series on screen that were saved as scrims.
pub struct SavedBlock { pub id: String, pub games: Vec<SeriesGame> } // as they were saved, from game 1
pub struct Sandbox { /* … */ pub saved: Option<SavedBlock> }
impl Sandbox {
    /// Finished games that aren't saved, or were changed since: their numbers.
    pub fn unsaved(&self) -> Vec<u8>;
    /// The block's id; the first call gives it `new`.
    pub fn block(&mut self, new: impl FnOnce() -> String) -> String;
    /// Everything finished so far is saved now.
    pub fn mark_saved(&mut self);
}
// draft_view.rs: SeriesView gets
pub unsaved: Vec<u8>,
pub saved: bool,       // at least one game of it was saved

// scrim_form.rs (specta types, both directions)
pub struct ScrimForm { pub them: String, pub date: String, pub patch: String, pub by: String, pub games: Vec<GameForm> }
pub struct GameForm { pub game: u8, pub side: Side, pub we_won: Option<bool>, pub ours: Vec<PickForm>, pub theirs: Vec<PickForm>, pub note: String }
pub struct PickForm { pub role: Role, pub champion: String, pub name: String, pub player: String }
/// The form with what to choose from.
pub struct ScrimFormView { pub form: ScrimForm, pub us: String, pub players: Vec<String>, pub opponents: Vec<String> }

pub struct Around<'a> { pub games: &'a [GameRecord], pub model: &'a DraftModel, pub champions: &'a Champions, pub scrims: &'a [Scrim], pub by: &'a str }
pub fn new_form(s: &Sandbox, around: &Around<'_>) -> Result<ScrimFormView, String>;
pub fn games_from(s: &Sandbox, us: &str, form: &ScrimForm, block: &str, now: &str, scrims: &[Scrim]) -> Result<Vec<Scrim>, String>;
pub fn our_name(s: &Sandbox, games: &[GameRecord]) -> String; // our team's name, else "Our team"
```

**Rules**
- Starting or ending a series forgets `saved`; so does `reset` when it ends a decided series.
- The form holds exactly the games in `unsaved()`. None → `There is no finished game to save.`
- `date` stays empty: the interface fills in the coach's own day. `by` is `around.by`.
- `patch`: that of the newest scrim that has one, else the first two parts of `champions.version()` (`16.23.1` → `16.23`).
- `them`: the opponent chosen in Draft, else empty.
- Rows are in the order of `ROLES`. Roles come from `model.assign_roles`. Their rows have an empty `player`.
- Our players by role: the newest scrim's five, if its date is on or after our latest official game's; else `find_team(...).profile.lineup()`; else empty.
- `players`: names from the scrims, then from our line-up, then every other name in the match data, each once. `opponents`: names from the scrims, then the other teams of the match data, each once.
- `games_from` refuses a form whose games aren't `unsaved()`: `The series has changed. Open the form again.` It trims names, patch and note, writes an empty patch as `None`, and starts each log with that of the scrim with the same id. A game that equals the saved one gets no new entry, so a second try doesn't read as a change. Then `check()`, with its text after `Game 2: `.

- [ ] **Step 1: Write the failing sandbox tests**

```rust
#[test]
fn a_game_is_unsaved_until_saved_and_again_when_it_changes() {
    let c = champs();
    let mut s = Sandbox::new(Side::Blue);
    s.start_scrim(3).unwrap();
    assert!(s.unsaved().is_empty(), "nothing is finished");
    for _ in 0..2 {
        finish_draft(&mut s, &c);
        s.next_game(Some(true)).unwrap();
    }
    assert_eq!(s.unsaved(), [1, 2]);
    assert_eq!(s.block(|| "b1".into()), "b1");
    assert_eq!(s.unsaved(), [1, 2], "an id alone saves nothing");
    s.mark_saved();
    assert!(s.unsaved().is_empty());
    assert_eq!(s.block(|| "b2".into()), "b1", "one id a block");
    // Game 2 again, lost this time.
    assert!(s.undo());
    s.next_game(Some(false)).unwrap();
    assert_eq!(s.unsaved(), [2]);
    s.start_scrim(3).unwrap();
    assert_eq!(s.saved, None);
}
```

In `saved_draft.rs`: a scrim with game 1 saved and game 2 finished round-trips, and `unsaved()` is `[2]` after it (review focus 2). The test on old files also asserts `back.saved == None`.

- [ ] **Step 2:** `cargo test -p views` → fails. **Step 3: Implement** the sandbox part; `SavedDraft` gets `saved` with `#[serde(default)]`. Rerun: passes.
- [ ] **Step 4: Write the failing form tests.** Helpers: `OURS = ["Gnar", "Vi", "Azir", "Ashe", "Neeko"]`, `THEIRS = ["Rumble", "Sejuani", "Ahri", "Jinx", "Rakan"]`; one official game from `testing::drafted_game(("s1", 1), "2026-12-01", ["C9", "TL"], [OURS, THEIRS], Side::Blue, None)`, a model trained on it, and a sandbox as C9 against TL whose scrim game 1 has the same picks, chosen in the order Support to Top, and was won.

```rust
#[test]
fn the_form_is_filled_in_with_what_the_app_knows() {
    let v = new_form(&played(), &around(&[])).unwrap();
    let g = &v.form.games[0];
    assert_eq!((v.us.as_str(), v.form.them.as_str()), ("Team C9", "Team TL"));
    assert_eq!((v.form.patch.as_str(), v.form.date.as_str()), ("16.23", ""));
    assert_eq!((g.game, g.side, g.we_won), (1, Side::Blue, Some(true)));
    let ours: Vec<_> = g.ours.iter().map(|p| (p.role, p.champion.as_str(), p.player.as_str())).collect();
    assert_eq!(ours[2], (Role::Mid, "Azir", "C9 Mid"));
    assert_eq!(g.theirs[0].champion, "Rumble");
    assert!(g.theirs.iter().all(|p| p.player.is_empty()));
}
```

More tests, each with its one point:
  - `the_five_of_a_newer_scrim_come_first`: a scrim of 2026-12-20 with "Player C" in Mid fills in "Player C" and its patch; one of 2026-11-20 leaves "C9 Mid".
  - `without_match_data_the_names_are_typed` (review focus 4): `games: &[]`, `DraftModel::train(&[], &champs())`, no `us` → `Ok`, `us == "Our team"`, five rows with one role each, players empty.
  - `a_filled_in_form_becomes_a_game`: the form with date and name set gives one `Scrim` with id `b1-1`, 20 turns, `log == [Entry { by: "Coach A", at: NOW }]`, and its text contains neither a team's nor a player's id (use ids that differ from every name, e.g. `team-4711`). A typed opponent that isn't in the match data, `T1 / Academy`, is accepted.
  - `saving_a_changed_game_keeps_its_log`: with the earlier scrim passed in, the log has two entries (review focus 3).
  - `a_form_for_other_games_is_refused` and `what_is_missing_is_named_with_its_game`: a blank Mid player gives `Game 1: it doesn't say who played Mid`.

- [ ] **Step 5:** run → fails. **Step 6: Implement `scrim_form.rs`.** Rerun `cargo test -p views`: passes. Add `unsaved` and `saved` to `series_view`.
- [ ] **Step 7:** `cargo test -p web`, regenerate the bindings, add the two fields to the `SeriesView` fixtures in `draft.test.ts` and `SeriesBar.test.ts`; `npm --prefix ui run check` is clean.
- [ ] **Step 8: Commit** "Turn a drafted scrim into a form and the form into games".

---

### Task 4: Keeping the files

**Files:**
- Create: `crates/app/src/scrim_store.rs`
- Modify: `crates/app/src/{lib.rs,state.rs,commands.rs,settings.rs}`, `crates/app/Cargo.toml`, `crates/web/tests/web.rs`, `ui/src/lib/settingsStore.svelte.ts`, `ui/src/screens/Settings.svelte`
- Test: in `scrim_store.rs`, `state.rs`, `settings.rs`; `ui/src/lib/settingsStore.test.ts`

**Interfaces:**
- Consumes: Tasks 2 and 3; `files::write_atomic`.
- Produces:

```rust
pub struct ScrimStore { /* dir */ }
pub struct ReadScrims { pub scrims: Vec<Scrim>, pub unreadable: Vec<String> } // "name: why"
impl ScrimStore {
    pub fn new(dir: PathBuf) -> Self;
    pub fn dir(&self) -> &Path;
    /// By date, block, game. A missing folder is empty. Of two files with one id, the last changed counts.
    pub fn read(&self) -> ReadScrims;
    pub fn save(&self, scrims: &[Scrim]) -> Result<(), String>; // a known id keeps its file
    pub fn delete(&self, id: &str) -> Result<(), String>;       // every file with this id, to deleted/, never over another file
}
impl AppState {
    pub fn scrims(&self) -> &ScrimStore; // <config folder>/scrims
    pub fn scrim_form(&self) -> Result<ScrimFormView, String>;
    pub fn save_scrims(&self, form: &ScrimForm, now: &str) -> Result<(), String>;
}
pub struct Settings { /* … */ pub name: Option<String> } // who enters scrims
```

Commands `scrims_form() -> ScrimFormView` and `scrims_save(form: ScrimForm, now: String) -> DraftView`, both `#[tauri::command(async)]`. Every scrim command joins `DESKTOP_ONLY` in the web version's test.

**Order in `save_scrims`:** read the store; give the block its id and save the draft; `games_from`; write the files; `mark_saved`; keep the name. The id comes first so that a second try writes the same files. A new id is 16 hex digits from `std::hash::RandomState`, which the system seeds.

- [ ] **Step 1: Write the failing store tests**
  - `games_come_back_in_playing_order`: saved as games 2, 1 of 2026-12-29 and one of 2026-12-28 → read as the 28th, then 1, 2.
  - `a_game_keeps_its_file_when_its_date_is_corrected`: save, change the date, save → one file, the new date.
  - `a_broken_and_a_newer_file_are_named_and_left_alone`: `unreadable` is `["a.scrim.json: it can't be read (…", "b.scrim.json: it was saved by a newer version of this app"]` (compare the first by its beginning), the good game is there, both files' bytes are unchanged; `notes.txt` is ignored.
  - `two_copies_of_a_game_count_once`: the same id in `x.scrim.json` with a later log entry and another note → one game, with that note, both files still there; `delete` moves both.
  - `a_deleted_game_can_be_taken_back_by_hand`: after `delete`, `read` has none and `deleted/<name>` holds the same bytes; deleting it again after a new save keeps both files (`<name>`, then `<name>.2`); an unknown id gives `This game is no longer there.`

- [ ] **Step 2:** `cargo test -p app scrim_store` → fails. **Step 3: Implement the store.** Rerun: passes.
- [ ] **Step 4: Write the failing state tests.** Two helpers: `play_scrim(&app, n)` starts a scrim of 3 and finishes `n` games with a result; `filled(&app)` is `scrim_form()` with everything typed that a coach has to.

```rust
#[test]
fn a_second_try_after_a_failure_saves_every_game_once() {
    let dir = temp_dir("state-scrims-retry");
    let app = start(&dir);
    play_scrim(&app, 2); // two finished games
    std::fs::write(app.scrims().dir(), "in the way").unwrap();
    let form = filled(&app); // names, 2026-12-29 and "Coach A" set
    assert!(app.save_scrims(&form, NOW).is_err(), "no folder");
    std::fs::remove_file(app.scrims().dir()).unwrap();
    // Now game 1 can be written and game 2 can't.
    let block = app.with_sandbox(|s| s.saved.clone()).unwrap().unwrap().id;
    let second = app.scrims().dir().join(format!("2026-12-29-{block}-2.scrim.json"));
    std::fs::create_dir_all(&second).unwrap();
    assert!(app.save_scrims(&form, NOW).is_err(), "halfway");
    assert_eq!(app.with_sandbox(|s| s.unsaved()).unwrap(), [1, 2]);
    std::fs::remove_dir(&second).unwrap();
    // Closed and opened again in between.
    let app = start(&dir);
    app.save_scrims(&form, NOW).unwrap();
    app.save_scrims(&form, NOW).unwrap_err();
    let saved = app.scrims().read().scrims;
    assert_eq!(saved.len(), 2);
    assert_eq!(saved[0].log.len(), 1, "trying again is no change");
    assert!(app.with_sandbox(|s| s.unsaved()).unwrap().is_empty());
    assert_eq!(app.settings().name.as_deref(), Some("Coach A"));
}
```

  - `a_changed_game_replaces_its_file`: save, undo, other result, save → still two files, game 2 with the new result and two log entries.
  - In `settings.rs`: `name` round-trips, a blank one is not set.
  - In `settingsStore.test.ts`: the fixture has `name: 'Coach A'`; after `form.load()` and `form.save()`, `settingsSave` was called with `name: 'Coach A'` (review focus 5).

- [ ] **Step 5:** run → fails. **Step 6: Implement** the state functions, the commands and their registration, `Settings.name`, and in Settings a field **Your name (for the scrims you enter)** saved with the paths. Regenerate the bindings.
- [ ] **Step 7:** `cargo test -p app -p web` and `npm --prefix ui test` pass.
- [ ] **Step 8: Commit** "Keep scrims in one file each".

---

### Task 5: Saving from the Draft screen

**Files:**
- Create: `ui/src/lib/ScrimForm.svelte`, `ui/src/lib/scrims.ts`
- Modify: `ui/src/screens/draft/SeriesBar.svelte`, `ui/src/screens/Draft.svelte`
- Test: `ui/src/lib/scrims.test.ts`, `ui/src/lib/ScrimForm.test.ts`, `ui/src/screens/draft/SeriesBar.test.ts`, `ui/src/screens/Draft.test.ts`

**Interfaces:**
- Consumes: `commands.scrimsForm()`, `commands.scrimsSave(form, now)`, `SeriesView.{scrim, unsaved, saved, over}`.
- Produces:

```ts
export function saveLabel(s: SeriesView): string | null
export function unsavedText(s: SeriesView): string | null // null unless it is a scrim with unsaved games
export function today(now: Date): string                    // the coach's own calendar, YYYY-MM-DD
export function swapChampion(rows: PickForm[], role: Role, champion: string): PickForm[] // players stay with their role
```

`ScrimForm.svelte` props: `{ title: string, view: ScrimFormView, busy: boolean, error: string | null, save: string, onsave: (form: ScrimForm) => void, oncancel: () => void }`. It edits a copy.

- [ ] **Step 1: Write the failing tests**

```ts
expect(saveLabel(series({ unsaved: [] }))).toBeNull()
expect(saveLabel(series({ unsaved: [1, 2, 3], saved: false }))).toBe('Save as scrim')
expect(saveLabel(series({ unsaved: [4], saved: true }))).toBe('Save game 4')
expect(saveLabel(series({ unsaved: [2, 4], saved: true }))).toBe('Save games 2 and 4')
expect(unsavedText(series({ scrim: true, unsaved: [2] }))).toBe("Game 2 isn't saved as a scrim.")
expect(unsavedText(series({ scrim: true, unsaved: [1, 2, 3] }))).toBe("Games 1, 2 and 3 aren't saved as scrims.")
expect(unsavedText(series({ scrim: false, unsaved: [1] }))).toBeNull()
expect(today(new Date(2026, 11, 29, 23, 30))).toBe('2026-12-29')
```

`swapChampion(rows, 'Top', 'Azir')` on Top Gnar / Mid Azir gives Top Azir / Mid Gnar, with both players where they were.

`ScrimForm.test.ts`: shows every game with its side and result; an empty date is filled with today; choosing Azir for Top swaps; the typed player and note reach `onsave`; `error` is shown and what was typed stays; the original `view` isn't changed.

`SeriesBar.test.ts`: the save button calls `onscrim`; it isn't there when `saveLabel` is null. **End scrim** with unsaved games calls nothing yet, shows `unsavedText` with **Save**, **End anyway** and **Cancel**; **End anyway** calls `onend`. An ordinary series with unsaved games ends at once.

`Draft.test.ts`: **Save as scrim** opens the form with what `scrimsForm` returns; saving calls `scrimsSave` with the form and an ISO time, closes the form and shows the returned draft; a rejected save keeps the form open with the message. **Reset** on a finished scrim with unsaved games asks the same question, since it ends the series. **Start** needs none: it only shows when no series is on.

- [ ] **Step 2:** `npm --prefix ui test` → the new ones fail.
- [ ] **Step 3: Implement.** The form opens in a panel under the series bar, laid out as in the spec's sketch: shared fields on top, games side by side and wrapping, for each game five rows of role, champion (`<select>` of that team's five) and player (`<input>` with a shared `<datalist>`), result (**Won**, **Lost**, **Not entered**), their five below, and a note. Every field has a label. The save button and the question are hidden when `WEB`.
- [ ] **Step 4:** `npm --prefix ui test` and `npm --prefix ui run check` pass.
- [ ] **Step 5: Commit** "Save a scrim from the Draft screen".

---

### Task 6: The list, and one game

**Files:**
- Create: `crates/views/src/scrims.rs`
- Modify: `crates/views/src/{lib.rs,draft_view.rs,scrim_form.rs}`, `crates/app/src/{lib.rs,state.rs,commands.rs}`, `crates/web/tests/web.rs`
- Test: in `scrims.rs`, `scrim_form.rs`, `state.rs`

**Interfaces — produces:**

```rust
// views::scrims
pub struct ScrimFilter { pub them: Option<String>, pub patch: Option<String>, pub player: Option<String>, pub champion: Option<String> }
pub struct ScrimRow { pub id: String, pub date: String, pub them: String, pub game: u8, pub side: Side, pub we_won: Option<bool>, pub ours: Vec<PickForm>, pub by: String, pub text: String }
pub struct ScrimsView { pub total: u32, pub games: u32, pub wins: u32, pub known_results: u32, pub rows: Vec<ScrimRow>, pub opponents: Vec<String>, pub patches: Vec<String>, pub players: Vec<String>, pub champions: Vec<ChampionOption>, pub folder: String, pub unreadable: Vec<String> }
pub struct ChampionOption { pub id: String, pub name: String }
pub struct ScrimView { pub row: ScrimRow, pub blue: SideView, pub red: SideView, pub log: Vec<LogLine>, pub edit: ScrimFormView }
pub struct LogLine { pub what: String, pub by: String, pub at: String } // "Entered", then "Changed"
pub fn scrims_view(scrims: &[Scrim], unreadable: Vec<String>, folder: String, filter: &ScrimFilter, champions: &Champions) -> ScrimsView;
pub fn scrim_view(scrim: &Scrim, others: &[Scrim], champions: &Champions) -> Result<ScrimView, String>;
// scrim_form.rs
pub fn changed(scrim: &Scrim, form: &ScrimForm, now: &str) -> Result<Scrim, String>;
```

Commands, all async: `scrims_index(filter) -> ScrimsView`, `scrim_open(id) -> ScrimView`, `scrim_change(id, form, now) -> ScrimView`, `scrim_delete(id) -> ()`. They join `DESKTOP_ONLY`.

**Rules**
- Newest first: date, then block, then game, all descending.
- `champion` means one of **our** picks. With `player` too, that player picked it.
- `games`, `wins` and `known_results` count the filtered rows, `total` all of them. The choices come from all scrims: opponents and players by name, patches newest first by number (`16.9` before `16.10` when ascending), champions by name.
- `by` is who entered it. `text`: `2026-12-29, game 2 against Team X on blue side, won: Gnar, Vi, Azir, Ashe, Neeko. Entered by Coach A.` Without a result: `result not entered`.
- `changed` takes opponent, date, patch, result, roles, players and note from the form, never the draft or the side; it adds an entry and runs `check()`. A wrong draft is fixed by undoing in Draft, or by deleting the game.
- An unknown id: `This game is no longer there.`

- [ ] **Step 1: Write the failing tests** with invented scrims:
  - `the_newest_game_is_first`; `filters_narrow_the_games_and_their_wins` (four games, three with a result: all → games 4, wins 2, known 3; `them: "Team X"` → 2, 1, 2); `a_player_and_a_champion_mean_that_player_on_it` (Azir played by Player C once and by Player F once; both filters → 1 game); `patches_are_sorted_by_number`; `a_champion_only_they_picked_is_no_match`; `a_row_reads_as_a_sentence`, with the exact text above.
  - `an_opened_game_shows_its_draft_and_who_changed_it`: a skipped ban reads `No ban`, `log` is Entered, Changed.
  - `a_correction_keeps_the_draft`: swapped roles and another result → same `draft`, `id`, `block` and `our_side`, one more entry; a blank opponent gives `it doesn't say who the scrim was against`.
  - In `state.rs`: change then delete through the store, and opening the deleted id gives the message.
- [ ] **Step 2:** `cargo test -p views -p app` → fails. **Step 3: Implement**, with `draft_view::side_view` made `pub(crate)`, and regenerate the bindings. Rerun with `-p web`: passes.
- [ ] **Step 4: Commit** "List, open, correct and delete scrims".

---

### Task 7: The Scrims screen

**Files:**
- Create: `ui/src/screens/Scrims.svelte`
- Modify: `ui/src/lib/nav.svelte.ts`, `ui/src/App.svelte`, `e2e/smoke.e2e.mjs`
- Test: `ui/src/screens/Scrims.test.ts`, `ui/src/lib/nav.test.ts`

**Interfaces — consumes:** the commands of Task 6, `ScrimForm.svelte` (Task 5), `Wins.svelte`, `Icon.svelte`.

- [ ] **Step 1: Write the failing tests**
  - `nav.test.ts`: the desktop has Draft, Scout, Scrims, Replay, Settings in this order; the web version has no Scrims, and `#scrims` opens Draft there.
  - `Scrims.test.ts`: rows show date, opponent, game, side, result and five icons, with `row.text` for screen readers; the heading shows "Won 2 of 3" beside "4 games"; choosing a player asks `scrimsIndex` again with it; `unreadable` files are listed; a row opens the game; **Change** opens the form and saving shows the answer; **Delete** asks "Delete this game? It moves to the folder “deleted”, where you can take it back." and only **Delete** there calls `scrimDelete`, then the list reloads; no scrims yet shows "No scrims yet. Draft one, then press Save as scrim on the Draft screen."; filters that leave nothing show "No game matches."
- [ ] **Step 2:** run → fails. **Step 3: Implement** in the look of Scout: filters in the top bar, the folder's path as a hint under the list, the opened game in a panel with both teams' bans and picks in order (`TeamColumn`), players, note and log, times in the coach's own zone. Add `'Scrims'` to the smoke test's tabs after `'Scout'`.
- [ ] **Step 4:** `npm --prefix ui test`, `npm --prefix ui run check` and `npm --prefix ui run build` pass.
- [ ] **Step 5: Commit** "Add the Scrims screen".

---

### Task 8: Documents, the real app, and the pull request

**Files:** Modify `specs/00-overview.md` (crate table and arrow line: `scrims` between `draft-engine` and `views`), `specs/06-app.md` (the option, the form, the Scrims screen, `scrims/` next to the settings), `specs/14-scrims.md` (status: step 1 built), `README.md` (crate table).

- [ ] **Step 1: Update the documents.** Only what is built.
- [ ] **Step 2: Green check.** `scripts/check.ps1 -Installer` ends with `Green: all checks passed.` Note its time and result for the pull request.
- [ ] **Step 3: Try it in the real window, with the user**, using an invented opponent and invented players, and record what they say:
  1. Start a scrim of 3. After 2–0 it goes on to game 3.
  2. **Save as scrim** after game 1: time it from the last pick. The goal is under 30 seconds.
  3. Close the app, open it, finish game 2, **Save game 2**.
  4. Scrims shows both games. Filter by a player and a champion, open one, correct its note, delete the other.
  5. At 1024×700 nothing overlaps on Draft with the form open, or on Scrims.
- [ ] **Step 4: Clean up.** The user deletes the invented games in the app.
- [ ] **Step 5: Commit** "Describe scrims in the specs", push `agent/app-scrims-record`, and open a **draft** pull request. Its base is `agent/stale-data-warning` while pull request 1 is open, else `agent/app-next-games`. The description lists what changed, the new tests, the results of steps 2 and 3, and that there is no new dependency. It ends with `🤖 Generated with [Claude Code](https://claude.com/claude-code)`.
