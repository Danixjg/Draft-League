<!-- How likely each team is to win the series: one bar, split between them. -->
<script lang="ts">
  import type { ChanceView } from '../../lib/bindings'

  let { chance, us, them }: { chance: ChanceView; us: string; them: string } = $props()
</script>

<span class="chance" title={chance.text}>
  <span class="sr">{chance.text}</span>
  <span class="figure" aria-hidden="true">
    <span>To win the series:</span>
    <span>{us} <b>{chance.percent}%</b></span>
    <span class="bar"><span class="ours" style="width: {chance.percent}%"></span></span>
    <span><b>{100 - chance.percent}%</b> {them}</span>
  </span>
</span>

<style>
  .chance { position: relative; font-size: 13px; color: var(--muted); }
  .figure { display: flex; align-items: center; gap: 10px; flex-wrap: wrap; }
  b { color: var(--text); font-weight: 600; font-variant-numeric: tabular-nums; }
  .bar { width: 160px; height: 6px; border-radius: 3px; overflow: hidden; background: rgba(200, 170, 110, 0.18); }
  .ours { display: block; height: 100%; background: var(--gold-bright); border-right: 2px solid var(--bg, #010a13); }
</style>
