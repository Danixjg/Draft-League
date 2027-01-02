<!-- Each player of a team with their most-played champions: a dot for each game, or since
     when it's gone. Or with what they are likely to pick in a later `game`: a bar for how
     likely, against the first. Then how much of the player's pool is left. -->
<script lang="ts">
  import Icon from '../../lib/Icon.svelte'
  import Meter from '../../lib/Meter.svelte'
  import Pips, { MOST } from '../../lib/Pips.svelte'
  import Wins from '../../lib/Wins.svelte'
  import type { TeamView } from '../../lib/bindings'

  let { team, game = null }: { team: TeamView; game?: number | null } = $props()
</script>

{#if team.players.length}
  <ul>
    {#each team.players as p (p.name)}
      <li class="player">
        <span class="who"><span class="role">{p.role ?? 'Role unknown'}</span> <span class="name">{p.name}</span></span>
        <span class="picks">
          {#each p.next.find((n) => n.game === game)?.champions ?? [] as c (c.champion)}
            <span class="pick" title={c.text}>
              <span class="sr">{c.text}.</span>
              <span class="figure" aria-hidden="true">
                <Icon name={c.champion} size={24} />
                <span class="about"><span class="champion">{c.name}</span><Meter percent={c.likely} strong /></span>
              </span>
            </span>
          {/each}
          {#each game === null ? p.champions : [] as c (c.champion)}
            <span class="pick" class:gone={c.gone} title={c.text}>
              <span class="sr">{c.text}.</span>
              <span class="figure" aria-hidden="true">
                <Icon name={c.champion} size={24} banned={c.gone !== null} />
                <span class="about">
                  <span class="champion">{c.name}</span>
                  {#if c.gone}<span class="tag">{c.gone}</span>{:else if c.picks > MOST}<Wins won={c.wins} games={c.picks} />{:else}<Pips wins={c.wins} games={c.picks} />{/if}
                </span>
              </span>
            </span>
          {/each}
        </span>
        <span class="left" title="Champions of their latest {p.games} games that are still available">
          <span><b>{p.left}</b> of {p.total} left</span>
          <Meter percent={(100 * p.left) / p.total} />
        </span>
      </li>
    {/each}
  </ul>
{/if}

<style>
  ul { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 6px; }
  .player { display: grid; grid-template-columns: 158px 1fr 84px; align-items: center; gap: 12px; font-size: 12px; }
  .role { color: var(--muted); display: inline-block; min-width: 52px; }
  .name { font-weight: 600; }
  .picks { display: grid; grid-template-columns: repeat(auto-fill, minmax(144px, 1fr)); align-items: start; gap: 4px 10px; }
  .pick { position: relative; min-width: 0; }
  /* From the top: what stands under a name isn't always as high. */
  .figure { display: flex; align-items: flex-start; gap: 6px; }
  .champion { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .about { flex: 1; min-width: 0; max-width: 104px; display: flex; flex-direction: column; gap: 2px; line-height: 1.2; }
  .about :global(.meter) { height: 4px; }
  .about :global(b) { font-size: 12px; }
  .gone .champion { color: var(--muted); }
  .tag { align-self: flex-start; padding: 0 6px; border-radius: 8px; background: #1e2a44; color: var(--muted); font-size: 10px; line-height: 13px; white-space: nowrap; }
  .left { display: flex; flex-direction: column; gap: 3px; color: var(--muted); font-variant-numeric: tabular-nums; }
  .left b { color: var(--text); font-weight: 600; }
  @media (max-width: 700px) {
    .player { grid-template-columns: 1fr 84px; gap: 4px 12px; }
    .picks { grid-row: 2; grid-column: 1 / 3; padding-bottom: 6px; }
  }
</style>
