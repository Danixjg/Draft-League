<!-- A record of a few games: a filled green dot for each win, an orange ring for each other
     one. -->
<script lang="ts" module>
  /** More games than this are better as a number. */
  export const MOST = 10
</script>

<script lang="ts">
  let { wins, games }: { wins: number; games: number } = $props()
</script>

{#if games <= MOST}
  <span class="pips" aria-hidden="true">
    {#each { length: games }, i (i)}<span class:won={i < wins}></span>{/each}
  </span>
{/if}

<style>
  .pips { display: inline-flex; flex: none; gap: 2px; }
  .pips > span { width: 7px; height: 7px; border-radius: 50%; box-shadow: inset 0 0 0 1px var(--lost); }
  .pips > .won { background: var(--won); box-shadow: none; }
</style>
