<!-- Top 5 bans or picks for the side to move, each with its evidence lines. Picks can be
     narrowed to one of the roles still open. Without `onpick` the list is only to read;
     `chosen` is the champion that was really taken. -->
<script lang="ts">
  import Icon from '../../lib/Icon.svelte'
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
</script>

<div class="panel suggestions">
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
          <span class="rank">{i + 1}</span>
          <Icon name={s.champion} size={40} side={view.suggestions_for} />
          <span class="body">
            <span class="name">{s.name}{#if s.champion === chosen}<span class="tag">Real choice</span>{/if}</span>
            {#each s.evidence as e, j (j)}
              <span class="evidence">{e}</span>
            {:else}
              <span class="evidence">No statistics (model not trained)</span>
            {/each}
          </span>
        </svelte:element>
      </li>
    {/each}
  </ol>
</div>

<style>
  .roles { display: flex; flex-wrap: wrap; gap: 4px; margin-bottom: 10px; }
  h2 { margin-bottom: 10px; }
  ol { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 4px; }
  .row { box-sizing: border-box; display: flex; align-items: center; gap: 10px; width: 100%; text-align: left; background: none; border: 1px solid transparent; padding: 4px 6px; }
  .chosen { border-color: var(--gold); background: var(--panel-2); }
  .tag { margin-left: 8px; padding: 0 6px; border: 1px solid var(--gold); color: var(--gold); font-size: 11px; font-weight: 400; }
  button.row:hover { border-color: var(--frame-strong); background: var(--panel-2); }
  .rank { width: 16px; color: var(--gold); font-family: var(--heading-font); }
  .body { display: flex; flex-direction: column; gap: 1px; }
  .name { font-weight: 600; }
  .evidence { font-size: 12px; color: var(--muted); }
</style>
