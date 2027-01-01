<!-- Draft: two team columns and suggestions with evidence, for one draft or a best-of
     series with Fearless locks, against a chosen opponent. A scrim's games are saved
     from here. -->
<script lang="ts">
  import { onDestroy } from 'svelte'
  import { commands, events, type DraftView, type ScoutIndex, type ScrimForm as ScrimFormData, type ScrimFormView, type Side } from '../lib/bindings'
  import { takenChampions } from '../lib/draft'
  import { iconStore } from '../lib/iconStore.svelte'
  import { statusText } from '../lib/scout'
  import ScrimForm from '../lib/ScrimForm.svelte'
  import { saveLabel, unsavedText } from '../lib/scrims'
  import { WEB } from '../lib/web'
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

  async function run(p: Promise<DraftView>): Promise<boolean> {
    try {
      view = await p
      error = null
      return true
    } catch (e) {
      error = String(e)
      return false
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
  const add = (champion: string) => change(commands.draftApply(champion))
  const arrange = (side: Side, first: boolean) => change(commands.draftArrange(side, first))
  /** A decided series shows its last game as it was played. */
  const fixed = $derived(view?.series?.over ?? false)

  // Saving scrims: the form under the series bar, and the question before games are lost.
  // Both are about the draft as it was, so any change to it closes them.
  let form = $state.raw<ScrimFormView | null>(null)
  let formError = $state<string | null>(null)
  let saving = $state(false)
  let asking = $state<'end' | 'reset' | null>(null)
  let changes = 0

  /** Run a command that changes the draft. New match data or another role doesn't. */
  async function change(p: Promise<DraftView>) {
    if (!(await run(p))) return
    changes++
    form = null
    asking = null
  }

  async function openForm() {
    if (form) return
    const before = changes
    try {
      const filled = await commands.scrimsForm()
      // The draft may have changed while we waited, or a second press answered after
      // the first one's form was typed into.
      if (before !== changes || form) return
      error = null
      formError = null
      form = filled
    } catch (e) {
      error = String(e)
    }
  }

  async function save(filled: ScrimFormData) {
    const saved = form
    saving = true
    formError = null
    try {
      view = await commands.scrimsSave(filled, new Date().toISOString())
      error = null
      asking = null
      if (form === saved) form = null
    } catch (e) {
      // A form that was closed meanwhile can't show why.
      if (form === saved) formError = String(e)
      else error = String(e)
    } finally {
      saving = false
    }
  }

  const reset = () => change(commands.draftReset())
  /** Reset ends a finished series, so it asks what ending it asks. */
  function pressReset() {
    const series = view?.series
    if (!WEB && series?.over && unsavedText(series)) asking = 'reset'
    else reset()
  }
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
          onchoose={(team) => team && change(commands.draftSetUs(team))}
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
      <button onclick={() => change(commands.draftUndo())} disabled={!view.can_undo}>Undo</button>
      <button onclick={pressReset} disabled={!view.can_undo}>Reset</button>
    {/if}
  </div>

  {#if error}<p class="error">{error}</p>{/if}

  {#if view}
    <SeriesBar
      series={view.series}
      us={view.us?.team.name}
      them={view.opponent?.team.name}
      bind:asking
      onstart={(bestOf, scrim) => change(commands.draftSeriesStart(bestOf, scrim))}
      onnext={(weWon) => change(commands.draftSeriesNext(weWon))}
      onend={() => change(commands.draftSeriesEnd())}
      onreset={reset}
      onscrim={openForm}
    />
    {#if form}
      {#key form}
        <ScrimForm
          title={(view.series && saveLabel(view.series)) || 'Save as scrim'}
          view={form}
          busy={saving}
          error={formError}
          save="Save {form.form.games.length} {form.form.games.length === 1 ? 'game' : 'games'}"
          onsave={save}
          oncancel={() => (form = null)}
        />
      {/key}
    {/if}
    <TeamBar
      us={view.us}
      opponent={view.opponent}
      teams={scout?.teams ?? []}
      {hits}
      status={scout ? statusText(scout.status) : ''}
      onchoose={(team) => change(commands.draftSetOpponent(team))}
    />
    <div class="turn {view.turn?.side.toLowerCase() ?? ''}">
      {view.turn?.text ?? 'Draft complete'}
      {#if view.turn?.kind === 'Ban'}
        <button class="chip" onclick={() => change(commands.draftSkipBan())} title="They ran out of time, or lost the ban to a penalty">No ban</button>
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
