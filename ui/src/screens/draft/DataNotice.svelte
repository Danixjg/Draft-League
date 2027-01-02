<!-- How recent the matches behind the suggestions are, and what is missing from them. -->
<script lang="ts">
  import type { GamesStatus } from '../../lib/bindings'
  import { dataAge } from '../../lib/dataAge'

  let {
    latest,
    status,
  }: {
    /** `DraftView.latest_game` */
    latest: number | null
    status: GamesStatus | undefined
  } = $props()

  const age = $derived(latest === null ? null : dataAge(latest, new Date()))
</script>

{#if age}
  <p class={age.old ? 'warning' : 'muted'}>
    Latest match in the data: {age.date}{#if age.old}, {age.days} days ago. The suggestions may miss what teams play now.{/if}
  </p>
{/if}
{#if status?.state === 'Ready' && status.message}
  <p class="warning">{status.message}</p>
{/if}

<style>
  p { margin: 0; font-size: 13px; }
  .warning { padding-left: 10px; border-left: 2px solid var(--gold); color: var(--gold); }
</style>
