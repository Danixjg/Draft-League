<!-- How a game went after its draft: the gold lead and the biggest swings
     (specs/15-game-story.md). -->
<script lang="ts">
  import type { GameStory, Side } from './bindings'
  import { clock, curve, earlyLine, loserLine, swingLines } from './story'

  /** A mark on the curve every so many seconds. */
  const EVERY = 300
  /** Numbers closer than this, in percent of the game, would cover each other on a phone, where
   *  this much of the curve is about as wide as a number. */
  const NEAR = 8

  let { story, name }: { story: GameStory | null; name: (side: Side) => string } = $props()

  const across = (seconds: number) => (story?.length ? (100 * seconds) / story.length : 0)
  const paths = $derived(story && curve(story.lead, 1000, 100))
  const ticks = $derived(Array.from({ length: Math.floor((story?.length ?? 0) / EVERY) }, (_, i) => (i + 1) * EVERY))
  // Each number stands over the middle of its swing, a row further down when the one before is near.
  const marks = $derived.by(() => {
    let at = -NEAR
    let row = 0
    return (story?.swings ?? []).map((s) => {
      const middle = across((s.from + s.to) / 2)
      row = middle - at < NEAR ? row + 1 : 0
      at = middle
      return { middle, row }
    })
  })
  const rows = $derived(Math.max(0, ...marks.map((m) => m.row + 1)))
</script>

<div class="panel story">
  <div class="top">
    <h2>How the game went</h2>
    {#if story}<span class="length">{clock(story.length)}</span>{/if}
  </div>
  {#if story && paths}
    {#if story.loser || story.at_15 !== null}
      <div class="sentences">
        {#if story.loser}<p class="said">{loserLine(story.loser, name)}</p>{/if}
        {#if story.at_15 !== null}<p class="said early muted">{earlyLine(story.at_15, name)}</p>{/if}
      </div>
    {/if}

    <div class="chart" role="img" aria-label="Gold lead over the game">
      <div class="names">
        <span class="side blue" title={name('Blue')}>{name('Blue')}</span>
        <span class="level muted">0</span>
        <span class="side red" title={name('Red')}>{name('Red')}</span>
      </div>
      <div class="marks" style:--rows={rows}>
        {#each marks as m, i (i)}
          <span class="num" style:left="{m.middle}%" style:--row={m.row}>{i + 1}</span>
        {/each}
      </div>
      <div class="plot">
        {#each story.swings ?? [] as s (s.from)}
          <span class="span" style:left="{across(s.from)}%" style:width="{across(s.to - s.from)}%"></span>
        {/each}
        {#each ticks as t (t)}<span class="grid" style:left="{across(t)}%"></span>{/each}
        <svg viewBox="0 0 1000 100" preserveAspectRatio="none">
          <path class="blue" d={paths.blue} />
          <path class="red" d={paths.red} />
        </svg>
        <span class="zero"></span>
      </div>
      <div class="axis muted">
        {#each ticks as t (t)}<span class="tick" style:left="{across(t)}%">{t / 60}</span>{/each}
      </div>
    </div>

    {#if !story.swings}
      <p class="muted">The sentence about the losing team and the biggest swings need the draft model. Run <code>cargo setup</code>.</p>
    {:else if story.swings.length}
      <ol>
        {#each story.swings as s, i (s.from)}
          <li>
            <span class="num" aria-hidden="true">{i + 1}</span>
            <div>
              <p class="head">
                <span class="when">{clock(s.from)} to {clock(s.to)}</span>
                <strong class="who {s.gained.toLowerCase()}">{name(s.gained)} gains</strong>
                {#if story.biggest === i}<span class="biggest">The biggest swing</span>{/if}
              </p>
              {#each swingLines(s, name) as line (line)}<p class="line muted">{line}</p>{/each}
            </div>
          </li>
        {/each}
      </ol>
    {:else}
      <p class="muted">No single big swing.</p>
    {/if}
  {:else}
    <p class="muted">How this game went isn't in the match data.</p>
  {/if}
</div>

<style>
  .story { display: flex; flex-direction: column; gap: 10px; }
  p, ol { margin: 0; }
  .top, .sentences { display: flex; flex-wrap: wrap; align-items: baseline; justify-content: space-between; gap: 4px 24px; }
  .length { font-variant-numeric: tabular-nums; }
  .said { max-width: 640px; line-height: 1.4; }
  .early { font-size: 13px; }

  /* Only the areas stretch with the window; every text is laid over them. */
  .chart { display: grid; grid-template-columns: 150px minmax(0, 1fr); column-gap: 10px; font-size: 12px; }
  @media (max-width: 700px) {
    .chart { grid-template-columns: 72px minmax(0, 1fr); }
  }
  .names { grid-column: 1; grid-row: 2; display: grid; grid-template-rows: 1fr auto 1fr; align-items: center; justify-items: end; min-width: 0; }
  .side { max-width: 100%; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .marks, .plot, .axis { grid-column: 2; position: relative; }
  .marks { grid-row: 1; height: calc(var(--rows) * 18px); }
  .marks .num { position: absolute; top: calc(var(--row) * 18px); transform: translateX(-50%); }
  .plot { grid-row: 2; height: 110px; }
  .span, .grid { position: absolute; top: 0; bottom: 0; }
  .span { background: rgba(200, 170, 110, 0.14); border-inline: 1px solid var(--frame-strong); }
  .grid { border-left: 1px solid rgba(200, 170, 110, 0.14); }
  svg { position: relative; display: block; width: 100%; height: 100%; }
  path.blue { fill: var(--blue-side); fill-opacity: 0.7; }
  path.red { fill: var(--red-side); fill-opacity: 0.7; }
  .zero { position: absolute; left: 0; right: 0; top: 50%; border-top: 1px solid var(--muted); }
  .axis { grid-row: 3; height: 18px; }
  .tick { position: absolute; top: 3px; transform: translateX(-50%); font-variant-numeric: tabular-nums; }

  .num {
    display: inline-flex; align-items: center; justify-content: center; flex: none; width: 16px; height: 16px;
    border: 1px solid var(--gold); border-radius: 50%; font-size: 11px; line-height: 1; color: var(--gold-bright);
  }
  ol { list-style: none; padding: 0; display: flex; flex-direction: column; gap: 10px; }
  li { display: flex; gap: 10px; align-items: flex-start; }
  li > div { min-width: 0; line-height: 1.5; overflow-wrap: anywhere; }
  li .num { margin-top: 2px; }
  .head { display: flex; flex-wrap: wrap; align-items: baseline; gap: 0 12px; }
  .when { font-variant-numeric: tabular-nums; }
  .blue { color: var(--blue-side); }
  .red { color: var(--red-side); }
  .biggest { font-size: 12px; color: var(--gold); border: 1px solid var(--frame-strong); padding: 0 6px; }
  .line { font-size: 13px; }
</style>
