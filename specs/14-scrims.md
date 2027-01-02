# 14 — Scrims: a team's own games

**Status:** approved December 29, 2026. Step 1 of the [order of work](#order-of-work) is built: saving, listing, correcting and deleting on one computer. Steps 2 to 6 aren't; what this document says about them is the design.

## Why
When a champion comes out and a new competition starts, the match data says little: no pro has played the champion yet, and a team's own official matches are months old. The team's scrims are the first real evidence. The user's direction: *"rather than using other people's data, we should collect our own games to do proper analysis"*, with a way *"to record, submit and trace their own scrimmages"*. No solo queue. Oracle's Elixir stays as a source of pro matches and gets its own design after this one.

What the match data shows about own games (replayed drafts, real pick in the app's top five of any role):

| What the app knew | Real pick found |
|---|---|
| Every match | 61.2% |
| Only the team's own official matches | 52.8% (own picks 55.4%, the opponent's 50.2%) |

*9,870 picks of the 12 teams with the most games. So a team's own games are added to the other matches and never replace them.*

| What the app knew about the two teams | Real pick found |
|---|---|
| Everything up to the day of the match | 60.0% |
| Only matches older than 8 weeks | 58.1% |
| Nothing | 58.9% |

*16,970 picks. After a long break, a team's old matches are no better than none. That is the gap scrims fill.*

**No scrim was available to test with.** Whether scrims improve the suggestions is unknown until a team has recorded some.

## Goals
- **Record:** a scrim drafted in the app is saved in under 30 seconds after the draft.
- **Submit:** a saved game reaches everyone on the team without a server or an account, and is never lost when the shared folder can't be reached.
- **Trace:** from any count in the app to the games behind it, and who entered them.
- **Learn:** our own suggestions know what our players practise, including a champion no pro has picked yet.
- **Check:** Settings shows whether scrims helped on our official matches.

## Not in this version
- Importing GRID's scrim files. It is the next step for a team that has access: we haven't seen such a file yet.
- Reading the League client or replay files. Riot doesn't support the first, and the second has no known draft order.
- Players submitting their own games. A coach or analyst enters them for everyone.
- Opponents' tendencies from scrims, a win chance for a comp, statistics from inside the game (gold, kills).
- Scrims in the web version.

## What would make it a failure
- A suggestion moves because of scrims, and no line says so.
- "Likely bans for Team X" moves because of scrims Team X has never seen.
- A recorded game is lost, or a file that couldn't be read is skipped silently.
- A scrim ends up in git, in the web version, or anywhere but the folder the team chose.
- The app calls a comp good after a handful of games.

## Approaches considered
1. **Enter it in the app (chosen by the user).** The Draft screen already takes every ban and pick in order, and works for any team. Someone has to do it.
2. **Import GRID scrim files.** Little typing, but only for teams with access. Later.
3. **Read the League client.** No typing, but unsupported by Riot, and this app never talks to the client.

For sharing, a folder the team already syncs (OneDrive, Google Drive) was chosen over a server: no accounts, no costs, and we never hold a team's scrims.

The overview removed "typed-in champion pools" as a chore. This differs: the draft is entered because the coach wants suggestions during the scrim, and saving it is the only extra step.

## What the coach sees
Names and numbers here are invented.

### Draft
Starting a series has the option **Scrim: play every game**. Without it a series ends once a team has won most of its games, but a scrim block goes on at 2–0. It has 1, 3 or 5 games; a coach who stops earlier saves what was played. Sides, draft order and Fearless work as in any series. A scrim shows no chance to win the series and doesn't say who has First Selection.

Once a game is finished, the series bar has **Save as scrim**. It works for any series, for a coach who forgot the option.

```
Save as scrim                                                       Team Y · 3 games
Against [Team X          ]   Date [2026-12-29]   Patch [16.24]   Entered by [Coach A]

  Game 1  Blue                Game 2  Red                 Game 3  Blue
  Result      Won ▾           Result      Lost ▾             …
  Decided by  Not entered ▾   Decided by  The draft ▾
  Top      Gnar     Player A ▾     …                         …
  Jungle   Vi       Player B ▾
  Mid      Locke    Player C ▾
  Bot      Ashe     Player D ▾
  Support  Neeko    Player E ▾
  Note [                    ]

  [Save 3 games]  [Cancel]                 Goes to: OneDrive\Team Y scrims  (step 2)
```

- Everything is filled in: the opponent chosen in Draft, today, the last patch used (else that of the champion list), the roles the app expects, the players of our latest game, and the coach's name. Our latest game, here and for the patch, goes by date, then by when the game was entered. The coach corrects what is wrong. Swapping two roles is one choice.
- **Against** also takes a name that isn't in the match data, such as an academy team.
- **Decided by** says what decided the game: the draft, the early game, a team fight or one mistake. It starts at **Not entered**, for wins and losses, and never has to be filled in ([15](15-game-story.md#b-scrims-what-decided-it)).
- A result, a patch and a note may be left out. The other team's roles can be corrected; its players aren't asked for. Any change to the draft closes the form.
- After saving, the button counts only new games: **Save game 4**. Saving a game again after undoing and changing it updates that game.
- **End scrim** asks first if that would lose something: finished games that aren't saved, or a drafted game that has no result yet. An ordinary series asks the same once one of its games is saved, for a coach who forgot the option; with nothing saved it just ends. The question says "Games 1 and 2 aren't saved as scrims.", "Game 3 has no result yet. Press We won, We lost or Next game to keep it.", or both. It offers **Save** (only for unsaved games), **End anyway** and **Cancel**. **Reset** asks the same once the last game is played, because there it ends the series. A new series can only be started after the old one has ended.

### Scrims (new screen)
```
Scrims    128 games · 71 won                                   [Add a game]
Opponent [All ▾]  Patch [16.24 ▾]  Player [Player C ▾]  Champion [Locke ▾]  Decided by [All ▾]  Kind [All ▾]
Lost 57: the draft 12 · the early game 9 · one mistake 14 · not entered 22

2026-12-29  Team X  G3  Blue  Won   Gnar  Vi  Locke  Ashe  Neeko     entered by Coach A
2026-12-29  Team X  G1  Blue  Won   …
                    Not submitted yet: the team folder can't be reached
```
The newest game is first: by date, then by when the game was entered. A row opens the whole game: each team's bans and picks, players, result, what decided it, note, who entered and changed it and when, and **Change** and **Delete**. **Change** corrects what was entered, not the draft: a wrong draft is undone on the Draft screen and saved again, or the game is deleted. **Entered by** starts with the name from Settings, and the log gets that name. Wins always show next to the number of games; games without a result don't count for wins. The line below the filters says how the lost games in the list were lost. It is left out when none of them has it entered.

**Add a game** and **Kind** come with step 5, "Not submitted yet" with step 2.

### Add a game
For five-man ranked, whose draft has another order, and for a scrim nobody drafted in the app: date, patch, side, result, and five rows of role, our player, our champion and their champion. Our five champions are needed; theirs and the bans may be left out. Five-man ranked games ask for no opponent, and never for the names of the other players. They count as scrims everywhere in the app; the **Kind** filter tells them apart.

### Suggestions
```
2 Locke    No official match yet. Player C picked it in 8 of 25 scrims, won 5
4 Azir     Player C picked it in 7 of 40 games, won 3 · 4 of 25 scrims, won 3
```
The scrim part is a link to the Scrims screen, filtered to that player and champion. Our players' panel shows both counts too, never one sum.

### Settings
Only **Your name** is built.

- **Team folder**, typed or pasted like the other two. Under it: how many games it holds, and what couldn't be read. Without one, scrims stay on this computer.
- **Scrims of** [Team Y ▾]: the team these scrims belong to. It is set by the first save, or asked for when a folder is chosen on a computer that has never saved one.
- **Your name**, asked for at the first save.
- **Count scrims in suggestions**, on by default.
- **Do scrims help?** See [The check](#the-check).

## How a game is kept
- **One text file per game**, named `<date>-<id>.scrim.json`, in `scrims/` next to the settings until there is a team folder (step 2). A correction keeps the file's name, also when it changes the date. Two people saving at the same time never touch the same file.
- The id comes from the block and the game number, so saving a game twice can't make two games.
- **A file holds only what the team entered:** kind, block and game number, date, patch, our and their name, side, who drafted first, the bans and picks in order (or, from "Add a game", without), role and player per champion, result, what decided it (only if entered), note, and a log of who entered or changed it and when. It has a format number: 2 with what decided the game, else 1. So an older version of the app names a file with it as newer, instead of losing it at the next correction.
- **`kind` comes with step 5.** Files that have it get format number 3, for the same reason. A file without a `kind` is a scrim.
- **No match data in it**, not even GRID's ids. Team and player names are suggested from the match data, and the coach confirms or types them. The files are shared, and the data licence (3a) forbids passing on any part of the data. This way they also stay the team's after the licence ends.
- **Never lost** (step 2): a game is first written to the app's own folder, then moved to the team folder. If that fails it shows "Not submitted yet" and is tried again at the next start and whenever the screen opens. A change waits in the same way. Choosing a team folder for the first time says how many games will be submitted, and asks.
- **Works offline** (step 2): the app keeps a copy of the games it last read. If the folder can't be reached, it uses that copy and says from when it is.
- **Delete** asks first and moves the file to `deleted/` in the folder of the games, where it can be taken back by hand. If a file of that name is there already, the new one is numbered (`….2.scrim.json`), so none is written over. With a team folder (step 2), deleting needs it to be reachable. A game deleted on the Scrims screen still counts as saved in the series on the Draft screen, so the next save doesn't bring it back.
- The folder is read each time it is needed: for the save form, to save, and on the Scrims screen. Every `.json` file with `.scrim` in its name is read, because sync programs mark their copies before `.json`. If two files hold the same game, the one changed last counts and both stay. A correction goes into that file; **Delete** moves them all.
- A file that can't be read, or is from a newer version, is named on the Scrims screen, and from step 2 in Settings too. It isn't counted as a game, and it is never changed, moved, written over or deleted.
- **Not in git:** scrim files and their copies are in `.gitignore`, and the check scripts and CI refuse them. From step 2, Settings refuses a team folder inside a git checkout.

## What scrims change in the suggestions

| | Scrims count? | Why |
|---|---|---|
| Our picks: what our player tends to pick | Yes | This is what they practise |
| Our likely picks in the next games | Yes | The same |
| Which roles a champion plays, and what everybody picks, **before its first official pick** | Yes, for our picks | Nothing else is known |
| Our bans | No | They follow what the opponent plays officially |
| The opponent's likely picks and bans | No | They haven't seen our scrims |
| The chance to win the series | No | It is measured on official results |
| What pros pick in general, and good pairs and matchups | No | Many scrims of two teams would drown the other matches |

A scrim partner's picks are kept and can be looked up, but move nothing except the roles of a new champion.

**How they count.** Per player, the latest 40 scrims next to the latest 40 official games, so that many scrims don't push official games out. One scrim weighs as much as one official game of the same day, and both halve every 28 days, as today. The weights of the reasons stay as trained.

**Who is who.** Scrims count only while the team they belong to (Settings, **Scrims of**) is "We are" in Draft. If the latest scrim is newer than our latest official game, its five are the line-up for our picks. What the opponent is likely to ban keeps following our official line-up and games. A player's official games are found by their in-game name, first in our last line-up, then among all players. This is an exception to "never join on names": people type names, and ids can't go into the files. No match, or more than one, means that only the scrims count. The panel shows both numbers, so a wrong match is visible.

**A champion nobody has picked officially.** Today it can't be suggested for a role, and knowing our player's habit alone doesn't change that. Tested with invented scrims on 600 cases from real drafts of May and June 2026 (a pick turn and a role still open), for a champion no pro had picked yet (Locke):

| Our player picked it in | In the role's top five, player's habit only | With our rate standing in for everybody's | In the top five of any role |
|---|---|---|---|
| 2 of 25 scrims | 0% | 6% | 1% |
| 5 of 25 | 0% | 66% | 12% |
| 8 of 25 | 0% | 79% | 33% |
| 12 of 25 | 0% | 90% | 57% |

So for our picks, our own rate stands in for what everybody does. The same goes for its roles: one scrim pick in a role, by either team, is enough to list it there. Both fade out as official games arrive: our scrims count like 20 official games in which the champion could have been picked, counted from its first official pick or ban. The 20 is a starting value; the tests must show that a champion doesn't drop out of the list after its first official pick.

This shows that the champion **appears** when we practise it. It doesn't show that picking it wins.

## New champions reach the app
Today the champion list is built in, so a new champion can't even be drafted until someone rebuilds the app. At the start, the app asks Riot's Data Dragon for the latest list, as it already does for icons, keeps it in the cache and uses it. Without internet it uses the last one, else the built-in one. A list that lacks a champion the built-in one has is ignored. Open [pull request 1](https://github.com/Danixjg/Draft-League/pull/1) warns about an old list; that warning stays for when this fails.

## The check
For each official match of ours since our first scrim, replay our picks twice (scrims don't change our bans): with and without the scrims from before that day. Settings shows both counts of real picks in the top five, with the number of matches: "With scrims 61 of 100, without 58 of 100 (20 games)". Below 20 games it says that it is too early to tell. No verdict: 100 picks can't settle a difference of a few points.

It needs official matches that are newer than the first scrim, so it stays empty until those are in the match data.

## Before real scrims are used
The data licence (3e) forbids combining the data with other data "in order to identify, profile or contact any individual". Counting a player's scrims next to their official games could be read as that. Building and showing it with invented games isn't affected. Before a real team's scrims are counted together with GRID's data, ask the organisers:

> 1. May our project count a team's own scrims next to the match data, to suggest champions for its own players?
> 2. May our project also use pro match results from Oracle's Elixir?

If the answer to 1 is no, a player's scrims replace their official games instead of being added to them, once there are any. That is one switch in the scoring, not a new design.

**The demo** uses invented matches and invented scrims, like the web version's tests, never invented scrims of a real team.

## Limits to say out loud
- 12 wins in 20 scrims fit a true win rate from 39% to 78%.
- Teams play many more scrims than matches, and try things there. If the check shows that scrims mislead, their weight has to go down.
- Scrims say nothing about what an opponent will do with a new champion. That is what Oracle's Elixir is for.
- Anyone who can open the team folder can read the scrims. The app adds no lock of its own.

## Left to the builder
Where the code lives (suggested: a small `scrims` crate for the game, its text and its checks; files in `app`; screens in `views`; counting in `draft-engine`), field names, layout details, and when exactly a new champion list is swapped in. `core-model` needs no change: a scrim isn't a `GameRecord`, because it can lack a draft order. The web version doesn't answer the scrim commands (its test lists them as desktop only) and hides the option, the button and the screen. No new dependency is expected.

## Tests (write first)
- **Files:** a saved game reads back the same; saving twice gives one file; an unreachable folder loses nothing and submits later; a broken or newer file is named and left alone; two copies of a game count once; no GRID id is ever written.
- **Series:** a scrim block goes on after 2–0; saved drafts from before this version still open.
- **Form:** two picks can't share a role; an unknown opponent is accepted; ranked bans may repeat across teams.
- **Scoring:** a champion our player practises rises in our picks; the opponent's lists, our bans and the series chance are identical with and without scrims; 40 scrims don't remove official games; nothing changes with the switch off or another team as "We are".
- **New champion:** listed for its role with 8 of 25 scrims, not with none, and no sudden drop after its first official pick.
- **Reasons:** every pick that scrims moved has a line with its counts.
- **Champion list:** a new list adds its champion to Draft; a failed or shrunken download changes nothing.

## Order of work
One pull request each, usable on its own. They build on pull request 1, which changes the same files.
1. **Record and trace** on one computer: the scrim option, the save form, the Scrims screen.
2. **Submit:** the team folder. Files then come from others, and may be slow or locked, so this step has to settle:
   - Check a game's ids before a path is made from one. A file may hold any text there, and a new file's name is made of the date and the id.
   - Don't hold the draft while writing. Saving keeps it locked until every file is written.
   - A game whose file can't be read at that moment isn't "no longer there", which opening, changing and deleting now say.
   - Don't start a new log for a game whose file couldn't be read. Saving it again from Draft would lose who entered and changed it.
   - A first save made while the match data isn't loaded, before a team was ever chosen under "We are", calls us "Our team", and **Change** can't correct that. **Scrims of** settles it.
   - A failed write leaves a `.scrim.json.tmp` file, which `.gitignore` and the check scripts don't catch.
3. **New champions** without a rebuild.
4. **Learn:** scrims in our picks, with reasons and the switch.
5. **Add a game** by hand, with five-man ranked.
6. **The check** in Settings.
