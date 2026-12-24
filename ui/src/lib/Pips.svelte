<!-- A record of a few games: a filled dot for each win, a ring for each other one. More
     than fit are left to the number beside them. -->
<script lang="ts">
  const MOST = 10
  let { wins, games }: { wins: number; games: number } = $props()
</script>

{#if games <= MOST}
  <span class="pips" aria-hidden="true">
    {#each { length: games }, i (i)}<span class:won={i < wins}></span>{/each}
  </span>
{/if}

<style>
  .pips { display: inline-flex; gap: 2px; }
  .pips > span { width: 7px; height: 7px; border-radius: 50%; box-shadow: inset 0 0 0 1px var(--gold); }
  .won { background: var(--gold); }
</style>
