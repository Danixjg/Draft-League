<!-- The team we're preparing for: a picker, then each of their players with their
     most-played champions, what bans, picks and Fearless have taken, and how much of
     the pool is left (specs/10-opponent-draft.md). -->
<script lang="ts">
  import Icon from '../../lib/Icon.svelte'
  import type { OpponentView, TeamOption, TeamRef } from '../../lib/bindings'
  import { pickRecord } from '../../lib/draft'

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
    {:else if !teams.length}
      <span class="muted">{status}</span>
    {:else}
      <span class="muted">Choose a team to draft against its players' champions.</span>
    {/if}
  </div>
  {#if opponent?.players.length}
    <ul>
      {#each opponent.players as p (p.name)}
        <li class="player">
          <span class="who"><span class="role">{p.role ?? 'Role unknown'}</span> <span class="name">{p.name}</span></span>
          <span class="picks">
            {#each p.champions as c (c.champion)}
              <span class="pick" class:gone={c.unavailable}>
                <Icon name={c.champion} size={24} banned={c.unavailable !== null} />
                <span>{c.name}</span> <span class="record">{pickRecord(c)}</span>
                {#if c.unavailable}<span class="why">{c.unavailable}</span>{/if}
              </span>
            {/each}
          </span>
          <span class="left" title="Champions they played in their latest {p.games} games that are still available">{p.left} of {p.total} left</span>
        </li>
      {/each}
    </ul>
  {/if}
</div>

<style>
  .opponent { display: flex; flex-direction: column; gap: 10px; }
  .row { display: flex; align-items: center; gap: 12px; flex-wrap: wrap; font-size: 12px; }
  label { display: flex; align-items: center; gap: 8px; font-size: 14px; }
  .note { color: var(--gold); }
  ul { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 6px; }
  .player { display: grid; grid-template-columns: 170px 1fr auto; align-items: center; gap: 12px; font-size: 12px; }
  .role { color: var(--muted); display: inline-block; min-width: 52px; }
  .name { font-weight: 600; }
  .picks { display: flex; flex-wrap: wrap; gap: 4px 14px; }
  .pick { display: inline-flex; align-items: center; gap: 5px; }
  .record, .why, .left { color: var(--muted); font-variant-numeric: tabular-nums; }
  .gone { opacity: 0.6; }
  .why { font-style: italic; }
  @media (max-width: 700px) {
    .player { grid-template-columns: 1fr auto; gap: 4px 12px; }
    .picks { grid-row: 2; grid-column: 1 / 3; padding-bottom: 6px; }
  }
</style>
