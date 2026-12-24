<!-- The team we're preparing for: a picker, then each of their players with their
     most-played champions, what bans, picks and Fearless have taken, and how much of
     the pool is left (specs/10-opponent-draft.md). -->
<script lang="ts">
  import type { OpponentView, TeamOption, TeamRef } from '../../lib/bindings'
  import Players from './Players.svelte'

  let {
    opponent,
    teams,
    status,
    onchoose,
  }: {
    opponent: OpponentView | null
    teams: TeamOption[]
    /** Shown until there are teams to choose from. */
    status: string
    onchoose: (team: TeamRef | null) => void
  } = $props()

  // A chosen team stays selectable when the match data doesn't have it.
  const missing = $derived(opponent && !teams.some((t) => t.id === opponent.team.id) ? opponent.team : null)

  function choose(id: string) {
    const t = teams.find((x) => x.id === id)
    onchoose(t ? { id: t.id, name: t.name } : null)
  }
</script>

<div class="opponent panel" aria-label="Opponent">
  <div class="row">
    <label>
      <strong>Opponent</strong>
      <select value={opponent?.team.id ?? ''} disabled={!teams.length && !opponent} onchange={(e) => choose(e.currentTarget.value)}>
        <option value="">None</option>
        {#if missing}<option value={missing.id}>{missing.name}</option>{/if}
        {#each teams as t (t.id)}<option value={t.id}>{t.name}</option>{/each}
      </select>
    </label>
    {#if opponent?.note}
      <span class="note">{opponent.note}</span>
    {:else if opponent}
      <span class="muted">{opponent.games} games, latest {opponent.latest}</span>
      <span class="muted legend">● won ○ lost</span>
    {:else if !teams.length}
      <span class="muted">{status}</span>
    {:else}
      <span class="muted">Choose a team to draft against its players' champions.</span>
    {/if}
  </div>
  {#if opponent}<Players {opponent} />{/if}
</div>

<style>
  .opponent { display: flex; flex-direction: column; gap: 10px; }
  .row { display: flex; align-items: center; gap: 12px; flex-wrap: wrap; font-size: 12px; }
  label { display: flex; align-items: center; gap: 8px; font-size: 14px; }
  .note { color: var(--gold); }
  .legend { margin-left: auto; }
</style>
