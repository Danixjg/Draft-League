<!-- Top 5 bans or picks for the side to move. The reasons are figures in columns, so that
     the five can be compared down a column. Picks can be narrowed to one of the roles still open. Without `onpick` the list is only to read;
     `chosen` is the champion that was really taken. -->
<script lang="ts">
  import type { Snippet } from 'svelte'
  import Icon from '../../lib/Icon.svelte'
  import Meter from '../../lib/Meter.svelte'
  import Pips from '../../lib/Pips.svelte'
  import type { DraftView, Role } from '../../lib/bindings'
  import { suggestionTitle } from '../../lib/draft'

  let {
    view,
    onpick,
    onrole,
    chosen = null,
    us = null,
  }: {
    view: DraftView
    onpick?: (id: string) => void
    onrole?: (role: Role | null) => void
    chosen?: string | null
    /** Our team's name, where it's known. */
    us?: string | null
  } = $props()

  /** A role is named without its share when it is where the champion usually goes. */
  const COMMON = 80

  /** Fewer games than this are shown as wins, not as a share. */
  const FEW = 20

  const recently = $derived(`In last ${view.suggestions.find((s) => s.recent)?.recent?.of ?? 0} games`)
  const paired = $derived(view.suggestions.some((s) => s.matchups.length))
  // The known team's own habits: what they ban when it's their ban, else what they play.
  const theyBan = $derived(view.turn?.kind === 'Ban' && view.suggestions_for !== view.our_side)
  const known = $derived.by(() => {
    if (theyBan) return view.suggestions.some((s) => s.their_bans) ? 'Their bans' : null
    return view.suggestions.some((s) => s.players.length) ? 'Their player, ● won' : null
  })
  const columns = $derived(
    ['minmax(170px, 2.2fr)', 'minmax(64px, 1fr)', 'minmax(92px, 1fr)', '82px', paired && 'minmax(96px, 1.1fr)', known && 'minmax(118px, 1.4fr)']
      .filter(Boolean)
      .join(' '),
  )
</script>

<!-- One figure: its number and bar to look at, its sentence on hover and for screen readers. -->
{#snippet cell(label: string, text: string | undefined, figure: Snippet)}
  <span class="cell" title={text || undefined}>
    {#if text}<span class="sr">{text}.</span>{/if}
    <span class="label" aria-hidden="true">{label}</span>
    <span class="figure" aria-hidden="true">{@render figure()}</span>
  </span>
{/snippet}

<div class="panel suggestions" style="--columns: {columns}">
  <h2>
    {suggestionTitle(view, us)}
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
      <span>Won</span>
      {#if paired}<span>Matchup</span>{/if}
      {#if known}<span>{known}</span>{/if}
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
              <span class="name">{s.name}{#if s.champion === chosen}<span class="tag">Real choice</span>{/if}</span>
              <span class="roles-of">
                {#each s.roles as r, j (r.role)}
                  <span class="role" class:other={j > 0} title={r.text}>{r.percent < COMMON ? `${r.role} ${r.percent}%` : r.role}</span>
                {/each}
              </span>
            </span>
          </span>
          {#if view.stub}
            <span class="none">No statistics (model not trained)</span>
          {:else}
            {@render cell('Likely', s.likely.text, likely)}
            {#snippet likely()}<Meter percent={s.likely.percent} strong />{/snippet}
            {@render cell(recently, s.recent?.text, recent)}
            {#snippet recent()}{#if s.recent}<b>{s.recent.games}</b><Meter percent={(100 * s.recent.games) / s.recent.of} />{/if}{/snippet}
            {@render cell('Won', s.wins?.text, wins)}
            {#snippet wins()}{#if s.wins}<span class="of"><b>{s.wins.games < FEW ? s.wins.won : `${s.wins.percent}%`}</b> <small>of {s.wins.games}</small></span>{/if}{/snippet}
            {#if paired}
              {@render cell('Matchup', s.matchups.map((m) => m.text).join('. '), matchups)}
              {#snippet matchups()}
                {#each s.matchups as m (m.champion)}
                  <span class="matchup" title={m.text}><small>{m.partner ? 'with' : 'into'}</small> <Icon name={m.champion} size={22} /><b>{m.times}×</b></span>
                {/each}
              {/snippet}
            {/if}
            {#if known}
              {@render cell(known, [s.their_bans?.text, ...s.players.map((p) => p.text)].filter(Boolean).join('. '), habits)}
              {#snippet habits()}
                {#if theyBan}
                  {#if s.their_bans}<b>{s.their_bans.games}</b><Meter percent={(100 * s.their_bans.games) / s.their_bans.of} />{/if}
                {:else}
                  {#each s.players as p (p.name)}
                    <span class="player" title={p.text}><b>{p.picks}</b> <Pips wins={p.wins} games={p.picks} /> <small>{p.name}</small></span>
                  {/each}
                {/if}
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
    align-items: center; column-gap: 18px; width: 100%; padding: 5px 8px;
    text-align: left; background: none; border: 1px solid transparent;
  }
  .chosen { border-color: var(--gold); background: var(--panel-2); }
  button.row:hover { border-color: var(--frame-strong); background: var(--panel-2); }
  .head { padding-block: 0 4px; font-size: 11px; color: var(--muted); }
  .who { display: flex; align-items: center; gap: 10px; min-width: 0; }
  .rank { flex: none; width: 12px; color: var(--gold); font-family: var(--heading-font); }
  .title { display: flex; flex-direction: column; gap: 3px; min-width: 0; }
  .name { font-weight: 600; }
  .tag { margin-left: 8px; padding: 0 6px; border: 1px solid var(--gold); color: var(--gold); font-size: 11px; font-weight: 400; white-space: nowrap; }
  .roles-of { display: flex; flex-wrap: wrap; gap: 4px; }
  .role { padding: 0 7px; border-radius: 9px; background: #1e2a44; font-size: 11px; line-height: 17px; white-space: nowrap; }
  .role.other { background: none; box-shadow: inset 0 0 0 1px #1e2a44; color: var(--muted); }
  .cell { position: relative; min-width: 0; }
  .label { display: none; font-size: 11px; color: var(--muted); }
  .figure { display: flex; flex-direction: column; gap: 4px; }
  b { font-size: 15px; font-weight: 600; font-variant-numeric: tabular-nums; line-height: 1.1; }
  small { font-size: 11px; color: var(--muted); font-variant-numeric: tabular-nums; overflow: hidden; text-overflow: ellipsis; }
  .of { white-space: nowrap; }
  .matchup, .player { display: flex; align-items: center; gap: 6px; }
  .player { flex-wrap: wrap; row-gap: 2px; }
  .none { grid-column: 2 / -1; font-size: 12px; color: var(--muted); }
  .sr { position: absolute; width: 1px; height: 1px; overflow: hidden; clip-path: inset(50%); white-space: nowrap; }

  /* Too narrow for columns: the figures under the name, each with its label. */
  @container (max-width: 620px) {
    .head { display: none; }
    .row { grid-template-columns: repeat(3, minmax(0, 1fr)); row-gap: 8px; padding-block: 8px; }
    .who { grid-column: 1 / -1; }
    /* The players' names need the room. */
    .cell:last-child:not(:nth-child(4)) { grid-column: span 2; }
    .label { display: block; margin-bottom: 2px; }
  }
</style>
