<!-- The series: start a best of 1, 3 or 5, or a scrim that plays every game, then record
     each game and move on. Champions picked in earlier games are shown here; Fearless
     locks them for both teams. -->
<script lang="ts">
  import type { SeriesView } from '../../lib/bindings'
  import { firstSelection, seriesLabel } from '../../lib/draft'
  import { WEB } from '../../lib/web'
  import Chance from './Chance.svelte'
  import Locked from './Locked.svelte'

  let {
    series,
    us = 'We',
    them = 'They',
    onstart,
    onnext,
    onend,
  }: {
    series: SeriesView | null
    /** The names of the teams, where they're known. */
    us?: string
    them?: string
    onstart: (bestOf: number, scrim: boolean) => void
    onnext: (weWon: boolean | null) => void
    onend: () => void
  } = $props()

  let bestOf = $state(3)
  let scrim = $state(false)
</script>

<div class="series panel" aria-label="Series">
  {#if series}
    <div class="row">
      <strong>{seriesLabel(series)}</strong>
      {#if series.chance}<Chance chance={series.chance} {us} {them} />{/if}
      <span class="spacer"></span>
      {#if !series.over}
        <span class="muted">Game finished:</span>
        <button disabled={!series.can_next} onclick={() => onnext(true)}>We won</button>
        <button disabled={!series.can_next} onclick={() => onnext(false)}>We lost</button>
        <button disabled={!series.can_next} onclick={() => onnext(null)} title="Next game without a result">Next game</button>
      {/if}
      <button onclick={onend}>{series.scrim ? 'End scrim' : 'End series'}</button>
    </div>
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
  .row { display: flex; align-items: center; gap: 10px; flex-wrap: wrap; }
  .spacer { flex: 1; }
  label { display: flex; align-items: center; gap: 6px; color: var(--muted); font-size: 13px; }
  .muted { color: var(--muted); font-size: 12px; }
</style>
