# How the game went, on Replay. Implementation plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** After the draft of a game on Replay, a coach sees how that game went: the gold lead, whether the loser had been ahead, and the biggest swings.

**Architecture:** `grid-adapter` keeps a game's gold every 10 seconds, its deaths and its objectives in a new `core-model` type. `draft-engine` learns two weights that turn gold and time into a chance to win, and finds the swings in it. `views` works out the facts, and the interface words and draws them.

**Tech stack:** Rust 2021, serde, specta, Svelte 5, SVG, Vitest. No new dependency.

**Spec:** [specs/15-game-story.md](../../../specs/15-game-story.md), part A. Also read [specs/13-replay.md](../../../specs/13-replay.md), [specs/02-data.md](../../../specs/02-data.md) and `AGENTS.md`.

**Not here:** part B, [what decided a scrim](2026-12-30-what-decided-a-scrim.md). Nothing here needs its code, but this work goes on top of its branch, because both change spec 15.

## Global constraints

- "The suggestions and the series chance for a turn never see anything of that game, as today."
- "Champions, not player names." The app says who died first, never whose fault it was, and never judges the draft.
- "Only the wording and the drawing are in the interface."
- Swings: within 90 seconds, from 5:00 on, from 15 points, at most three, no overlap. Clearly the biggest: at least 10 points larger than the next change, also when that one is below 15 points.
- "The gold is kept every 10 seconds." The kept games (now 1,328,575 bytes) and the web data file may each grow by 1.5 MB at most. Reading all matches may take a quarter longer at most.
- Match data, and anything made from it, never goes into git: no weights, no caches, no pictures of real games. Test data is invented.
- No `unwrap()`/`expect()` in library code. The `core-model` change has its own pull request and is merged only together with the rest.
- Never `git add -A`. Before every commit: add files by name, run `scripts/check-no-data.ps1` in PowerShell, look at `git diff --cached --name-only`.
- Commits end with `Co-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>`.
- After changing a type the interface sees: `UPDATE_BINDINGS=1 cargo test -p app bindings`, and commit `ui/src/lib/bindings.ts` with it.

## Review focus

1. **The clock of a running game steps back** (one valid game in the data does, by 15 and 44 seconds) → no 10-second step is written twice, and deaths stay in time order. Task 2.
2. **The first to die played a champion the app doesn't know** → the death counts, and nobody is named as first; naming the second one would be wrong. Task 4.
3. **The game ended before 15:00, or before 10:00** → no "At 15:00", or no sentence about the loser. Task 4.
4. **The loser's best lead rounds to 0** → "Never ahead", not "0 gold ahead". Task 4.
5. **The coach's team changes sides in game 2, or the series is opened from the other team** → every name goes with the right side. Task 5.

## Files

| File | What it does |
|---|---|
| `crates/core-model/src/course.rs` (new) | How a game went: gold, deaths, objectives |
| `crates/grid-adapter/src/clock.rs` (new) | The game clock, moved out of `firsts.rs` unchanged |
| `crates/grid-adapter/src/course.rs` (new) | Reads the course from the feed |
| `crates/draft-engine/src/course.rs` (new) | The chance to win, and the swings |
| `crates/views/src/game_story.rs` (new) | The facts the panel shows |
| `ui/src/lib/story.ts` (new) | Wording, and the curve's lines |
| `ui/src/lib/GameStory.svelte` (new) | The panel |

---

### Task 1: The type (its own pull request)

**Files:**
- Create: `crates/core-model/src/course.rs`
- Modify: `crates/core-model/src/{lib.rs,game.rs}`, and `course: Course::default()` wherever a `GameRecord` is made: `crates/grid-adapter/src/record.rs`, `crates/views/src/testing.rs`, `crates/draft-engine/tests/synth/mod.rs` (twice)
- Test: `crates/core-model/tests/{contract.rs,specta.rs}`

**Interfaces — produces:** (all with the derives of `Participant`, `Course` also `Default`)

```rust
/// Seconds in one step of [`Course::earned`].
pub const COURSE_STEP_S: u32 = 10;

pub struct Course {
    /// Seconds until the game was won.
    pub length: u32,
    /// What blue and red earned in each step, in tens of gold; the first entry is what they
    /// had at 0:00. Empty when the data has no gold.
    pub earned: Vec<[u16; 2]>,
    /// In time order, as are the objectives.
    pub deaths: Vec<Death>,
    pub objectives: Vec<Objective>,
}
/// `side` died. `who`: their place in `GameRecord::participants`; `None` if they aren't there.
pub struct Death { pub t: u32, pub side: Side, pub who: Option<u8> }
/// `side` took it.
pub struct Objective { pub t: u32, pub side: Side, pub what: Taken }
/// In the order a list shows them. `Copy, Eq, Hash, Ord` too.
pub enum Taken { Baron, ElderDragon, Dragon, Atakhan, RiftHerald, Inhibitor, Tower }

impl Course {
    /// Blue's and red's gold at each step, from 0:00.
    pub fn gold(&self) -> Vec<[u32; 2]>;
}
```

`GameRecord` gets `pub course: Course` as its last field.

- [ ] **Step 1: Set up.** `git switch -c agent/core-game-course agent/app-scrim-decided`
- [ ] **Step 2: Write the failing tests.** In `contract.rs`, `game_record_round_trips` gets a course with one of everything, and:

```rust
#[test]
fn gold_adds_up_what_was_earned() {
    let course = Course {
        earned: vec![[250, 250], [0, 0], [40, 31]],
        ..Course::default()
    };
    assert_eq!(course.gold(), [[2500, 2500], [2500, 2500], [2900, 2810]]);
    assert!(Course::default().gold().is_empty());
}
```

  `specta.rs` lists the four new types.
- [ ] **Step 3:** `cargo test -p core-model --all-features` → fails to compile. **Implement**, then `cargo test --workspace` passes.
- [ ] **Step 4: Commit** "Add the type for how a game went", push, open a **draft** pull request into `agent/app-scrim-decided`. Its text says that it is merged only together with the next one.

---

### Task 2: Read it from the feed

**Files:**
- Create: `crates/grid-adapter/src/{clock.rs,course.rs}`, `crates/grid-adapter/tests/course.rs`
- Modify: `crates/grid-adapter/src/{lib.rs,firsts.rs,record.rs}`, `crates/grid-adapter/tests/{common/mod.rs,grid.rs}`

**Interfaces — produces:** `GameRecord::course`, filled for every game.

**What the feed has** (checked on 250 series): each team's `totalMoneyEarned` in `seriesState.games[].teams[]`. Every death is an event ending in `-killed-player`; 26 of 16,263 have the game or a team as the killer, and count too. An objective comes once as `player-killed-*TierNPC` with target `baron`, `elderDragon`, `riftHerald`, `*Drake` or `*Atakhan`, and once more as `…-completed-slay…`, which isn't read. Towers are `*-destroyed-tower`, inhibitors `*-destroyed-fortifier`, by a player or a team. The actor's state has the side; if not, what `firsts.rs` does to find it.

- [ ] **Step 1:** `git switch -c agent/app-replay-course`. Move `Clock` to `clock.rs`; `cargo test -p grid-adapter` passes as before. Then read all matches three times with `cargo test --release -p draft-engine --test metrics -- --ignored every_real_draft`, which uses 4 threads, and note the times it prints: step 5 compares with them.
- [ ] **Step 2: Write the failing tests** in `tests/course.rs`. `common` gets `gold(clock, blue, red)`, an event whose state has the clock and both teams' gold.
  - `gold_is_kept_every_ten_seconds`: readings at 0 (2500, 2500), 12 (2600, 2500) and 31 (3000, 2900), won at 31 → `gold()` is `[[2500, 2500], [2500, 2500], [2600, 2500], [2600, 2500], [3000, 2900]]` and `length` 31. A step has the last reading up to its time; one more step holds the end.
  - `rounding_does_not_add_up`: 100 readings, 10 seconds apart, each 4 gold more than the last → every step of `gold()` is within 5 of what was read.
  - `gold_that_is_taken_back_is_not_earned_twice`: 2600, then 2550, then 2700 → `[2600, 2600, 2700]`.
  - `a_wild_clock_changes_nothing`: a reading at 35,302,736 between 12 and 31 → the same as the first test.
  - `a_clock_that_steps_back_writes_no_step_twice`: readings at 0, 50, 30 and 60, with a death at 48 and one at 32 → 7 steps, and deaths at 32 and 48 in this order.
  - `deaths_and_objectives_go_to_the_right_side`: a kill by a player, one by the game and one by a team; Baron by a player without a side in the event; an infernal drake, the Elder Dragon, an Atakhan, a Rift Herald; a tower by a team; an inhibitor by a player. Each has the time, side and kind it should, `who` points at the victim in `participants`, and void grubs aren't there.
  - `what_comes_after_the_win_is_left_out`, and `a_rolled_back_game_leaves_nothing`: its deaths and gold aren't in the next game.
  - `a_game_without_gold_has_none`: `earned` is empty, the deaths are there.
- [ ] **Step 3:** `cargo test -p grid-adapter --test course` → fails: the course is empty.
- [ ] **Step 4: Implement.** `LightGame` also reads the teams' id and gold, so no state is parsed twice. The sides are known at the end, from the final state, as for the firsts.
- [ ] **Step 5:** `cargo test -p grid-adapter` passes. Then on the real data, add to `tests/grid.rs`:
  - `every_finished_game_has_its_course` (ignored): each valid game with a winner has gold for its whole length, within one step; per game there are 25 to 31 deaths and 17 to 25 objectives on average. Expected: passes.
  - `cargo test --release -p grid-adapter --test grid -- --ignored full_corpus` still passes.
  - `every_real_draft` three times again. Expected: the middle time is at most a quarter longer than in step 1. If not, find out what costs it before going on.
- [ ] **Step 6: Commit** "Read how a game went from the match data".

---

### Task 3: The chance to win, and the swings

**Files:**
- Create: `crates/draft-engine/src/course.rs`
- Modify: `crates/draft-engine/src/{lib.rs,model.rs,train.rs,store.rs}` (`MODEL_FORMAT` 9), `crates/draft-engine/tests/store.rs` (a weight that isn't the default)
- Test: in `course.rs`, `crates/draft-engine/tests/{train.rs,metrics.rs}`

**Interfaces:**
- Consumes: `Course::gold`, `COURSE_STEP_S`.
- Produces:

```rust
/// In `Weights`. For winning a game under way: the gold lead, and the lead × time.
pub course: [f32; 2],   // default [2.0, 2.0]

impl Weights {
    /// Blue's chance to win at each step of [`Course::gold`].
    pub fn game_chances(&self, gold: &[[u32; 2]]) -> Vec<f32>;
}
/// Between two moments, in seconds, `gained`'s chance rose by `by`.
pub struct Swing { pub from: u32, pub to: u32, pub gained: Side, pub by: f32 }
pub struct Swings {
    /// At most three, in time order.
    pub shown: Vec<Swing>,
    /// The one in `shown` that was clearly the biggest.
    pub biggest: Option<usize>,
}
pub fn swings(chances: &[f32]) -> Swings;
```

**The chance:** `share = (blue − red) / (blue + red)`, 0 without gold. The two reasons are `10·share` and `10·share·t/1800`, and the chance is `odds` of their `value` against 0, as in `chance.rs`.

**The swings:** for each step from 5:00 on and each side, take the rise from that side's lowest chance in the 90 seconds before it (from 5:00 on; the latest, if equal). Take the largest rise, then the next largest that has no moment in common with those taken, and so on; of equal ones the earlier. The first three from 0.15 are shown. The biggest is marked if the next one in that order, shown or not, is at least 0.10 smaller, or there is none.

- [ ] **Step 1: Write the failing tests** in `course.rs`. `steps(&[(0, 0.5), (610, 0.9)])` gives half an hour of chances that hold until the next change.

```rust
#[test]
fn the_same_share_of_gold_counts_for_more_later() {
    let weights = Weights { course: [2.0, 3.0], ..Weights::default() };
    let at = |gold: [u32; 2], step: usize| weights.game_chances(&vec![gold; step + 1])[step];
    assert_eq!(at([9_000, 9_000], 90), 0.5);
    // A tenth of all gold ahead: odds of e² at 0:00 and e⁵ at 30:00.
    assert!((at([11_000, 9_000], 0) - 0.8808).abs() < 1e-3);
    assert!((at([11_000, 9_000], 180) - 0.9933).abs() < 1e-3);
    assert!((at([11_000, 9_000], 90) + at([9_000, 11_000], 90) - 1.0).abs() < 1e-6);
}

#[test]
fn swings_are_found_where_they_happened() {
    let s = swings(&steps(&[(0, 0.5), (610, 0.9), (1210, 0.7)]));
    let found: Vec<_> = s.shown.iter().map(|x| (x.from, x.to, x.gained)).collect();
    assert_eq!(found, [(600, 610, Side::Blue), (1200, 1210, Side::Red)]);
    assert_eq!(s.biggest, Some(0));
}
```

  And, with the same helper:
  - `about_equal_swings_are_not_marked`: 0.5, 0.8, 0.55 → two shown, none marked.
  - `the_next_change_counts_even_when_it_is_not_shown`: 0.5, 0.7, 0.58 → one shown, none marked; 0.5, 0.7 → one, marked.
  - `nothing_before_five_minutes`: a jump from 0.5 to 0.9 at 300 → none; at 310 → one.
  - `at_most_three_in_time_order`: four jumps of which the second is the smallest → the other three, in time order.
  - `a_slow_rise_is_cut_into_swings_that_do_not_overlap`: 0.02 more every 10 seconds from 600 to 900 → each starts after the last one ended.
  - `fourteen_points_are_no_swing`.
- [ ] **Step 2:** `cargo test -p draft-engine course` → fails to compile. **Implement.** Rerun: passes.
- [ ] **Step 3: Write the failing training tests** in `train.rs`: invented games in which the team with more gold always wins give weights that say so (`game_chances` above 0.9 at 30:00 for a tenth of all gold); games without a course give the default; changing the course of a held-out series changes no weight.
- [ ] **Step 4: Implement** in `learn_weights`: one choice every 2 minutes from 5:00 of each valid training game with a winner and gold. Raise `MODEL_FORMAT`. `cargo test -p draft-engine` passes.
- [ ] **Step 5: Check it on the real matches.** Add to `tests/metrics.rs`, ignored, `the_chance_to_win_a_game_is_as_often_right_as_it_says`: on held-out games, the leading side's chance every minute from 5:00, in rows 50–60 to 90–100; print each row's mean chance and share won; assert that they differ by at most 0.05, and that the biggest swing is marked in 21 to 31% of all games and missing in at most 5%.
  Run `cargo test --release -p draft-engine --test metrics -- --ignored --nocapture the_chance`. Expected: about the table in the spec, 26% and 3%. **If a row is further off, stop and say so: then the panel isn't built.**
- [ ] **Step 6: Commit** "Work out the chance to win a game, and its swings".

---

### Task 4: The facts for the panel

**Files:**
- Create: `crates/views/src/game_story.rs`
- Modify: `crates/views/src/{lib.rs,replay.rs,testing.rs}`, `crates/web/src/site.rs` (`BLSITE_4`), `ui/src/lib/bindings.ts` (generated)
- Test: in `game_story.rs` and `replay.rs`, `crates/web/tests/web.rs`

**Interfaces:**
- Consumes: `Course`, `Taken`, `Weights::game_chances`, `swings`.
- Produces: `ReplayGame.story: Option<GameStory>`, `None` without gold. Gold numbers other than `lead` are rounded to hundreds.

```rust
pub struct GameStory {
    pub length: u32,
    /// Blue's gold less red's, every 10 seconds from 0:00.
    pub lead: Vec<i32>,
    /// `None` without a result, or for a game that ended before 10:00.
    pub loser: Option<Loser>,
    /// Blue's lead at 15:00; `None` if the game had ended.
    pub at_15: Option<i32>,
    pub swings: Vec<SwingStory>,
    pub biggest: Option<u32>,
}
/// `best`: when their chance was highest, of the times they led from 10:00 on; `None` if never.
pub struct Loser { pub side: Side, pub best: Option<Best> }
/// `wins_of_ten`: from a chance of 75% on, how many of 10 games such a team wins; 10 from 95% on.
pub struct Best { pub at: u32, pub gold: u32, pub wins_of_ten: Option<u8> }
pub struct SwingStory {
    pub from: u32,
    pub to: u32,
    pub gained: Side,
    /// Deaths of blue and red.
    pub deaths: [u32; 2],
    pub objectives: Vec<TakenCount>,
    /// Blue's lead before and after.
    pub lead: [i32; 2],
    pub first_death: Option<FirstDeath>,
}
/// The gaining side's first, then in the order of `Taken`.
pub struct TakenCount { pub side: Side, pub what: Taken, pub count: u32 }
pub struct FirstDeath { pub side: Side, pub name: String }

pub fn game_story(g: &GameRecord, weights: &Weights, champions: &Champions) -> Option<GameStory>;
```

- [ ] **Step 1: Write the failing tests** in `game_story.rs`. `testing.rs` gets `course(length, lead: impl Fn(u32) -> i32) -> Course`: at second `t` each team has `2500 + 30·t` gold, blue half the lead more and red half less.

```rust
/// Blue is 4,100 ahead at 24:10, loses that by 25:50, and then the game.
fn thrown(t: u32) -> i32 {
    let t = t as i32;
    match t {
        0..=1450 => 4100 * t / 1450,
        1451..=1460 => 4100,
        1461..=1550 => 4100 - 4400 * (t - 1460) / 90,
        _ => -300 - 1700 * (t - 1550) / 250,
    }
}
```

  - `says_that_a_game_was_lost_from_ahead`: that course, 1800 long, red won → `loser` is blue with `Best { at: 1450, gold: 4100, wins_of_ten: Some(8) }`; `at_15` is 2500; one swing, from 1460 to 1550, gained by red, `lead` `[4100, -300]`, `biggest` `Some(0)`.
  - `says_that_the_loser_was_ahead_at_times`: blue at most 1,200 ahead, at 17:30, red won → `Best { at: 1050, gold: 1200, wins_of_ten: None }`.
  - `says_that_the_loser_was_never_ahead`: behind all along → `best` is `None`; also when 40 gold ahead, and when ahead only before 10:00.
  - `rounds_the_chance_to_games_of_ten`: 0.749 → `None`, 0.75 and 0.84 → 8, 0.86 and 0.94 → 9, 0.95 and 0.99 → 10.
  - `a_swing_has_what_happened_in_it`: with deaths 3 seconds before and after it and 4 seconds before and after it, two towers and Baron for red, a dragon for blue → the first two deaths count, the others don't; objectives are red's Baron, red's towers with 2, blue's dragon; the first death has its champion's name and side.
  - `nobody_is_named_when_the_first_death_is_unknown`: `who` of the first is `None` → it counts, and `first_death` is `None`.
  - `a_short_game_says_less`: 14:00 long → no `at_15`; 9:00 long → no `loser` either.
  - `without_a_result_there_is_no_loser`, and `without_gold_there_is_no_story`.
- [ ] **Step 2:** `cargo test -p views game_story` → fails to compile. **Implement**, and rerun: passes.
- [ ] **Step 3: Write the failing Replay and web tests.**
  - `replay.rs`, `the_course_of_a_game_changes_no_turn`: the same series with and without courses, in the earlier games too → equal except for `story`, and that is there for each game, or `None`.
  - `web.rs`, `replay_shows_the_same_as_the_desktop`: a drafted game with a course, asked for with `replay_series` → the same JSON as `views::replay::replay` gives.
- [ ] **Step 4:** Both fail. **Implement**: `replay` fills `story` with the weights in use. Rerun: `cargo test -p views -p web -p app` passes. Regenerate the bindings.
- [ ] **Step 5: Commit** "Work out what Replay says about a game".

---

### Task 5: The panel

**Files:**
- Create: `ui/src/lib/story.ts`, `ui/src/lib/story.test.ts`, `ui/src/lib/GameStory.svelte`
- Modify: `ui/src/screens/Replay.svelte`, `ui/src/screens/Replay.test.ts`

**Interfaces:** consumes `GameStory` from the bindings. `story.ts` produces, with `name: (side: Side) => string`:

```ts
clock(seconds: number): string                      // 1450 → "24:10"
loserLine(l: Loser, name): string
earlyLine(lead: number, name): string
swingLines(s: SwingStory, name): string[]           // one per line on screen
curve(lead: number[], width: number, height: number): { blue: string; red: string; zero: number }
```

`curve` gives two closed SVG paths around the line of 0 at `zero`: `blue` where blue leads, drawn above it, and `red` below. Both use the same scale, from the largest lead of the game.

- [ ] **Step 1: Write the failing tests** in `story.test.ts`, with blue as Team Y and red as Team X:

```ts
it('says how the loser had been doing', () => {
  const line = (best: Best | null) => loserLine({ side: 'Blue', best }, name)
  expect(line(null)).toBe('Never ahead. Team Y was behind from 10:00 to the end.')
  expect(line({ at: 1050, gold: 1200, wins_of_ten: null }))
    .toBe("Was ahead at times. Team Y's best moment was 1,200 gold ahead at 17:30.")
  expect(line({ at: 1450, gold: 4100, wins_of_ten: 8 }))
    .toBe('Lost from ahead. Team Y was 4,100 gold ahead at 24:10. Teams that far ahead at that point win about 8 of 10 games.')
  expect(line({ at: 1450, gold: 9000, wins_of_ten: 10 })).toContain('win nearly every game.')
})
```

  - `earlyLine`: 1900 → "At 15:00: Team Y 1,900 ahead", −300 → "At 15:00: Team X 300 ahead", 0 → "At 15:00: level".
  - `swingLines`, for red's swing from 1460 to 1530 with `deaths: [4, 1]`, Baron and two towers for red, `lead: [4100, -300]` and Vi of blue first → `['Team Y lost 4 · Team X lost 1 · Baron and 2 towers for Team X', 'Team Y 4,100 ahead, then 300 behind · First to die: Vi (Team Y)']`. The lead is told of the team that was ahead before; from level, of the one ahead after. No deaths, objectives or first death → those parts are left out. One tower is "1 tower".
  - `curve([0, 100, -100], 200, 100)`: `zero` is 50; the blue path has no point below it, the red one none above it, and they meet it at the same place; all zeros give flat paths, not `NaN`.
- [ ] **Step 2:** `npm --prefix ui test -- story` → fails. **Implement** `story.ts`. Rerun: passes.
- [ ] **Step 3: Write the failing Replay tests.** The games in `Replay.test.ts` get `story` on their finished draft; game 2 has `our_side: 'Red'`.
  - The timeline ends with a button **How it went**. A click, the arrow keys and **Play** each reach it, and only there the heading "How the game went" with "33:40" is shown, between the result and the two teams.
  - The names go with the sides in both games, and still do when the same series is opened from the other team.
  - The swings are a numbered list, "24:20 to 25:30  Team X gains". The marked one says "The biggest swing"; without a mark nothing does. Without swings it says "No single big swing."
  - Without a loser there is no sentence, but the curve is there. With `story: null` it says "How this game went isn't in the match data."
  - The curve is a picture with a name (`role="img"`, `aria-label` "Gold lead over the game").
- [ ] **Step 4:** They fail. **Implement** `GameStory.svelte` and the step in `Replay.svelte`. The step is the finished draft, which is already the last entry of `turns`, so `step()` stays as it is. Read the `dataviz` skill before drawing the curve: team colours from the app's own variables, a line at 0, a mark every 5 minutes, the swings' numbers on it.
- [ ] **Step 5:** `npm --prefix ui test` and `npm --prefix ui run check` pass. Look at it in the browser at 1024×700 with invented data: nothing overlaps, three swings fit.
- [ ] **Step 6: Commit** "Show how a game went on Replay".

---

### Task 6: Real matches, specs, the coach's ten games

**Files:** `specs/{00-overview,02-data,12-web,13-replay,15-game-story}.md`

- [ ] **Step 1: Sizes and first start.** First copy `%APPDATA%\gg.breakingleague.app` to a safe place, and put it back at the end. The app must use this folder's own `.cache`, not another checkout's: a new model there would stop the other builds. Run `cargo setup --web`, then start the app once. Expected: the kept games at most 2,828,575 bytes, the web data file at most 1.5 MB larger than before, a series opens as fast as before (about 50 ms), and an old model file is refused with the message that names `cargo setup`.
- [ ] **Step 2: Shares.** Over all valid games, count the three sentences with a throwaway test. Expected: near 38, 38 and 24%. More than 3 points off means the rules differ from what was measured: find out why.
- [ ] **Step 3: Update the specs.** 00: what Replay shows, and why this isn't the review that was removed. 02: what is read, and the sizes. 12: what the data file holds. 13: the panel and the last step. 15: built, and what differs.
- [ ] **Step 4:** `powershell -File scripts/check.ps1 -Installer` → "Green: all checks passed."
- [ ] **Step 5: In the app window**, at 1024×700: three series, both teams' view, every way to reach the last step. No pictures of it go into git.
- [ ] **Step 6: Commit** "Spec: how the game went is built", push, open a **draft** pull request into `agent/core-game-course`. Its text has the table of task 3, the times and sizes, and that no dependency was added.
- [x] **Step 7: The coach's ten games.** The user opens ten games they remember and says for each: is the sentence right, and are the swings the moments they would name? At least nine must be right (raised from eight on January 1, 2027). If not, this pull request and the one of task 1 aren't merged, and the result goes into spec 15. **Only the user can do this step; nobody ticks it for them.** Their answer on January 1, 2027: nine or more.
