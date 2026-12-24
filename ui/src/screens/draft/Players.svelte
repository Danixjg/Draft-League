<!-- Each player of a team with their most-played champions, what bans, picks and Fearless
     have taken, and how much of the pool is left. -->
<script lang="ts">
  import Icon from '../../lib/Icon.svelte'
  import type { OpponentView } from '../../lib/bindings'
  import { pickRecord } from '../../lib/draft'

  let { opponent }: { opponent: OpponentView } = $props()
</script>

{#if opponent.players.length}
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

<style>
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
