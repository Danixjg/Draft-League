<!-- Replay: a series that was played, turn by turn. The list is what the app would have
     shown that day; the real choice is marked in it (specs/13-replay.md). -->
<script lang="ts">
  import { onDestroy, untrack } from 'svelte'
  import GameStory from '../lib/GameStory.svelte'
  import Icon from '../lib/Icon.svelte'
  import Score from '../lib/Score.svelte'
  import { commands, events, type Replay, type ReplayIndex, type Side } from '../lib/bindings'
  import { nav } from '../lib/nav.svelte'
  import { choiceLine, mark, optionLabel, seriesOf, step, type Position } from '../lib/replay'
  import { resultClass } from '../lib/result'
  import { statusText } from '../lib/scout'
  import Chance from './draft/Chance.svelte'
  import Locked from './draft/Locked.svelte'
  import Players from './draft/Players.svelte'
  import Suggestions from './draft/Suggestions.svelte'
  import TeamColumn from './draft/TeamColumn.svelte'

  const SECONDS_A_TURN = 2.5

  let index = $state<ReplayIndex | null>(null)
  let team = $state('')
  let series = $state('')
  let replay = $state.raw<Replay | null>(null)
  let at = $state<Position>({ game: 0, turn: 0 })
  let playing = $state(false)
  let error = $state<string | null>(null)

  const options = $derived(index ? seriesOf(index.series, team) : [])
  const game = $derived(replay?.games[at.game])
  const now = $derived(game?.turns[at.turn])
  const names = $derived({ us: replay?.us.name ?? '', them: replay?.them.name ?? '' })
  // Who is blue changes from game to game.
  const nameOf = (side: Side) => (now?.view.our_side === side ? names.us : names.them)

  function loadIndex() {
    commands
      .replayIndex()
      .then((i) => {
        index = i
        if (!team) choose(i.team ?? '')
      })
      .catch((e) => (error = String(e)))
  }
  loadIndex()
  const unlisten = events.gamesReady.listen(loadIndex)
  onDestroy(() => void unlisten.then((f) => f()))

  function choose(id: string) {
    team = id
    series = options[0]?.id ?? ''
    void load()
  }

  async function load() {
    const wanted = series
    playing = false
    if (!wanted) return void (replay = null)
    try {
      const next = await commands.replaySeries(wanted, team)
      // Another one may have been chosen meanwhile.
      if (wanted !== series) return
      at = { game: 0, turn: 0 }
      replay = next
      error = null
    } catch (e) {
      error = String(e)
      replay = null
    }
  }

  function go(by: 1 | -1) {
    const next = replay && step(replay.games, at, by)
    if (next) at = next
    else playing = false
  }

  // How the game went takes longer to read than a turn; after the last one nothing follows.
  const wait = $derived(now && !now.choice && replay && step(replay.games, at, 1) ? 4 * SECONDS_A_TURN : SECONDS_A_TURN)

  $effect(() => {
    if (!playing) return
    const timer = setInterval(() => untrack(() => go(1)), wait * 1000)
    return () => clearInterval(timer)
  })

  function onkeydown(e: KeyboardEvent) {
    // The arrows of a list or a text field are its own.
    if (e.target instanceof HTMLSelectElement || e.target instanceof HTMLInputElement) return
    if (e.key !== 'ArrowRight' && e.key !== 'ArrowLeft') return
    playing = false
    go(e.key === 'ArrowRight' ? 1 : -1)
  }

  const MARKS = {
    five: { sign: '✓', text: 'in our five' },
    role: { sign: '○', text: 'in our five for its role' },
    neither: { sign: '–', text: 'in neither' },
    none: { sign: '', text: 'lost ban' },
  }
  const result = (won: boolean | null) => (won === null ? 'no result' : won ? 'won' : 'lost')
</script>

<svelte:window {onkeydown} />

<section class="replay">
  <div class="topbar">
    <h1>Replay</h1>
    {#if index}
      <label>
        Team
        <select value={team} disabled={!index.teams.length} onchange={(e) => choose(e.currentTarget.value)}>
          {#each index.teams as t (t.id)}<option value={t.id}>{t.name}</option>{/each}
        </select>
      </label>
      <label>
        Series
        <select bind:value={series} disabled={!options.length} onchange={load}>
          {#each options as s (s.id)}<option value={s.id}>{optionLabel(s, team)}</option>{/each}
        </select>
      </label>
      {#if index.status.state !== 'Ready'}<span class="muted small">{statusText(index.status)}</span>{/if}
    {/if}
  </div>

  {#if error}<p class="error">{error}</p>{/if}
  {#if index?.status.state === 'NoData'}
    <p>No GRID data folder is set. <button class="link" onclick={() => nav.go('settings')}>Open Settings</button></p>
  {/if}

  {#if replay && game && now}
    <div class="scores">
      <p class="muted">Our five suggestions as they were on {replay.date}, after {replay.known_games.toLocaleString('en')} games. How often was the real choice among them?</p>
      <Score label="Picks" score={replay.picks} />
      <Score label="Picks, role known" score={replay.picks_in_role} />
      <Score label="Bans" score={replay.bans} />
    </div>

    <div class="panel player">
      <div class="controls">
        {#each replay.games as g, i (g.number)}
          <button class="chip" aria-pressed={i === at.game} onclick={() => ((playing = false), (at = { game: i, turn: 0 }))}>Game {g.number} · <span class={resultClass(g.won)}>{result(g.won)}</span></button>
        {/each}
        <span class="spacer"></span>
        <span class="muted small">Or use the arrow keys</span>
        <button onclick={() => ((playing = false), go(-1))} disabled={!step(replay.games, at, -1)}>Back</button>
        <button class="play" onclick={() => (playing = !playing)} disabled={!step(replay.games, at, 1)}>{playing ? 'Pause' : 'Play'}</button>
        <button onclick={() => ((playing = false), go(1))} disabled={!step(replay.games, at, 1)}>Next</button>
      </div>
      <div class="timeline">
        <ol class="turns" aria-label="Turns of game {game.number}">
          {#each game.turns as t, i (i)}
            {#if t.choice}
              {@const how = MARKS[mark(t.choice)]}
              {@const ban = t.view.turn?.kind === 'Ban'}
              <li>
                <button
                  class="turn {t.view.turn?.side.toLowerCase()}"
                  aria-current={i === at.turn ? 'step' : undefined}
                  aria-label="{t.view.turn?.text}: {t.choice.name}, {how.text}"
                  onclick={() => ((playing = false), (at = { game: at.game, turn: i }))}
                >
                  {#if t.choice.champion}
                    <Icon name={t.choice.champion} size={32} side={ban ? null : t.view.turn?.side} banned={ban} />
                  {:else}
                    <span class="lost"></span>
                  {/if}
                  <span class="mark" class:five={mark(t.choice) === 'five'} aria-hidden="true">{how.sign || '·'}</span>
                </button>
              </li>
            {:else}
              <li>
                <button
                  class="turn went"
                  aria-current={i === at.turn ? 'step' : undefined}
                  onclick={() => ((playing = false), (at = { game: at.game, turn: i }))}
                >How it went</button>
              </li>
            {/if}
          {/each}
        </ol>
        <p class="legend muted small"><span>✓ {MARKS.five.text}</span> <span>○ {MARKS.role.text}</span> <span>– {MARKS.neither.text}</span></p>
      </div>
    </div>

    {#if now.view.series?.chance}
      <Chance chance={now.view.series.chance} us={names.us} them={names.them} />
    {/if}

    <p class="choice {now.view.turn?.side.toLowerCase() ?? ''}" aria-live="polite">
      {#if now.choice && now.view.turn}
        <strong>{now.view.turn.text}</strong>
        {#if now.choice.champion}<Icon name={now.choice.champion} size={32} side={now.view.turn.side} />{/if}
        {choiceLine(now.choice, now.view.turn.kind, names)}
      {:else}
        <strong>Draft complete</strong>
        {game.won === null ? 'The result is not in the data.' : `${game.won ? names.us : names.them} won this game.`}
      {/if}
    </p>

    {#if !now.choice}<GameStory story={game.story} name={nameOf} />{/if}

    <div class="board">
      <TeamColumn team={now.view.blue} name={nameOf('Blue')} />
      <div class="center">
        {#if now.choice}
          <Suggestions view={now.view} chosen={now.choice.champion} />
        {:else}
          <div class="panel">
            <h2>In game {game.number}</h2>
            <div class="scores">
              <Score label="Picks" score={game.picks} />
              <Score label="Picks, role known" score={game.picks_in_role} />
              <Score label="Bans" score={game.bans} />
            </div>
          </div>
        {/if}
        {#if now.view.series?.locked.length}
          <div class="panel"><h2>Locked by Fearless</h2><Locked series={now.view.series} /></div>
        {/if}
      </div>
      <TeamColumn team={now.view.red} name={nameOf('Red')} />
    </div>
    {#if now.view.opponent?.players.length}
      <div class="panel"><h2>What {names.them} had been playing</h2><Players team={now.view.opponent} /></div>
    {/if}
  {:else if index?.status.state === 'Ready' && !options.length}
    <p class="muted">No series of this team can be replayed.</p>
  {/if}
</section>

<style>
  .replay { display: flex; flex-direction: column; gap: 12px; }
  .topbar, .controls { display: flex; align-items: center; gap: 12px; flex-wrap: wrap; }
  label { display: flex; align-items: center; gap: 6px; color: var(--muted); font-size: 13px; min-width: 0; }
  select { min-width: 0; max-width: 100%; }
  .scores { display: flex; flex-wrap: wrap; align-items: center; gap: 10px 32px; }
  .scores p { margin: 0; max-width: 400px; font-size: 13px; line-height: 1.4; }
  .player { display: flex; flex-direction: column; gap: 8px; }
  .spacer { flex: 1; }
  .play { min-width: 76px; }
  .turns { list-style: none; margin: 0; padding: 0; display: flex; flex-wrap: wrap; gap: 2px; }
  .turn {
    display: flex; flex-direction: column; align-items: center; gap: 2px; padding: 4px 8px 2px;
    background: none; border: 1px solid transparent; border-top: 2px solid var(--blue-side);
  }
  .turn.red { border-top-color: var(--red-side); }
  /* Not a turn, so no side's colour; as tall as the turns beside it. */
  .went { height: 100%; justify-content: center; margin-left: 6px; border-color: var(--frame-strong); font-size: 12px; }
  .turn[aria-current] { background: var(--panel-2); border-color: var(--gold); }
  .mark { font-size: 13px; line-height: 16px; color: var(--muted); }
  .mark.five { color: var(--gold-bright); font-weight: 700; }
  .lost { width: 32px; height: 32px; box-sizing: border-box; border: 1px solid var(--frame-strong); border-radius: 50%; }
  .timeline { display: flex; align-items: center; justify-content: space-between; gap: 8px 24px; flex-wrap: wrap; }
  .legend, .choice { margin: 0; }
  .legend { display: flex; flex-wrap: wrap; gap: 0 14px; }
  .choice { display: flex; align-items: center; gap: 10px; min-height: 32px; font-size: 15px; }
  .choice.blue strong { color: var(--blue-side); }
  .choice.red strong { color: var(--red-side); }
  .board { display: flex; gap: 18px; align-items: flex-start; }
  .center { flex: 1; display: flex; flex-direction: column; gap: 12px; min-width: 0; }
  h2 { margin-bottom: 10px; }
  .small { font-size: 12px; }
  .error { color: var(--red-side); }
  .link { background: none; border: none; padding: 0; color: var(--gold-bright); text-decoration: underline; cursor: pointer; }
  @media (max-width: 1000px) {
    .board { flex-wrap: wrap; }
    .center { order: -1; flex-basis: 100%; }
  }
</style>
