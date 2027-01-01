<!-- The series: start a best of 1, 3 or 5, or a scrim that plays every game, then record
     each game and move on. Champions picked in earlier games are shown here; Fearless
     locks them for both teams. Finished games can be saved as scrims, and ending asks first
     if that would lose a game of a scrim. -->
<script lang="ts">
  import type { SeriesView } from '../../lib/bindings'
  import { firstSelection, seriesLabel } from '../../lib/draft'
  import { resultClass } from '../../lib/result'
  import { saveLabel, unsavedText } from '../../lib/scrims'
  import { WEB } from '../../lib/web'
  import Chance from './Chance.svelte'
  import Locked from './Locked.svelte'

  let {
    series,
    us = 'We',
    them = 'They',
    asking = $bindable(null),
    onstart,
    onnext,
    onend,
    onreset,
    onscrim,
  }: {
    series: SeriesView | null
    /** The names of the teams, where they're known. */
    us?: string
    them?: string
    /** What was pressed that would lose unsaved games, while we ask about it. */
    asking?: 'end' | 'reset' | null
    onstart: (bestOf: number, scrim: boolean) => void
    onnext: (weWon: boolean | null) => void
    onend: () => void
    /** The screen's Reset, for when it asked here first. */
    onreset: () => void
    /** Open the form that saves the finished games. */
    onscrim: () => void
  } = $props()

  let bestOf = $state(3)
  let scrim = $state(false)

  // The web version can't save, so it has nothing to offer or to ask.
  const label = $derived(!WEB && series ? saveLabel(series) : null)
  const unsaved = $derived(!WEB && series ? unsavedText(series) : null)

  function end() {
    if (unsaved) asking = 'end'
    else onend()
  }
  function answer(then: () => void) {
    asking = null
    then()
  }
</script>

<div class="series panel" aria-label="Series">
  {#if series}
    <div class="row">
      <strong>{seriesLabel(series)}</strong>
      {#if series.chance}<Chance chance={series.chance} {us} {them} />{/if}
      <!-- Together, so that a narrow window moves all of them to the next line. -->
      <div class="finish">
        {#if !series.over}
          <span class="muted">Game finished:</span>
          <button class={resultClass(true)} disabled={!series.can_next} onclick={() => onnext(true)}>We won</button>
          <button class={resultClass(false)} disabled={!series.can_next} onclick={() => onnext(false)}>We lost</button>
          <button disabled={!series.can_next} onclick={() => onnext(null)} title="Next game without a result">Next game</button>
        {/if}
        {#if label}<button class="action" onclick={onscrim}>{label}</button>{/if}
        <button onclick={end}>{series.scrim ? 'End scrim' : 'End series'}</button>
      </div>
    </div>
    {#if asking && unsaved}
      <div class="row ask" role="alert">
        <span>{unsaved}</span>
        {#if series.unsaved.length}<button class="action" onclick={() => answer(onscrim)}>Save</button>{/if}
        <button onclick={() => answer(asking === 'reset' ? onreset : onend)}>End anyway</button>
        <button onclick={() => (asking = null)}>Cancel</button>
      </div>
    {/if}
    {#if firstSelection(series)}<p class="choice">{firstSelection(series)}</p>{/if}
    <Locked {series} />
  {:else}
    <div class="row">
      <strong>Series</strong>
      <label>
        Best of
        <select bind:value={bestOf}>
          <option value={1}>1</option>
          <option value={3}>3</option>
          <option value={5}>5</option>
        </select>
      </label>
      {#if !WEB}
        <label><input type="checkbox" bind:checked={scrim} /> Scrim: play every game</label>
      {/if}
      <button onclick={() => onstart(bestOf, scrim)}>Start</button>
      <span class="muted">Starts game 1 from an empty draft.</span>
    </div>
  {/if}
</div>

<style>
  .choice { margin: 8px 0 0; font-size: 13px; color: var(--gold-bright); }
  .series { display: flex; flex-direction: column; gap: 8px; }
  .row, .finish { display: flex; align-items: center; gap: 10px; flex-wrap: wrap; }
  .finish { margin-left: auto; justify-content: flex-end; }
  .ask { color: var(--gold-bright); font-size: 13px; }
  label { display: flex; align-items: center; gap: 6px; color: var(--muted); font-size: 13px; }
  .muted { color: var(--muted); font-size: 12px; }
</style>
