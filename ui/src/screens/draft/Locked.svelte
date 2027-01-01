<!-- The champions picked in earlier games of the series, which Fearless locks for both
     teams. -->
<script lang="ts">
  import Icon from '../../lib/Icon.svelte'
  import type { SeriesView } from '../../lib/bindings'
  import { lockedByGame } from '../../lib/draft'

  let { series }: { series: SeriesView } = $props()
  const groups = $derived(lockedByGame(series.locked))
</script>

{#if groups.length}
  <div class="locked" aria-label="Locked by Fearless">
    {#each groups as g (g.game)}
      <div class="game">
        <span class="name">Game {g.game}</span>
        <div class="teams">
          <span class="team ours" title="Played by us">
            {#each g.ours as l (l.champion)}<span title={l.name}><Icon name={l.champion} size={28} banned /></span>{/each}
          </span>
          <span class="team theirs" title="Played by the opponent">
            {#each g.theirs as l (l.champion)}<span title={l.name}><Icon name={l.champion} size={28} banned /></span>{/each}
          </span>
        </div>
      </div>
    {/each}
  </div>
{/if}

<style>
  /* As high as a row of champions, and beside the first when they take two. */
  .name { flex: none; line-height: 32px; color: var(--muted); font-size: 12px; }
  .locked { display: flex; flex-wrap: wrap; gap: 16px; }
  .game { display: flex; align-items: flex-start; gap: 8px; min-width: 0; }
  .teams { display: flex; flex-wrap: wrap; gap: 4px 8px; min-width: 0; }
  .team { display: flex; gap: 2px; padding: 2px 4px; border-left: 2px solid var(--frame); }
  .team.ours { border-color: var(--gold); }
</style>
