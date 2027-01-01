# 15 — How the game went

**Status:** approved December 30, 2026. Both parts are built, as designed here. Part A (Replay) passed its last test, ten games that a coach remembers, on January 1, 2027 ([below](#it-has-to-earn-its-place)).

## Why
A lost game says little about the draft if the team was winning and threw it away. The user's words: *"Suppose that someone made a fatal mistake, it wouldn't be in the draft selection's fault but rather the player."*

The match data has no explanation of any game. It does have every kill, every objective and each player's gold all through the game, so the app can show what happened. Whether it was the draft or the play is for a coach to say.

There are two parts, each useful without the other:
- **A. Replay** shows, after the draft of an official game, how that game went.
- **B. Scrims** lets a coach say what decided a game. The app has no gold or kills of a scrim.

## Goals
- A coach sees within seconds whether a lost game was behind all along or lost from ahead.
- They see the biggest swings, with what happened in each.
- A team can count its scrims by what decided them, and find those the draft lost.

## Not in this version
- Any change to suggestions or to the chance to win a series. Suggestions don't count wins today, so a thrown game already doesn't speak against a champion. The team rating does count it. Rating teams by their early gold as well didn't clearly help to tell who wins the next game (695 later games).
- Gold and kills for scrims.
- Totals per team, such as how often an opponent loses from ahead. A possible next step on Scout.
- Item, vision or position details.

## What would make it a failure
- The app calls a draft bad, or says that a player made a mistake.
- It names *the* deciding moment in a game that had several.
- A coach who remembers the game doesn't recognise it.
- What happened in a game reaches the suggestions of that game's draft.
- Saving a scrim gets slower for a coach who skips the new choice.

## Approaches considered
**For Replay**
1. **Show what happened, and leave the reason to the coach (chosen).** Gold, kills and objectives are in the data and can be checked.
2. **Let the app judge each game: draft or mistake.** The data can't tell a mistake from a good play by the opponent, or from a bad call. A screen that named players' mistakes was in the app before and was removed in December 2026 ([Removed](00-overview.md#removed)).
3. **Have an AI model write a summary.** That sends match data to an outside service, which the data licence doesn't allow (3a), and nobody could check its text.

**For scrims**
1. **One optional choice (chosen).** One click, and it can be counted.
2. **Only the note, as today.** Nothing to build, but a note can't be counted.
3. **Type in gold and kills.** A chore after every game.

## A. Replay: how the game went

### What the coach sees
Names and numbers here are invented.

```
Draft complete   Team X won this game.

How the game went                                                           33:40
Lost from ahead. Team Y was 4,100 gold ahead at 24:10. Teams that far ahead at
that point win about 8 of 10 games.                       At 15:00: Team Y 1,900 ahead

 Team Y          ╭──╮
        ╭────────╯  ╰①╮
 0 ─────╯             ╰───╮②
 Team X                   ╰────────
        5     10    15    20    25    30

① 24:20 to 25:30  Team X gains   Team Y lost 4 · Team X lost 1 · Baron for Team X
                                 4,100 ahead, then 300 behind · First to die: Vi (Team Y)
② 28:00 to 29:20  Team X gains   …
```

- It appears once the draft of a game is complete, between the result line and the two teams. A last step **How it went**, after the 20 turns, leads straight to it. The buttons, the arrow keys and **Play** reach it too. Play stays there for 10 seconds instead of 2.5.
- **The curve** is the gold lead, with the leading team's side of the line in its colour.
- **The first sentence** is about the team that lost. It has three forms:

| The losing team, from 10:00 on | Sentence | Share of games |
|---|---|---|
| Was never ahead | "Never ahead after 10:00. Team Y was level or behind from then to the end." | 38% |
| Was ahead, with a chance below 75% | "Was ahead at times. Team Y's best chance after 10:00 was a lead of 1,200 gold at 17:30." | 38% |
| Had a chance of 75% or more | "Lost from ahead. …", as above | 24% |

- **"8 of 10"** is the chance at that moment, rounded. From 95% on it says "nearly every game".
- **At 15:00** shows who led after the early game. Of what we tested, this is the part of a game that the champions say most about. Players and calls shape it too, so the app adds no comment.
- **The biggest swings**, at most three, in the order they happened, with: which team gained, deaths on both sides, objectives taken, the gold lead before and after, and the champion that died first with its team. What didn't happen is left out.
- **The biggest one is marked only when it clearly was**, which is 1 game in 4. In the others several swings were about equally big, and the app doesn't choose one.
- A game that had no big swing says so: "No single big swing." That is 3 games in 100.
- A game without a result shows the curve and the swings, without the sentence. A game whose gold is missing shows neither, and says that it isn't in the match data.
- Without a trained model there is no sentence about the losing team and there are no swings: the panel shows the curve and "At 15:00", and says that the rest needs the draft model.

### Rules
- **The chance to win a game** comes from two things: the gold lead as a share of both teams' gold, and the minute. The same share counts for more later on. Two weights are learned from the training series, like the model's other weights, and kept in the model file, never in git.
- **A swing** is the largest change of that chance within 90 seconds, from 5:00 on. It counts from 15 points. Swings of one game don't overlap, but one may start at the moment another ended: a lead can be lost as soon as it is won. It is clearly the biggest if it is at least 10 points larger than the next.
- **What belongs to a swing:** kills and objectives from 3 seconds before to 3 seconds after it. Where two swings touch, what happened up to that moment counts in the earlier one, and the rest in the later one. Objectives shown: Baron, dragons with the Elder Dragon, Atakhan, Rift Herald, towers and inhibitors. Towers are counted, not listed.
- **Champions, not player names.** Who played what is on the same screen. The app names who died first, not whose fault it was.
- **Only after the draft.** The suggestions and the series chance for a turn never see anything of that game, as today.
- Only the wording and the drawing are in the interface. The sentence, the swings and their facts are worked out in Rust.

### What we measured
On all 1,697 valid games, with the weights learned on 1,347 of them and checked on the other 350:

| The app gives the leading team | It won |
|---|---|
| 55% | 54% |
| 65% | 64% |
| 75% | 72% |
| 85% | 85% |
| 95% | 96% |

- A team that got to 75% first went on to win 80% of the held-out games.
- 96% of the swings contain a kill or an objective of the team that gained.
- Gold is complete: all ten players are in every reading, never more than 25 seconds apart.
- Before 5:00 the chance moves by a lot for little gold, so swings start there.

**Measured again with the finished code**, on 1 January 2027, on the same held-out games: 55% won 53%, 65% won 65%, 75% won 73%, 85% won 86% and 95% won 97%. The biggest swing is marked in 24% of all games, and 4% have no swing. The three sentences come to 40%, 37% and 23%.

### It has to earn its place
Both must hold before it is merged:
1. On the held-out games, the chance given and the share won differ by at most 5 points in each row of the table above.
2. **A coach opens ten games they remember.** In at least nine, the sentence is right and the swings include the moment they would name. If not, part A is left out and the result is written here. (The approved design said eight; raised to nine on January 1, 2027, before any result was reported.) **Passed on January 1, 2027:** nine or more of the ten were right, as reported by the person who checked them. Which games they were wasn't written down.

### Limits to say out loud
- Gold doesn't show everything. Baron's and the Elder Dragon's strength, a dragon soul and stronger late-game champions aren't in it.
- "Lost from ahead" doesn't mean that someone made a mistake. The opponent may have drafted for the late game.
- Of teams with a 75% chance, 1 in 4 loses. That is what 75% means, and nothing odd has to happen for it.

### Cost
- The gold is kept every 10 seconds, with the kills and objectives. The games kept on disk and the web version's data file may each grow by 1.5 MB at most.
- Reading all matches, which happens at the first start, may take a quarter longer at most (now about 11 seconds).
- Opening a series stays as fast as it is.
- **Measured:** the games kept on disk and the web version's data file each grew by 1.18 MB, to 2.5 MB. Reading all matches on 4 threads takes 6.5 seconds instead of 6.2. Opening one of the latest 40 series takes 27 ms, as it does without the new data.
- The first start after the update reads all matches again and needs a newly trained model. `cargo setup` does both.

**The web version has it too.** Its data file then also holds gold, kills and objectives, so the rules for who may open the site stay as they are ([12](12-web.md#publishing-it)).

## B. Scrims: what decided it

### What the coach sees
In the save form, under the result, and in **Change** on the Scrims screen:

```
Result      [Lost ▾]
Decided by  [Not entered ▾]     The draft · The early game · A team fight · One mistake
```

- It starts at **Not entered** and never has to be filled in. It works for wins and losses.
- If none of the four fits, it stays at **Not entered** and the note says why.
- It asks what decided the game, not who. Everyone on the team can read these games once there is a team folder. A coach who wants to name someone can use the note.
- The coach decides. The app suggests nothing, because it knows nothing about how a scrim went.

On the Scrims screen there is one more filter, and one more line when lost games are in the list:

```
Scrims    12 games   Won 7 of 12
Opponent [All ▾]  Patch [All ▾]  Player [All ▾]  Champion [Locke ▾]  Decided by [All ▾]
Lost 5: the draft 2 · one mistake 1 · not entered 2
```

- The line follows the filters, so with a champion chosen it shows how the games with that champion were lost. It is left out when none of the lost games has it entered.
- An opened game shows it next to the result.
- It fits at 1024×700. The filters may take a second line.

### Rules
- It is kept in the game's own file, next to the result and the note. A file that has it gets the next format number, so that an older version of the app names the file as newer instead of losing the choice at the next correction. A file without it keeps the old number.
- `kind`, planned for step 5 of [14](14-scrims.md#how-a-game-is-kept), then takes the number after that.
- A correction of it goes into the log like any other change.
- It never changes a suggestion.

## Left to the builder
Names, layout details, how the numbers are packed, and where the calculation lives. Suggested: the type for a game's course in `core-model`, reading in `grid-adapter`, the chance and the swings in `draft-engine`, the sentence and facts in `views`. No new dependency is expected; the curve is a plain SVG.

## Tests (write first)
On invented games:
- **Reading:** gold of both teams every 10 seconds; a wild clock value changes nothing; a rolled-back game leaves nothing; objectives go to the right team, also when the team and not a player took them.
- **Chance:** level gold is 50%; the same share of gold counts for more later; both teams' chances add up to 100%.
- **Swings:** found in the right place; no overlap; none before 5:00; none below 15 points; at most three; two about equal ones aren't marked.
- **Sentence:** each of the three forms, right at 50% and 75%; no result; no gold.
- **Replay:** every turn is the same with and without the game's course; the new last step is reached by click, keys and Play.
- **Scrims:** a file without the choice reads as before and keeps its number; one with it reads back the same; a newer number is named and left alone; the filter; the line with and without entries; saving without touching the choice.
- **Web:** Replay shows the same as on the desktop.

On the real data, run locally: the table under "What we measured", and the reading time.

## Order of work
One pull request each. They build on [pull request 2](https://github.com/Danixjg/Draft-League/pull/2).
1. **B: what decided a scrim.** Small, and needs nothing from A.
2. **The type for a game's course** in `core-model`, in its own pull request, as the project's rules ask. It is merged only together with step 3, so that no code waits without a use.
3. **A: how the game went** on Replay, ending with the coach's ten games.

The last one also updates [00](00-overview.md), [02](02-data.md), [12](12-web.md) and [13](13-replay.md); the first one [14](14-scrims.md).
