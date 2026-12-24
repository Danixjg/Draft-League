<!-- "23 of 40" as a number with its bar. -->
<script lang="ts">
  import type { TopFive } from './bindings'
  import Meter from './Meter.svelte'

  let { label, score }: { label: string; score: TopFive } = $props()
</script>

<div class="score">
  <span class="label">{label}</span>
  <span><b>{score.hits}</b> <span class="of">of {score.total}</span></span>
  <Meter percent={score.total ? (100 * score.hits) / score.total : 0} strong />
</div>

<style>
  .score { display: flex; flex-direction: column; gap: 3px; min-width: 120px; }
  .label, .of { font-size: 12px; color: var(--muted); }
  b { font-size: 20px; font-weight: 600; line-height: 1.1; }
</style>
