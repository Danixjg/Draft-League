<!-- How often the real choice was in our list, next to lists anyone could make. -->
<script lang="ts">
  import type { ResultRow, ResultsView } from './bindings'
  import Meter from './Meter.svelte'

  let { results }: { results: ResultsView } = $props()

  const COLUMNS: { key: Exclude<keyof ResultRow, 'name'>; label: string }[] = [
    { key: 'ours', label: 'Breaking League' },
    { key: 'popular', label: 'Most popular lately' },
    { key: 'most_played', label: 'Players’ most-played' },
    { key: 'this_year', label: 'Ours, this year only' },
    { key: 'month_old', label: 'Ours, data a month old' },
  ]
</script>

<div class="scroll">
  <table>
    <caption class="muted">Real choice in the top {results.top}, on {results.games} games kept out of training. Each was judged with only the games before it.</caption>
    <thead>
      <tr><td></td>{#each COLUMNS as c (c.key)}<th scope="col">{c.label}</th>{/each}</tr>
    </thead>
    <tbody>
      {#each results.rows as r (r.name)}
        <tr>
          <th scope="row">{r.name}</th>
          {#each COLUMNS as c (c.key)}
            {@const percent = r[c.key]}
            <td class:ours={c.key === 'ours'}>{#if percent !== null}{percent}%<Meter {percent} strong={c.key === 'ours'} />{/if}</td>
          {/each}
        </tr>
      {/each}
    </tbody>
  </table>
</div>
{#if results.series}
  {@const s = results.series}
  <p class="muted">Our favourite won {s.favourite}% of {s.series} series, and was expected to win {s.expected}%. The team with the better record won {s.better_record}%.</p>
{/if}

<style>
  .scroll { overflow-x: auto; }
  p { margin: 10px 0 0; font-size: 12px; }
  table { border-collapse: collapse; margin-top: 8px; font-size: 13px; }
  caption { caption-side: bottom; padding-top: 10px; text-align: left; font-size: 12px; }
  th { padding: 0 20px 8px 0; font-weight: 400; color: var(--muted); text-align: left; vertical-align: bottom; }
  thead th { max-width: 110px; font-size: 12px; line-height: 1.3; }
  tbody th { color: var(--text); white-space: nowrap; vertical-align: middle; }
  td { min-width: 104px; padding: 0 20px 10px 0; font-variant-numeric: tabular-nums; }
  td.ours { font-weight: 600; }
  td :global(.meter) { margin-top: 4px; }
</style>
