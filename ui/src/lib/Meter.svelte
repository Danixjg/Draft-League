<!-- A thin bar for a share of a known whole, 0–100. Decoration for the number or sentence
     beside it, so screen readers skip it. -->
<script lang="ts">
  let { percent, strong = false }: { percent: number; strong?: boolean } = $props()
</script>

<span class="meter" class:strong aria-hidden="true"><span style="width: {Math.min(Math.max(percent, 0), 100)}%"></span></span>

<style>
  .meter { display: block; height: 6px; border-radius: 3px; background: rgba(200, 170, 110, 0.18); overflow: hidden; }
  .meter > span { display: block; height: 100%; border-radius: 0 3px 3px 0; background: var(--gold); opacity: 0.75; }
  .strong > span { opacity: 1; background: var(--gold-bright); }
</style>
