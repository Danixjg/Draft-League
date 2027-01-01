<!-- The team we're preparing for: a picker, then each of their players with their
     most-played champions, what bans, picks and Fearless have taken, and how much of
     the pool is left (specs/10-opponent-draft.md). Our own players take their place when
     asked for, or while there is no opponent. In a series, also what they are likely to
     pick in the games after this one. -->
<script lang="ts">
  import type { TeamOption, TeamRef, TeamView } from '../../lib/bindings'
  import Players from './Players.svelte'
  import TeamSelect from './TeamSelect.svelte'

  let {
    us,
    opponent,
    teams,
    hits,
    status,
    onchoose,
  }: {
    us: TeamView | null
    opponent: TeamView | null
    teams: TeamOption[]
    /** How often a pick was among those forecast, in percent, by games still before it. */
    hits: number[]
    /** Shown until there are teams to choose from. */
    status: string
    onchoose: (team: TeamRef | null) => void
  } = $props()

  let ours = $state(false)
  const both = $derived(us?.players.length && opponent)
  const shown = $derived(us?.players.length && (ours || !opponent) ? us : opponent)

  /** The later game that was chosen; it may have been played since. */
  let chosen = $state<number | null>(null)
  const later = $derived(shown?.players.find((p) => p.next.length)?.next ?? [])
  const next = $derived(later.find((n) => n.game === chosen) ?? null)
  const right = $derived(next && hits.length ? hits[Math.min(next.before, hits.length - 1)] : null)
</script>

<div class="opponent panel" aria-label="Opponent">
  <div class="row">
    <label>
      <strong>Opponent</strong>
      <TeamSelect team={opponent?.team ?? null} {teams} not={us?.team.id} none="None" {onchoose} />
    </label>
    {#if both}
      <span class="whose" role="group" aria-label="Players of">
        <button class="chip" aria-pressed={!ours} onclick={() => (ours = false)}>{opponent?.team.name}</button>
        <button class="chip" aria-pressed={ours} onclick={() => (ours = true)}>{us?.team.name}</button>
      </span>
    {:else if shown && !opponent}
      <span class="muted">Choose a team to draft against its players' champions. Until then, ours:</span>
    {/if}
    {#if later.length}
      <span class="when" role="group" aria-label="Champions">
        <button class="chip" aria-pressed={!next} onclick={() => (chosen = null)}>Played</button>
        {#each later as n (n.game)}
          <button class="chip" aria-pressed={n.game === next?.game} onclick={() => (chosen = n.game)} title="What they are likely to pick in game {n.game}">Game {n.game}</button>
        {/each}
      </span>
    {/if}
    {#if shown?.note}
      <span class="note">{shown.note}</span>
    {:else if next}
      <span class="muted">Likely picks for game {next.game}</span>
      {#if right !== null}<span class="muted legend" title="How often the real pick was one of the five we named for that player">Right for {right}% of picks in tests</span>{/if}
    {:else if shown}
      <span class="muted">{shown.games} games, latest {shown.latest}</span>
      <span class="muted legend"><span class="result-won">●</span> won <span class="result-lost">○</span> lost</span>
    {:else if !teams.length}
      <span class="muted">{status}</span>
    {:else}
      <span class="muted">Choose a team to draft against its players' champions.</span>
    {/if}
  </div>
  {#if shown}<Players team={shown} game={next?.game ?? null} />{/if}
</div>

<style>
  .opponent { display: flex; flex-direction: column; gap: 10px; }
  .row { display: flex; align-items: center; gap: 12px; flex-wrap: wrap; font-size: 12px; }
  .whose, .when { display: flex; gap: 4px; }
  label { display: flex; align-items: center; gap: 8px; font-size: 14px; }
  .note { color: var(--gold); }
  .legend { margin-left: auto; }
</style>
