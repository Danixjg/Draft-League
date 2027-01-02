<!-- Scout: one team's most-picked and most-banned champions, what opponents ban
     against them, how its drafts change through a series, and when it takes which objective
     first. Filters: event and date range. -->
<script lang="ts">
  import { onDestroy } from 'svelte'
  import Icon from '../lib/Icon.svelte'
  import Meter from '../lib/Meter.svelte'
  import Score from '../lib/Score.svelte'
  import Wins from '../lib/Wins.svelte'
  import { commands, events, type ChampionCount, type ScoutIndex, type ScoutView, type ShareView, type TeamOption } from '../lib/bindings'
  import { nav } from '../lib/nav.svelte'
  import { scoutFilter, statusText } from '../lib/scout'

  let index = $state<ScoutIndex | null>(null)
  let team = $state('')
  let event = $state('')
  let from = $state('')
  let to = $state('')
  let view = $state<ScoutView | null>(null)
  let error = $state<string | null>(null)

  const SHARES = [
    { key: 'favourites', label: 'Favourites', help: "Picks from the player's five most picked champions" },
    { key: 'new', label: 'First-time picks', help: "Picks that weren't in the player's latest 40 games" },
    { key: 'repeated_bans', label: 'Repeated bans', help: 'Bans of the game before that came again, of those still open' },
  ] as const
  const LISTS = [
    { key: 'most_picked', label: 'Most picked' },
    { key: 'most_banned', label: 'Most banned' },
  ] as const

  function loadIndex() {
    commands
      .scoutIndex()
      .then((i) => {
        index = i
        team ||= i.open_on ?? ''
      })
      .catch((e) => (error = String(e)))
  }
  loadIndex()
  const unlisten = events.gamesReady.listen(loadIndex)
  onDestroy(() => void unlisten.then((f) => f()))

  function prepare({ id, name }: TeamOption) {
    commands
      .draftSetOpponent({ id, name })
      .then(() => nav.go('draft'))
      .catch((e) => (error = String(e)))
  }

  /** The longest bar of the three lists, so that they can be compared. */
  const most = $derived(
    view ? Math.max(1, ...[view.most_picked, view.most_banned, view.banned_against].flat().map((c) => c.count)) : 1,
  )
  /** The end of the objectives' timeline, a round number of minutes. */
  const longest = $derived(5 * Math.ceil(Math.max(1, ...(view?.objectives ?? []).map((o) => o.median_seconds)) / 300))

  $effect(() => {
    if (!team || index?.status.state !== 'Ready') return
    commands
      .scoutTeam(team, scoutFilter(event, from, to))
      .then((v) => {
        view = v
        error = null
      })
      .catch((e) => (error = String(e)))
  })
</script>

<!-- A share of a team's picks or bans, with a line where the average team stands. -->
{#snippet shareOf(share: ShareView)}
  <span class="share" title={share.text}>
    <span class="sr">{share.text}.</span>
    <span aria-hidden="true">
      <Wins won={share.count} games={share.of} />
      <span class="against"><Meter percent={share.percent} /><i class="average" style="left: {share.average}%"></i></span>
    </span>
  </span>
{/snippet}

{#snippet column(title: string, rows: ChampionCount[], showWins: boolean)}
  <div class="panel">
    <h2>{title}</h2>
    {#if rows.length}
      <div class="count head" class:wins={showWins} aria-hidden="true">
        <span class="champ"></span><span>Games</span>{#if showWins}<span>Won</span>{/if}
      </div>
    {/if}
    <ol>
      {#each rows as c (c.champion)}
        <li title={c.text}>
          <span class="sr">{c.text}.</span>
          <span class="count" class:wins={showWins} aria-hidden="true">
            <span class="champ"><Icon name={c.champion} size={28} /><span class="name">{c.name}</span></span>
            <span class="bar"><b>{c.count}</b><Meter percent={(100 * c.count) / most} /></span>
            {#if showWins && c.known_results}<Wins won={c.wins} games={c.known_results} />{/if}
          </span>
        </li>
      {:else}
        <li class="muted">None in these games.</li>
      {/each}
    </ol>
  </div>
{/snippet}

<section class="scout">
  <div class="topbar">
    <h1>Scout</h1>
    {#if index}
      <label>
        Team
        <select bind:value={team} disabled={!index.teams.length}>
          {#each index.teams as t (t.id)}<option value={t.id}>{t.name} ({t.games})</option>{/each}
        </select>
      </label>
      <label>
        Event
        <select bind:value={event}>
          <option value="">All events</option>
          {#each index.events as e (e)}<option value={e}>{e}</option>{/each}
        </select>
      </label>
      <label>From <input type="date" bind:value={from} /></label>
      <label>To <input type="date" bind:value={to} /></label>
      <span class="muted small">{statusText(index.status)}</span>
    {/if}
  </div>

  {#if error}<p class="error">{error}</p>{/if}
  {#if index?.status.state === 'NoData'}
    <p>No GRID data folder is set. <button class="link" onclick={() => nav.go('settings')}>Open Settings</button></p>
  {/if}

  {#if view}
    <div class="summary">
      <strong>{view.team.name}</strong>
      <Score label="Won" score={{ hits: view.wins, total: view.known_results }} />
      <Score label="On blue side" score={{ hits: view.blue_games, total: view.games }} />
      <Score label="Drafted first" score={{ hits: view.first_games, total: view.games }} />
      {#if view.team.id !== index?.us}
        <button class="action" onclick={() => view && prepare(view.team)}>Prepare against {view.team.name}</button>
      {/if}
    </div>
    <div class="columns">
      {@render column('Most picked', view.most_picked, true)}
      {@render column('Most banned', view.most_banned, false)}
      {@render column('Banned against them', view.banned_against, false)}
    </div>
    <div class="lower">
      <div class="panel">
        <div class="heading">
          <h2>Through a series</h2>
          <span class="legend muted small"><i class="average"></i> average of all teams</span>
        </div>
        {#if view.stages.length}
          <table class="stages">
            <thead>
              <tr><td></td>{#each view.stages as s (s.name)}<th scope="col">{s.name} <small>{s.games} games</small></th>{/each}</tr>
            </thead>
            <tbody>
              <tr><th scope="row">Won</th>{#each view.stages as s (s.name)}<td>{#if s.known_results}<Wins won={s.wins} games={s.known_results} />{:else}–{/if}</td>{/each}</tr>
              {#each SHARES as row (row.key)}
                <tr>
                  <th scope="row" title={row.help}>{row.label}</th>
                  {#each view.stages as s (s.name)}{@const share = s[row.key]}<td>{#if share}{@render shareOf(share)}{:else}–{/if}</td>{/each}
                </tr>
              {/each}
              {#each LISTS as row (row.key)}
                <tr>
                  <th scope="row">{row.label}</th>
                  {#each view.stages as s (s.name)}
                    <td>
                      <span class="champions">
                        {#each s[row.key] as c (c.champion)}
                          <span class="champion" title={c.text}><span class="sr">{c.text}.</span><span aria-hidden="true"><Icon name={c.champion} size={26} /> <b>{c.count}</b></span></span>
                        {/each}
                      </span>
                    </td>
                  {/each}
                </tr>
              {/each}
            </tbody>
          </table>
        {:else}
          <p class="muted">None in these games.</p>
        {/if}
      </div>
      <div class="panel">
        <h2>First objectives</h2>
        {#if view.objectives.length}
          <div class="objective head" aria-hidden="true">
            <span></span><span>They took it first</span><span class="scale"><span>0 min</span><span>Usual time</span><span>{longest} min</span></span>
          </div>
          <ul>
            {#each view.objectives as o (o.objective)}
              <li title={o.text}>
                <span class="sr">{o.text}.</span>
                <span class="objective" aria-hidden="true">
                  <span>{o.objective}</span>
                  <span class="first"><b>{o.taken_first}%</b> <small>of {o.sample}</small><Meter percent={o.taken_first} /></span>
                  <span class="time" style="--at: {o.median_seconds / (60 * longest)}"><i></i><b>{o.median}</b></span>
                </span>
              </li>
            {/each}
          </ul>
        {:else}
          <p class="muted">None in these games.</p>
        {/if}
      </div>
    </div>
  {:else if index?.status.state === 'Ready' && team}
    <p class="muted">No games for this team with these filters.</p>
  {/if}
</section>

<style>
  .scout { display: flex; flex-direction: column; gap: 14px; }
  .topbar { display: flex; align-items: center; gap: 16px; flex-wrap: wrap; }
  label { display: flex; align-items: center; gap: 6px; color: var(--muted); font-size: 13px; }
  .summary { display: flex; align-items: center; gap: 12px 32px; flex-wrap: wrap; }
  .summary > strong { font-size: 18px; }
  .columns { display: grid; grid-template-columns: repeat(3, 1fr); gap: 18px; }
  h2 { margin-bottom: 8px; }
  .lower { display: grid; grid-template-columns: minmax(0, 1.1fr) minmax(0, 1fr); gap: 18px; }
  .heading { display: flex; align-items: baseline; justify-content: space-between; gap: 12px; }
  .stages { width: 100%; border-collapse: collapse; table-layout: fixed; }
  .stages :is(th, td) { padding: 5px 14px 5px 0; text-align: left; vertical-align: middle; font-weight: 400; }
  .stages thead th { font-weight: 600; }
  .stages :is(tbody th, thead td) { width: 112px; color: var(--muted); font-size: 13px; }
  .share { display: block; max-width: 170px; }
  .against { position: relative; display: block; margin-top: 3px; }
  .average { width: 2px; height: 12px; background: var(--text); }
  .against .average { position: absolute; top: -3px; margin-left: -1px; }
  .legend .average { display: inline-block; vertical-align: -2px; margin-right: 4px; }
  .champions { display: flex; flex-wrap: wrap; gap: 4px 12px; }
  .champion > span:last-child { display: flex; align-items: center; gap: 4px; }
  ol, ul { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 6px; }
  li { position: relative; }
  .count { display: grid; grid-template-columns: minmax(0, 1.2fr) minmax(0, 1fr); align-items: center; column-gap: 14px; }
  .count.wins { grid-template-columns: minmax(0, 1.4fr) minmax(0, 1fr) 62px; }
  .head { margin-bottom: 4px; font-size: 11px; color: var(--muted); }
  .champ { display: flex; align-items: center; gap: 8px; min-width: 0; }
  .name { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .bar { display: grid; grid-template-columns: 22px 1fr; align-items: center; gap: 6px; }
  .objective { display: grid; grid-template-columns: 96px minmax(130px, 220px) minmax(180px, 1fr); align-items: center; column-gap: 28px; }
  .objective.head { align-items: end; }
  .first :global(.meter) { margin-top: 3px; }
  .scale { display: flex; justify-content: space-between; margin-right: 50px; }
  /* A line from the start of the game to when the objective usually falls. The end of the
     timeline leaves room for the time beside it. */
  .time { display: flex; align-items: center; gap: 6px; }
  .time i { position: relative; width: calc(var(--at) * (100% - 50px)); height: 2px; background: var(--frame-strong); }
  .time i::after { content: ''; position: absolute; right: 0; top: -4px; width: 10px; height: 10px; border-radius: 50%; background: var(--gold-bright); }
  .time b { font-size: 13px; }
  b { font-size: 14px; font-weight: 600; font-variant-numeric: tabular-nums; }
  small { font-size: 11px; color: var(--muted); font-variant-numeric: tabular-nums; }
  .small { font-size: 12px; }
  .link { background: none; border: none; padding: 0; color: var(--gold-bright); text-decoration: underline; cursor: pointer; }
  .error { color: var(--red-side); }
  @media (max-width: 1300px) {
    .lower { grid-template-columns: 1fr; }
  }
  @media (max-width: 1000px) {
    .columns { grid-template-columns: 1fr; }
    .stages :is(tbody th, thead td) { width: 78px; }
    .stages :is(th, td) { padding-right: 8px; }
    label { min-width: 0; }
    select { min-width: 0; max-width: 100%; }
    .objective { grid-template-columns: 78px minmax(80px, 1fr) minmax(96px, 1.4fr); column-gap: 12px; }
  }
</style>
