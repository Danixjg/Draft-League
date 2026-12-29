<!-- Draft: two team columns and suggestions with evidence, for one draft or a best-of
     series with Fearless locks, against a chosen opponent. -->
<script lang="ts">
  import { onDestroy } from 'svelte'
  import { commands, events, type DraftView, type ScoutIndex, type Side } from '../lib/bindings'
  import { takenChampions } from '../lib/draft'
  import { iconStore } from '../lib/iconStore.svelte'
  import { statusText } from '../lib/scout'
  import ChampionGrid from './draft/ChampionGrid.svelte'
  import DataNotice from './draft/DataNotice.svelte'
  import SeriesBar from './draft/SeriesBar.svelte'
  import Suggestions from './draft/Suggestions.svelte'
  import TeamBar from './draft/TeamBar.svelte'
  import TeamColumn from './draft/TeamColumn.svelte'
  import TeamSelect from './draft/TeamSelect.svelte'

  const icons = iconStore()
  void icons.load()

  let view = $state<DraftView | null>(null)
  let error = $state<string | null>(null)

  async function run(p: Promise<DraftView>) {
    try {
      view = await p
      error = null
    } catch (e) {
      error = String(e)
    }
  }
  run(commands.draftSuggest(null))

  // The teams to prepare against, and their habits, arrive with the match data.
  let scout = $state<ScoutIndex | null>(null)
  function loadTeams() {
    commands
      .scoutIndex()
      .then((i) => (scout = i))
      .catch((e) => (error = String(e)))
  }
  loadTeams()
  const unlisten = events.gamesReady.listen(() => {
    loadTeams()
    run(commands.draftSuggest(view?.suggestion_role ?? null))
  })
  onDestroy(() => void unlisten.then((f) => f()))

  // How often forecasts for later games were right, shown beside them.
  let hits = $state<number[]>([])
  commands
    .modelStatus()
    .then((m) => (hits = m.results?.next_games ?? []))
    .catch((e) => (error = String(e)))

  const taken = $derived(view ? takenChampions(view.blue, view.red, view.series) : new Set<string>())
  const add = (champion: string) => run(commands.draftApply(champion))
  const arrange = (side: Side, first: boolean) => run(commands.draftArrange(side, first))
  /** A decided series shows its last game as it was played. */
  const fixed = $derived(view?.series?.over ?? false)
</script>

<section class="draft">
  <div class="topbar">
    <h1>Draft</h1>
    {#if view}
      <label>
        We are
        <TeamSelect
          team={view.us?.team ?? null}
          teams={scout?.teams ?? []}
          not={view.opponent?.team.id}
          onchoose={(team) => team && run(commands.draftSetUs(team))}
        />
      </label>
      <label>
        on
        <select value={view.our_side} disabled={fixed} onchange={(e) => arrange(e.currentTarget.value as Side, view!.we_draft_first)}>
          <option value="Blue">Blue side</option>
          <option value="Red">Red side</option>
        </select>
      </label>
      <label>
        and draft
        <select value={view.we_draft_first ? 'first' : 'second'} disabled={fixed} onchange={(e) => arrange(view!.our_side, e.currentTarget.value === 'first')}>
          <option value="first">First</option>
          <option value="second">Second</option>
        </select>
      </label>
      <span class="spacer"></span>
      <button onclick={() => run(commands.draftUndo())} disabled={!view.can_undo}>Undo</button>
      <button onclick={() => run(commands.draftReset())} disabled={!view.can_undo}>Reset</button>
    {/if}
  </div>

  {#if error}<p class="error">{error}</p>{/if}

  {#if view}
    <SeriesBar
      series={view.series}
      us={view.us?.team.name}
      them={view.opponent?.team.name}
      onstart={(bestOf, scrim) => run(commands.draftSeriesStart(bestOf, scrim))}
      onnext={(weWon) => run(commands.draftSeriesNext(weWon))}
      onend={() => run(commands.draftSeriesEnd())}
    />
    <TeamBar
      us={view.us}
      opponent={view.opponent}
      teams={scout?.teams ?? []}
      {hits}
      status={scout ? statusText(scout.status) : ''}
      onchoose={(team) => run(commands.draftSetOpponent(team))}
    />
    <div class="turn {view.turn?.side.toLowerCase() ?? ''}">
      {view.turn?.text ?? 'Draft complete'}
      {#if view.turn?.kind === 'Ban'}
        <button class="chip" onclick={() => run(commands.draftSkipBan())} title="They ran out of time, or lost the ban to a penalty">No ban</button>
      {/if}
    </div>
    <div class="board">
      <TeamColumn team={view.blue} />
      <div class="center">
        <DataNotice latest={view.latest_game} status={scout?.status} />
        <Suggestions {view} onpick={add} onrole={(role) => run(commands.draftSuggest(role))} />
        {#if !view.complete}
          <div class="panel">
            <ChampionGrid champions={icons.champions} {taken} onpick={add} />
          </div>
        {/if}
      </div>
      <TeamColumn team={view.red} />
    </div>
  {:else if !error}
    <p class="muted">Loading…</p>
  {/if}
</section>

<style>
  .draft { display: flex; flex-direction: column; gap: 14px; }
  .topbar { display: flex; align-items: center; gap: 16px; flex-wrap: wrap; }
  label { display: flex; align-items: center; gap: 6px; color: var(--muted); font-size: 13px; }
  .spacer { flex: 1; }
  .error { color: var(--red-side); margin: 0; }
  .turn {
    display: flex; align-items: center; justify-content: center; gap: 18px; padding: 8px;
    font-family: var(--heading-font); font-weight: 700; letter-spacing: 0.08em; text-transform: uppercase;
    border-top: 1px solid var(--frame); border-bottom: 1px solid var(--frame); color: var(--gold);
  }
  .turn.blue { color: var(--blue-side); }
  .turn.red { color: var(--red-side); }
  .board { display: flex; gap: 18px; align-items: flex-start; }
  .center { flex: 1; display: flex; flex-direction: column; gap: 12px; min-width: 0; }
  /* Not enough room for three columns: the suggestions first, the teams side by side below. */
  @media (max-width: 1000px) {
    .board { flex-wrap: wrap; }
    .center { order: -1; flex-basis: 100%; }
  }
</style>
