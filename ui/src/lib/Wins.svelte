<!-- "53% of 459" games won; under twenty games "5 of 7", because a share of so few says
     too much. -->
<script lang="ts">
  const FEW = 20
  let { won, games }: { won: number; games: number } = $props()
</script>

<span class="wins"><b>{games < FEW ? won : `${Math.round((100 * won) / games)}%`}</b> <small>of {games}</small></span>

<style>
  .wins { white-space: nowrap; }
  b { font-size: 15px; font-weight: 600; font-variant-numeric: tabular-nums; }
  small { font-size: 11px; color: var(--muted); font-variant-numeric: tabular-nums; }
</style>
