<!-- Top 5 bans or picks for the side to move. The reasons are figures in columns, so that
     the five can be compared down a column. Picks can be narrowed to one of the roles still open. Without `onpick` the list is only to read;
     `chosen` is the champion that was really taken. -->
<script lang="ts">
  import type { Snippet } from 'svelte'
  import Icon from '../../lib/Icon.svelte'
  import Meter from '../../lib/Meter.svelte'
  import Pips from '../../lib/Pips.svelte'
  import Wins from '../../lib/Wins.svelte'
  import type { DraftView, RecentView, Role, SuggestionView } from '../../lib/bindings'
  import { suggestionTitle } from '../../lib/draft'

  let {
    view,
    onpick,
    onrole,
    chosen = null,
  }: {
    view: DraftView
    onpick?: (id: string) => void
    onrole?: (role: Role | null) => void
    chosen?: string | null
  } = $props()

  /** A role is named without its share when it is where the champion usually goes. */
  const COMMON = 80

  const recently = $derived(`In last ${view.suggestions.find((s) => s.recent)?.recent?.of ?? 0} games`)
  const banning = $derived(view.turn?.kind === 'Ban')
  const ours = $derived(view.suggestions_for === view.our_side)
  // A pick is for the players of the team that moves, a ban against those of the other.
  const player = $derived(banning === ours ? 'Their player, ● won' : 'Our player, ● won')
  const some = (has: (s: SuggestionView) => unknown) => view.suggestions.some(has)
  /** The columns, with their widths. One without anything in it isn't shown. */
  const shown = $derived({
    // Whether it wins says little about what they will ban.
    wins: (!banning || ours) && '80px',
    matchups: some((s) => s.matchups.length) && 'minmax(90px, 1.1fr)',
    theirBans: banning && !ours && some((s) => s.their_bans) && 'minmax(68px, 1fr)',
    bansAgainst: some((s) => s.bans_against) && 'minmax(68px, 1fr)',
    players: some((s) => s.players.length) && 'minmax(108px, 1.4fr)',
  })
  const columns = $derived(['minmax(150px, 2.2fr)', 'minmax(48px, 1fr)', 'minmax(68px, 1fr)', ...Object.values(shown)].filter(Boolean).join(' '))
</script>

<!-- One figure: its number and bar to look at, its sentence on hover and for screen readers. -->
{#snippet cell(label: string, text: string | undefined, figure: Snippet)}
  <span class="cell" title={text || undefined}>
    {#if text}<span class="sr">{text}.</span>{/if}
    <span class="label" aria-hidden="true">{label}</span>
    <span class="figure" aria-hidden="true">{@render figure()}</span>
  </span>
{/snippet}

<!-- In how many of a number of games. -->
{#snippet count(label: string, seen: RecentView | null)}
  {@render cell(label, seen?.text, figure)}
  {#snippet figure()}{#if seen}<b>{seen.games}</b><Meter percent={(100 * seen.games) / seen.of} />{/if}{/snippet}
{/snippet}

<div class="panel suggestions" style="--columns: {columns}">
  <h2>
    {suggestionTitle(view)}
    {#if view.stub}<span class="stub-badge" title="No trained draft model loaded: suggestions carry no statistics. See Settings.">no model</span>{/if}
  </h2>
  {#if onrole && view.open_roles.length > 1}
    <div class="roles" role="group" aria-label="Role">
      {#each [null, ...view.open_roles] as r (r)}
        <button class="chip" aria-pressed={view.suggestion_role === r} onclick={() => onrole(r)}>{r ?? 'Any role'}</button>
      {/each}
    </div>
  {/if}
  {#if view.suggestions.length && !view.stub}
    <div class="row head" aria-hidden="true">
      <span class="who"></span>
      <span>Likely</span>
      <span>{recently}</span>
      {#if shown.wins}<span>Won</span>{/if}
      {#if shown.matchups}<span>Matchup</span>{/if}
      {#if shown.theirBans}<span>Their bans</span>{/if}
      {#if shown.bansAgainst}<span>Others ban it</span>{/if}
      {#if shown.players}<span>{player}</span>{/if}
    </div>
  {/if}
  <ol>
    {#each view.suggestions as s, i (s.champion)}
      <li>
        <svelte:element
          this={onpick ? 'button' : 'div'}
          role={onpick ? 'button' : undefined}
          class="row"
          class:chosen={s.champion === chosen}
          onclick={onpick && (() => onpick(s.champion))}
          title={onpick && `Add ${s.name}`}
        >
          <span class="who">
            <span class="rank">{i + 1}</span>
            <Icon name={s.champion} size={44} side={view.suggestions_for} />
            <span class="title">
              <span class="name">{s.name}</span>
              <span class="roles-of">
                {#each s.roles as r, j (r.role)}
                  <span class="role" class:other={j > 0} title={r.text}>{r.percent < COMMON ? `${r.role} ${r.percent}%` : r.role}</span>
                {/each}
                {#if s.banned_before}<span class="role again" title={s.banned_before.text}>Game {s.banned_before.game} ban</span>{/if}
                {#if s.champion === chosen}<span class="role tag">Taken</span>{/if}
              </span>
            </span>
          </span>
          {#if view.stub}
            <span class="none">No statistics (model not trained)</span>
          {:else}
            {@render cell('Likely', s.likely.text, likely)}
            {#snippet likely()}<Meter percent={s.likely.percent} strong />{/snippet}
            {@render count(recently, s.recent)}
            {#if shown.wins}
              {@render cell('Won', s.wins?.text, wins)}
              {#snippet wins()}{#if s.wins}<Wins won={s.wins.won} games={s.wins.games} />{/if}{/snippet}
            {/if}
            {#if shown.matchups}
              {@render cell('Matchup', s.matchups.map((m) => m.text).join('. '), matchups)}
              {#snippet matchups()}
                {#each s.matchups as m (m.champion)}
                  <span class="matchup" title={m.text}><small>{m.partner ? 'with' : 'into'}</small> <Icon name={m.champion} size={22} /><b>{m.times}×</b></span>
                {/each}
              {/snippet}
            {/if}
            {#if shown.theirBans}{@render count('Their bans', s.their_bans)}{/if}
            {#if shown.bansAgainst}{@render count('Others ban it', s.bans_against)}{/if}
            {#if shown.players}
              {@render cell(player, s.players.map((p) => p.text).join('. '), players)}
              {#snippet players()}
                {#each s.players as p (p.name)}
                  <span class="player" title={p.text}><b>{p.picks}</b> <Pips wins={p.wins} games={p.picks} /> <small>{p.name}</small></span>
                {/each}
              {/snippet}
            {/if}
          {/if}
        </svelte:element>
      </li>
    {/each}
  </ol>
</div>

<style>
  .suggestions { container-type: inline-size; }
  .roles { display: flex; flex-wrap: wrap; gap: 4px; margin-bottom: 10px; }
  h2 { margin-bottom: 10px; }
  ol { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 2px; }
  .row {
    display: grid; grid-template-columns: var(--columns);
    align-items: center; column-gap: 12px; width: 100%; padding: 5px 8px;
    text-align: left; background: none; border: 1px solid transparent;
  }
  .chosen { border-color: var(--gold); background: var(--panel-2); }
  button.row:hover { border-color: var(--frame-strong); background: var(--panel-2); }
  .head { align-items: end; padding-block: 0 4px; font-size: 11px; color: var(--muted); }
  .who { display: flex; align-items: center; gap: 10px; min-width: 0; }
  .rank { flex: none; width: 12px; color: var(--gold); font-family: var(--heading-font); }
  .title { display: flex; flex-direction: column; gap: 3px; min-width: 0; }
  .name { font-weight: 600; }
  .roles-of { display: flex; flex-wrap: wrap; gap: 4px; }
  .role { padding: 0 7px; border-radius: 9px; background: #1e2a44; font-size: 11px; line-height: 17px; white-space: nowrap; }
  .role.tag { background: var(--gold); color: var(--bg); font-weight: 600; }
  .role.again { background: none; box-shadow: inset 0 0 0 1px var(--frame-strong); color: var(--gold); }
  .role.other { background: none; box-shadow: inset 0 0 0 1px #1e2a44; color: var(--muted); }
  .cell { position: relative; min-width: 0; }
  .label { display: none; font-size: 11px; color: var(--muted); }
  /* As high as a number with its bar, which goes to the bottom: so the numbers of a row
     are in one line and its bars in another, also where there is no number. */
  .figure { display: flex; flex-direction: column; gap: 4px; min-height: 27px; }
  .figure > :global(.meter) { margin-top: auto; }
  .figure > :global(.wins) { line-height: 1.1; }
  b { font-size: 15px; font-weight: 600; font-variant-numeric: tabular-nums; line-height: 1.1; }
  small { font-size: 11px; color: var(--muted); font-variant-numeric: tabular-nums; overflow: hidden; text-overflow: ellipsis; }
  .matchup, .player { display: flex; align-items: center; gap: 6px; }
  .player { flex-wrap: wrap; row-gap: 2px; }
  .none { grid-column: 2 / -1; font-size: 12px; color: var(--muted); }

  /* Too narrow for columns: the figures under the name, each with its label. */
  @container (max-width: 600px) {
    .head { display: none; }
    .row { grid-template-columns: repeat(3, minmax(0, 1fr)); align-items: start; row-gap: 8px; padding-block: 8px; }
    .who { grid-column: 1 / -1; }
    /* The players' names need the room. */
    .cell:last-child:not(:nth-child(4)) { grid-column: span 2; }
    .label { display: block; margin-bottom: 2px; }
  }
</style>
