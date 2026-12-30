# What decided a scrim. Implementation plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A coach can say what decided a scrim with one optional choice, and sees on the Scrims screen how the lost games were lost.

**Architecture:** The choice is one more field of a saved game in the crate `scrims`, which also gives the file its format number. `views` carries it through the save form, the filter and a count of the lost games. The interface shows one more list in the form, and one more filter and one line on the Scrims screen.

**Tech stack:** Rust 2021, serde, specta, Svelte 5, Vitest. No new dependency from outside.

**Spec:** [specs/15-game-story.md](../../../specs/15-game-story.md), part B. Also read [specs/14-scrims.md](../../../specs/14-scrims.md) and `AGENTS.md`.

**Not here:** part A (Replay), which has [its own plan](2026-12-30-how-the-game-went.md). Neither needs the other.

## Global constraints

- "It starts at **Not entered** and never has to be filled in. It works for wins and losses."
- The words on screen, exactly: **Decided by**, "The draft", "The early game", "A team fight", "One mistake", "Not entered".
- "It asks what decided the game, not who." No field for a name.
- "A file that has it gets the next format number … A file without it keeps the old number." So 2 with the choice, 1 without.
- "It never changes a suggestion." Every existing test on suggestions passes unchanged.
- It fits at 1024×700. The filters may take a second line.
- No `unwrap()`/`expect()` in library code. Test data is invented. `core-model` stays as it is.
- Never `git add -A`. Before every commit: add files by name, run `scripts/check-no-data.ps1` in PowerShell, look at `git diff --cached --name-only`.
- Commits end with `Co-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>`.
- After changing a type the interface sees: `UPDATE_BINDINGS=1 cargo test -p app bindings`, and commit `ui/src/lib/bindings.ts` with it. `crates/app` compiles only after `npm --prefix ui ci` and `npm --prefix ui run build`.

## Review focus

1. **A game saved before this version is corrected without touching the choice** → its file keeps number 1, and saving it unchanged adds nothing to its log. Tasks 1 and 2.
2. **The choice is taken back to Not entered** → the file goes back to number 1, and nothing of the choice stays in it. Tasks 1 and 2.
3. **A saved game is undone, redrafted and saved again from Draft** → the form opens with the choice made then, like the note. Task 2.
4. **A lost game without the choice next to one that has it** → the line counts it as "not entered", so the numbers add up to the lost games. Task 3.
5. **Only wins, or no choice made anywhere** → no line at all, not "Lost 0". Task 3.

## Files

| File | What changes |
|---|---|
| `crates/scrims/{Cargo.toml,src/lib.rs}` | The choice, and the format number that goes with it |
| `crates/views/src/scrim_form.rs` | The choice in the form, both ways |
| `crates/views/src/scrims.rs` | The filter and the count of lost games |
| `ui/src/lib/scrims.ts` | The words, and the line about lost games |
| `ui/src/lib/ScrimForm.svelte` | The list in the form |
| `ui/src/screens/Scrims.svelte` | The filter, the line, and the choice in an opened game |

---

### Task 1: The choice in a game's file

**Files:**
- Modify: `crates/scrims/Cargo.toml`, `crates/scrims/src/lib.rs`, `crates/views/Cargo.toml`, `crates/views/src/scrim_form.rs` (`drafted` only)
- Test: `crates/scrims/tests/scrim.rs`; the invented games in `crates/views/src/scrims.rs` and `crates/app/src/scrim_store.rs`

**Interfaces — produces:**
- `scrims::DecidedBy { Draft, EarlyGame, Fight, Mistake }`: `Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq`, and `specta::Type` behind the feature `specta`.
- `Scrim.decided_by: Option<DecidedBy>`, after `we_won`; missing in a file means `None`, and `None` isn't written.
- `scrims::FORMAT: u32 = 2`, the highest number this app reads, and `scrims::format_of(decided_by: Option<DecidedBy>) -> u32`: 2 with a choice, else 1.

- [ ] **Step 1: Set up the branch.** The work goes on in this folder, on the branch with the design and this plan.

```bash
git switch -c agent/app-scrim-decided agent/app-game-story
npm --prefix ui ci && npm --prefix ui run build
```

- [ ] **Step 2: Write the failing tests** in `crates/scrims/tests/scrim.rs`. Its `scrim()` gets `format: format_of(None)` and `decided_by: None`.

```rust
#[test]
fn what_decided_a_game_is_kept_with_the_next_format_number() {
    let mut game = scrim();
    game.decided_by = Some(DecidedBy::EarlyGame);
    game.format = format_of(game.decided_by);
    assert_eq!(game.format, 2);
    let text = to_text(&game).unwrap();
    assert!(text.contains(r#""decided_by": "EarlyGame""#), "{text}");
    assert_eq!(from_text(&text).unwrap(), game);
}

#[test]
fn a_game_without_it_is_written_as_before() {
    let game = scrim();
    assert_eq!(game.format, 1);
    let text = to_text(&game).unwrap();
    assert!(!text.contains("decided_by"), "{text}");
    assert_eq!(from_text(&text).unwrap().decided_by, None);
}
```

- [ ] **Step 3:** `cargo test -p scrims` → fails to compile: no `DecidedBy`.
- [ ] **Step 4: Implement.** The feature `specta` follows `crates/core-model/Cargo.toml`, with the same pinned version; `views` turns it on. `drafted` in `scrim_form.rs` starts with `format: scrims::format_of(None), decided_by: None`. The invented games in `views/src/scrims.rs` and `app/src/scrim_store.rs` get the same two values.
- [ ] **Step 5:** `cargo test -p scrims -p views -p app` passes. `a_newer_file_says_so_whatever_else_is_in_it` still passes: it counts from `FORMAT`.
- [ ] **Step 6: Commit** "Keep what decided a scrim in its file".

---

### Task 2: The choice in the form

**Files:**
- Modify: `crates/views/src/scrim_form.rs`, `ui/src/lib/bindings.ts` (generated), `ui/src/lib/scrims.ts`, `ui/src/lib/ScrimForm.svelte`, `ui/src/lib/testing.ts`
- Test: tests in `scrim_form.rs`, `ui/src/lib/ScrimForm.svelte.test.ts`

**Interfaces:**
- Consumes: `DecidedBy`, `format_of`, `Scrim.decided_by` from task 1.
- Produces: `GameForm.decided_by: Option<DecidedBy>`; in `scrims.ts` `export const DECIDED: Record<DecidedBy, string>`, in the order Draft, EarlyGame, Fight, Mistake.

- [ ] **Step 1: Write the failing Rust tests** in `scrim_form.rs`, with the helpers that are there:
  - `what_decided_a_game_goes_into_the_file_and_back`: a new form has `decided_by: None` for every game. With game 1 set to `Some(DecidedBy::Draft)`, `games_from` gives it `decided_by: Some(Draft)` and `format: 2`, and game 2 `None` and `format: 1`. `saved_form` of game 1 has the choice again.
  - `a_game_saved_again_opens_with_what_decided_it`: next to the existing test about the note of a game that was undone and changed; the form of that game has the choice made then.
  - `taking_the_choice_back_is_a_change`: `changed` with `decided_by: None` on a game that has one gives `format: 1`, `decided_by: None` and one more log entry; `changed` with the same form gives no new entry, for a game with the choice and for one without.
- [ ] **Step 2:** `cargo test -p views scrim_form` → fails to compile: no field `decided_by`.
- [ ] **Step 3: Implement.** `game_form` takes it from `earlier`, `saved_form` from the game; `filled_in` sets `decided_by` and `format: format_of(filled.decided_by)`. Rerun: passes. Regenerate the bindings.
- [ ] **Step 4: Write the failing form test** in `ScrimForm.svelte.test.ts`. `testing.ts` gives its games `decided_by: null`.

```ts
it('asks what decided a game, and takes no answer for one', () => {
  const { target, onsave } = show()
  const lists = games(target).map((g) => field<HTMLSelectElement>(g, 'Decided by'))
  expect([...lists[0].options].map((o) => text(o))).toEqual(['Not entered', 'The draft', 'The early game', 'A team fight', 'One mistake'])
  expect(lists.map(chosen)).toEqual(['Not entered', 'Not entered'])
  choose(lists[1], 'One mistake')
  button(target, 'Save 2 games').click()
  expect(onsave.mock.calls[0][0].games.map((g) => g.decided_by)).toEqual([null, 'Mistake'])
})
```

- [ ] **Step 5:** `npm --prefix ui test -- ScrimForm` → fails: no such field.
- [ ] **Step 6: Implement** `DECIDED` in `scrims.ts` and the list in `ScrimForm.svelte`, right after **Result**, built like it (`null` is "Not entered").
- [ ] **Step 7:** `cargo test -p views -p app`, `npm --prefix ui test` and `npm --prefix ui run check` pass.
- [ ] **Step 8: Commit** "Ask what decided a scrim".

---

### Task 3: How the games were lost, on the Scrims screen

**Files:**
- Modify: `crates/views/src/scrims.rs`, `ui/src/lib/bindings.ts` (generated), `ui/src/lib/scrims.ts`, `ui/src/screens/Scrims.svelte`
- Test: tests in `scrims.rs`, `ui/src/lib/scrims.test.ts`, `ui/src/screens/Scrims.test.ts`

**Interfaces:**
- Consumes: `DECIDED` from task 2.
- Produces: `ScrimFilter.decided_by: Option<DecidedBy>`; `ScrimsView.lost: Vec<LostBy>` with `LostBy { by: Option<DecidedBy>, games: u32 }`; `lostLine(lost: LostBy[]): string | null` in `scrims.ts`.

- [ ] **Step 1: Write the failing Rust tests** in `scrims.rs`:

```rust
#[test]
fn lost_games_are_counted_by_what_decided_them() {
    let mut games: Vec<Scrim> = (1..=5).map(|n| scrim("a", n, "2026-12-01")).collect();
    let how = [Some(DecidedBy::Mistake), None, Some(DecidedBy::Draft), Some(DecidedBy::Draft)];
    for (game, by) in games.iter_mut().zip(how) {
        (game.we_won, game.decided_by) = (Some(false), by);
    }
    // A win doesn't count here, whatever decided it.
    games[4].decided_by = Some(DecidedBy::Fight);
    let lost = |v: &ScrimsView| v.lost.iter().map(|l| (l.by, l.games)).collect::<Vec<_>>();
    assert_eq!(
        lost(&all(&games)),
        [(Some(DecidedBy::Draft), 2), (Some(DecidedBy::Mistake), 1), (None, 1)]
    );
    let filter = ScrimFilter { decided_by: Some(DecidedBy::Draft), ..Default::default() };
    let v = view(&games, &filter);
    assert_eq!((ids(&v), lost(&v)), (vec!["a-4", "a-3"], vec![(Some(DecidedBy::Draft), 2)]));
}

#[test]
fn nothing_is_said_about_lost_games_when_nobody_entered_why() {
    assert!(all(&four()).lost.is_empty(), "one is lost, without the choice");
}
```

- [ ] **Step 2:** `cargo test -p views scrims` → fails to compile. **Implement:** the filter in `keeps`; `lost` counts the kept games with `we_won == Some(false)`, in the order Draft, EarlyGame, Fight, Mistake, not entered, without zeros, and is empty if none of them has the choice. Rerun: passes. Regenerate the bindings.
- [ ] **Step 3: Write the failing interface tests.** In `scrims.test.ts`:

```ts
it('says how the games were lost', () => {
  expect(lostLine([{ by: 'Draft', games: 2 }, { by: 'Mistake', games: 1 }, { by: null, games: 2 }]))
    .toBe('Lost 5: the draft 2 · one mistake 1 · not entered 2')
  expect(lostLine([])).toBeNull()
})
```

  In `Scrims.test.ts`, whose `list()` gets `lost: []`:
  - The filter **Decided by** offers All and the four choices, whatever the games have; choosing "The draft" asks again with `decided_by: 'Draft'`, and All with `null`.
  - With `lost` filled, the line of `lostLine` is shown after the filters and before the games; without, no text starts with "Lost ". The existing test about the filters' own line still passes.
  - An opened game with `decided_by: 'Fight'` says "Decided by a team fight" next to its result; with `null` it says nothing about it.
- [ ] **Step 4:** `npm --prefix ui test -- crims` → the new ones fail. **Implement.** `lostLine` writes the words of `DECIDED` with a small first letter. In `Scrims.svelte` the new filter isn't checked for being gone: its choices never change. Rerun: passes, and `npm --prefix ui run check` is clean.
- [ ] **Step 5: Commit** "Show how scrims were lost".

---

### Task 4: Specs, the whole check, the real window

**Files:**
- Modify: `specs/14-scrims.md` (the sketch and the list of the save form, the Scrims screen, "How a game is kept": the format numbers, and `kind` takes 3), `specs/15-game-story.md` (part B is built)

- [ ] **Step 1: Update both specs**, and say in 15 what differs from the design, if anything does.
- [ ] **Step 2:** `powershell -File scripts/check.ps1 -Installer` → "Green: all checks passed."
- [ ] **Step 3: Try it in the app window** at 1024×700, with invented names. First copy `%APPDATA%\gg.breakingleague.app` to a safe place, and put it back at the end. Save a lost game with **Decided by: The draft** and one without; correct one; use the filter; read both files. Expected: the line "Lost 2: the draft 1 · not entered 1", numbers 2 and 1 in the files, nothing overlaps.
- [ ] **Step 4: Commit** "Spec: what decided a scrim is built", push, and open a **draft** pull request into `agent/app-scrims-record`. Its text says what was tried and what wasn't, and that no dependency was added.
