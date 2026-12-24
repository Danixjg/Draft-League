# Demo script

About 4½ minutes, on the Windows machine.

## Before
1. Run `cargo setup` once. The first start reads every match, so do it before the demo; later starts are immediate.
2. **Settings:** the draft model is *Loaded* with its results, and no banner shows.
3. **Draft:** press **End series**, then start a best of 5, so nothing is left from the last run.

## 1. Who are we playing? (1 min)
1. **Scout**, choose the opponent. Show the record, most picked, most banned, and what others ban against them.
2. Show **First objectives**: how often they take the first dragon, and when.
3. Filter to the latest event. Then click **Prepare against**.

## 2. Game 1 (1 min)
1. Draft opens with that team. Point at each player's champions and "N of M left".
2. Go along the top ban: how likely, taken in how many of the last 100 games, how often it wins, and a dot for each game their player had on it. Hover for the sentence.
3. Ban and pick a few turns by clicking suggestions. On their turn the list says "Likely bans for …".
4. On a pick, choose a **role**: the list narrows to it.

## 3. Game 2, where Fearless bites (1.5 min)
1. Finish the draft and click **We won**. All ten picks lock for both teams.
2. They lost, so the bar says they choose a side or the draft order. Set both at the top; nothing else changes.
3. Their locked champions grey out with the reason, and the counts drop.
4. The top bans change, because a ban on a locked champion would be wasted.
5. Close the app and open it again: the series is still there.

## 4. Can you trust it? (1 min)
1. **Replay** opens on Cloud9's latest series. Press **Play**: each turn shows the five suggestions of that day and marks what the team really took. In game 1 against LYON, nine of the ten picks were in the five.
2. Go to game 3 and show the misses too. The line says how far off they were.

**Settings** shows how often the real ban or pick was in the top 5, on series the model never learned from, next to two lists anyone could make: what is popular, and what the players play most.

What the screens show is derived from GRID data: a video of the app is fine, files and extracts are not.

## If something goes wrong

| Symptom | Fix |
|---|---|
| Banner: the draft model can't be used | Run `cargo setup`. Check the cache path in Settings. |
| Scout: "No GRID data folder" | Set the data path in Settings to the `stl-hackathon-2026-grid-starter` clone. |
| Initials instead of icons | Wait for the download, or use Settings → Champion data. |
