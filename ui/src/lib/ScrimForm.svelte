<!-- The form a game is saved with, filled in by the app and corrected by the coach
     (specs/14-scrims.md, "Draft"). It edits a copy and calls nothing: the screen that
     shows it saves. -->
<script lang="ts">
  import { untrack } from 'svelte'
  import type { PickForm, ScrimForm as ScrimFormData, ScrimFormView } from './bindings'
  import { DECIDED, swapChampion, today } from './scrims'

  let {
    title,
    view,
    busy,
    error,
    save,
    onsave,
    oncancel,
  }: {
    title: string
    view: ScrimFormView
    /** A save is under way. */
    busy: boolean
    error: string | null
    /** The text of the save button. */
    save: string
    onsave: (form: ScrimFormData) => void
    oncancel: () => void
  } = $props()

  // Taken once, so that nothing that happens around the form overwrites what was typed.
  const form = $state(
    untrack(() => {
      const copy = $state.snapshot(view.form)
      copy.date ||= today(new Date())
      return copy
    }),
  )
  const id = $props.id()
</script>

{#snippet champion(rows: PickForm[], row: PickForm, label: string, set: (rows: PickForm[]) => void)}
  <select aria-label={label} value={row.champion} onchange={(e) => set(swapChampion(rows, row.role, e.currentTarget.value))}>
    {#each rows as option (option.champion)}
      <option value={option.champion}>{option.name}</option>
    {/each}
  </select>
{/snippet}

<div class="scrim-form panel" role="group" aria-labelledby="{id}-title">
  <div class="head">
    <h2 id="{id}-title">{title}</h2>
    <span class="muted">{view.us} · {form.games.length} {form.games.length === 1 ? 'game' : 'games'}</span>
  </div>

  <div class="shared">
    <label><span>Against</span> <input type="text" list="{id}-opponents" bind:value={form.them} /></label>
    <label><span>Date</span> <input type="date" bind:value={form.date} /></label>
    <label><span>Patch</span> <input type="text" size="7" bind:value={form.patch} /></label>
    <label><span>Entered by</span> <input type="text" bind:value={form.by} /></label>
  </div>

  <div class="games">
    {#each form.games as game (game.game)}
      <fieldset>
        <legend>Game {game.game} · {game.side}</legend>
        <label>
          <span>Result</span>
          <select bind:value={game.we_won}>
            <option value={true}>Won</option>
            <option value={false}>Lost</option>
            <option value={null}>Not entered</option>
          </select>
        </label>
        <label>
          <span>Decided by</span>
          <select bind:value={game.decided_by}>
            <option value={null}>Not entered</option>
            {#each Object.entries(DECIDED) as [value, words] (value)}
              <option {value}>{words}</option>
            {/each}
          </select>
        </label>
        {#each game.ours as row (row.role)}
          <div class="pick">
            <span class="role">{row.role}</span>
            {@render champion(game.ours, row, `${row.role} champion`, (rows) => (game.ours = rows))}
            <input type="text" aria-label="{row.role} player" list="{id}-players" bind:value={row.player} />
          </div>
        {/each}
        <h3>Their picks</h3>
        {#each game.theirs as row (row.role)}
          <div class="pick theirs">
            <span class="role">{row.role}</span>
            {@render champion(game.theirs, row, `Their ${row.role} champion`, (rows) => (game.theirs = rows))}
          </div>
        {/each}
        <label class="note"><span>Note</span> <input type="text" bind:value={game.note} /></label>
      </fieldset>
    {/each}
  </div>

  <datalist id="{id}-opponents">
    {#each view.opponents as name (name)}<option value={name}></option>{/each}
  </datalist>
  <datalist id="{id}-players">
    {#each view.players as name (name)}<option value={name}></option>{/each}
  </datalist>

  {#if error}<p class="error" role="alert">{error}</p>{/if}
  <div class="actions">
    <button class="action" disabled={busy} onclick={() => onsave($state.snapshot(form))}>{save}</button>
    <button disabled={busy} onclick={oncancel}>Cancel</button>
  </div>
</div>

<style>
  .scrim-form { display: flex; flex-direction: column; gap: 12px; }
  .head { display: flex; align-items: baseline; justify-content: space-between; gap: 10px; flex-wrap: wrap; }
  .shared { display: flex; gap: 10px 16px; flex-wrap: wrap; }
  .games { display: flex; gap: 12px; flex-wrap: wrap; align-items: flex-start; }
  fieldset {
    flex: 1 1 340px; min-width: 0; max-width: 430px; margin: 0; padding: 10px 12px;
    display: flex; flex-direction: column; gap: 6px; border: 1px solid var(--frame);
  }
  legend { padding: 0 6px; color: var(--gold); font-family: var(--heading-font); font-weight: 700; }
  label { display: flex; align-items: center; gap: 6px; color: var(--muted); font-size: 13px; }
  .pick { display: grid; grid-template-columns: 58px minmax(0, 1fr) minmax(0, 1fr); align-items: center; gap: 6px; }
  .pick select, .pick input { width: 100%; }
  .role { color: var(--muted); font-size: 13px; }
  h3 { margin-top: 4px; }
  .note input { flex: 1; min-width: 0; }
  .actions { display: flex; gap: 10px; }
  .error { color: var(--red-side); margin: 0; }
</style>
