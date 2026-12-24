# 11 — The series book

**Status:** proposed December 24, 2026. Waiting for approval; nothing is built.

## Why
At MSI 2025 the [rulebook](https://static.wikia.nocookie.net/lolesports_gamepedia_en/images/b/bd/MSI_2025_Rulebook.pdf/revision/latest) kept electronic devices out of the match area and the team rooms for the whole match, also between games (5.2.3). Coaches could bring written or printed notes (5.2.4), and had 13 minutes between games (7.6.3). In those minutes ten more champions lock, the plan breaks, and no app can help. Paper can.

## The idea
One sheet, printed the night before, that stays right for the whole series. Under Fearless a champion never comes back, so the coach **crosses off** all ten picks after each game. **What is left, in the printed order, is the new plan.**

This works because the order of the app's lists at the start of a draft doesn't depend on what is locked. Tested on the 346 held-out drafts, for all 3,460 lists of a team and a role: the first five champions left on paper were **the same five the app would show**, every time.

How long the lists must be, on series the model never saw:

| The real pick was on the sheet | 12 per role | 16 | **20** | 24 |
|---|---|---|---|---|
| Game 1 | 85% | 92% | **94%** | 95% |
| Game 3 | 70% | 83% | **87%** | 89% |
| Game 5 (60 picks) | 48% | 63% | **72%** | 75% |

Twenty per role it is. In game 5, about 10 of the 20 are still open.

## What the coach gets
Two sides of one A4 page. Names and numbers here are invented.

```
SIDE 1 — CROSS OFF EVERY PICK AFTER EACH GAME               Team X · 48 games, latest 2026-10-03
          TOP                JUNGLE             MID                BOT                SUPPORT
THEM      Player A           Player B           Player C           Player D           Player E
          □ Rumble   10 7W   □ Vi       8 5W    □ Azir     7 3W    □ Ashe     5 4W    □ Neeko    6 4W
          □ Renekton  5 5W   □ Xin Zhao 6 3W    □ Ahri •   4 2W    □ Caitlyn  5 3W    □ Rakan •  5 4W
          … 20 rows
US        Player F           …
          □ Gnar      9 6W   …                  □ Ahri •   6 4W    …
          … 20 rows
• is on both teams' lists: picking it takes it from them for the series.

SIDE 2 — BAN THE FIRST ONES STILL OPEN                      THE SERIES
 1 □ Rumble   Player A picked it in 10 of 40, won 7         G1  side ___  won / lost
 2 □ Azir     Player C picked it in 7 of 40, won 3              us   ___ ___ ___ ___ ___
 …  30 rows                                                     them ___ ___ ___ ___ ___
THEY USUALLY BAN  Varus, Rumble, Xin Zhao …                 G2 … G5
THEY TAKE FIRST   dragon 48%, herald 53%, tower 53%         Notes ______________________
```

In the app: a **Book** tab that shows the two sides as they print, for the opponent chosen in Draft, and a **Print** button (the system's dialog also saves a PDF). "Our team" is chosen once and remembered. A team that isn't in the match data gets empty lines to write on.

## Goals
- From opening the app to a printed book in under a minute.
- Readable at arm's length on stage: black on white, no icons, one typeface.
- The proof is part of the product: training measures the table above and Settings shows it.

## Approaches considered
1. **One cross-off sheet (chosen).** Each lock is crossed off once and counts for every later game.
2. **A page per game**, as first pitched. By game 5 the coach would copy 40 locks onto new pages during the break.
3. **"If this is gone, then that" trees.** There are far too many combinations of locks to print.

## Not in this version
- **Prepared drafts:** the coach's own plans, with what breaks each one and what replaces it. This is the next step, once the sheet works.
- Own practice matches, notes typed in the app, other paper sizes than A4 and Letter.

## What would make it a failure
- The sheet disagrees with the app at the start of a draft.
- A coach has to look something up elsewhere during the break.
- It claims to win games. It makes a coach ready faster; the data doesn't show more than that.

## Limits to say out loud
- During a draft the app also reacts to each pick; paper can't. The coach fills that in.
- The device rule differs by league. The LCS 2026 [rulebook](https://cdn.sanity.io/files/dsfx7636/news_live/360cac5b9c29e8891004ca92468a1e2489b2aa71.pdf) keeps wireless devices out of the match area, also between games (8.3.4). It names neither the team rooms nor laptops, so an app may be usable there between LCS games. Ask Cloud9's staff.

## Tests (write first)
- For invented teams and any set of locks, the first five open rows equal the app's list.
- Marks, order, and rows for a team without data. Everything fits two pages at A4 and Letter, checked on a real PDF.
- `#[ignore]`, real data: the table above, and no ban list runs out by game 5.

## Order of work
1. The sheet as data in `draft-engine`, with the replay that measures it.
2. The Book tab, "our team", and the print layout.
3. The numbers in Settings, the README and the demo script.
