<!-- Scrims: the saved practice games, newest first, narrowed by opponent, patch, player,
     champion and what decided them. A row opens the whole game, to read, correct or delete it
     (specs/14-scrims.md, "Scrims (new screen)"). -->
<script lang="ts">
  import Icon from '../lib/Icon.svelte'
  import ScrimForm from '../lib/ScrimForm.svelte'
  import Wins from '../lib/Wins.svelte'
  import { commands, type DecidedBy, type ScrimForm as ScrimFormData, type ScrimView, type ScrimsView, type SideView } from '../lib/bindings'
  import { resultClass } from '../lib/result'
  import { DECIDED, inSentence, lostLine, when } from '../lib/scrims'
  import TeamColumn from './draft/TeamColumn.svelte'

  // The filters; empty means all.
  let them = $state('')
  let patch = $state('')
  let player = $state('')
  let champion = $state('')
  let decided = $state('')
  // All four, whatever the games have.
  const choices = Object.entries(DECIDED).map(([id, name]) => ({ id, name }))

  let list = $state.raw<ScrimsView | null>(null)
  let listError = $state<string | null>(null)
  let asked = 0

  /** Load the list with the filters as they are. Only the latest answer counts. */
  async function load() {
    const filter = { them: them || null, patch: patch || null, player: player || null, champion: champion || null, decided_by: (decided || null) as DecidedBy | null }
    const mine = ++asked
    try {
      const answer = await commands.scrimsIndex(filter)
      if (mine !== asked) return
      listError = null
      // Why a row didn't open was about the list as it was.
      openError = null
      // A filter for what no game has any more goes back to All, which loads again.
      let gone = false
      if (them && !answer.opponents.includes(them)) [them, gone] = ['', true]
      if (patch && !answer.patches.includes(patch)) [patch, gone] = ['', true]
      if (player && !answer.players.includes(player)) [player, gone] = ['', true]
      if (champion && !answer.champions.some((c) => c.id === champion)) [champion, gone] = ['', true]
      if (!gone) list = answer
    } catch (e) {
      if (mine === asked) listError = String(e)
    }
  }
  // Runs again whenever a filter changes.
  $effect(() => void load())

  // The opened game, and what is being done with it.
  let opened = $state.raw<ScrimView | null>(null)
  /** Why a row didn't open, and why the opened game couldn't be changed or deleted. */
  let openError = $state<string | null>(null)
  let gameError = $state<string | null>(null)
  let editing = $state(false)
  let asking = $state(false)
  /** A correction or a delete is under way. */
  let busy = $state(false)
  let turn = 0
  /** The row that opened the game, to go back to. */
  let from: HTMLElement | null = null

  async function open(id: string, row: HTMLElement) {
    const mine = ++turn
    openError = null
    // Opening it again would throw away what was typed.
    if (opened?.row.id === id) return
    try {
      const answer = await commands.scrimOpen(id)
      if (mine !== turn) return
      show(answer)
      from = row
    } catch (e) {
      if (mine === turn) openError = String(e)
    }
  }

  function show(game: ScrimView | null) {
    opened = game
    gameError = null
    editing = false
    asking = false
  }

  function close() {
    turn++
    show(null)
    from?.focus()
  }

  /** Before the opened game is typed into or asked about: an answer to a row pressed
   *  earlier would put another game in its place. */
  function stay() {
    turn++
  }

  /** Change or delete the opened game, then load the list again. */
  async function alter(command: () => Promise<ScrimView | null>) {
    // An answer to a row pressed before this would open another game over it.
    turn++
    busy = true
    gameError = null
    try {
      show(await command())
    } catch (e) {
      gameError = String(e)
    } finally {
      busy = false
      // Also after a failure: the game may be gone.
      void load()
    }
  }

  const change = (id: string, form: ScrimFormData) => alter(() => commands.scrimChange(id, form, new Date().toISOString()))
  const remove = (id: string) =>
    alter(async () => {
      await commands.scrimDelete(id)
      return null
    })

  const sides = (game: ScrimView): SideView[] => [game.blue, game.red]
  const result = (weWon: boolean | null) => (weWon === null ? 'No result' : weWon ? 'Won' : 'Lost')

  /** Give the keyboard to what has just appeared, which brings it into view too. */
  const focus = (node: HTMLElement) => node.focus()
</script>

{#snippet filter(label: string, value: string, set: (v: string) => void, options: { id: string; name: string }[])}
  <label>
    {label}
    <select bind:value={() => value, set}>
      <option value="">All</option>
      {#each options as o (o.id)}<option value={o.id}>{o.name}</option>{/each}
    </select>
  </label>
{/snippet}

{#snippet game(view: ScrimView)}
  {@const row = view.row}
  {@const entered = view.edit.form.games[0]}
  <div class="opened panel" role="group" aria-labelledby="opened-title">
    <div class="heading">
      <h2 id="opened-title" tabindex="-1" use:focus>{row.date} · {row.them} · Game {row.game}</h2>
      <span class="muted">{row.side} side · <span class={resultClass(row.we_won)}>{result(row.we_won)}</span>{entered.decided_by && ` · Decided by ${inSentence(entered.decided_by)}`}{view.edit.form.patch && ` · Patch ${view.edit.form.patch}`}</span>
      <button disabled={busy} onclick={close}>Close</button>
    </div>
    <div class="detail">
      <div class="draft">
        {#each sides(view) as side (side.side)}
          <TeamColumn team={side} name="{side.ours ? view.edit.us : row.them} · {side.side}" />
        {/each}
      </div>
      <div class="facts">
        <table>
          <thead>
            <tr><th scope="col">Role</th><th scope="col">Our player</th><th scope="col">Our champion</th><th scope="col">Their champion</th></tr>
          </thead>
          <tbody>
            {#each entered.ours as ours, i (ours.role)}
              <tr>
                <th scope="row">{ours.role}</th>
                <td>{ours.player || '–'}</td>
                <td>{ours.name}</td>
                <td>{entered.theirs[i]?.name}</td>
              </tr>
            {/each}
          </tbody>
        </table>
        {#if entered.note}<p class="note"><span class="muted">Note</span> {entered.note}</p>{/if}
        <ul class="log muted" aria-label="Log">
          {#each view.log as line, i (i)}<li>{line.what} by {line.by}, {when(line.at)}</li>{/each}
        </ul>
      </div>
    </div>
    {#if gameError}<p class="error" role="alert">{gameError}</p>{/if}
    {#if asking}
      <div class="actions" role="alert">
        <span>Delete this game? It moves to the folder “deleted”, where you can take it back.</span>
        <button class="action" disabled={busy} onclick={() => remove(row.id)}>Delete</button>
        <button disabled={busy} onclick={() => (asking = false)} use:focus>Cancel</button>
      </div>
    {:else}
      <div class="actions">
        <button class="action" disabled={busy} onclick={() => { stay(); editing = true }}>Change</button>
        <button disabled={busy} onclick={() => { stay(); asking = true }}>Delete</button>
      </div>
    {/if}
  </div>
{/snippet}

<section class="scrims">
  <div class="topbar">
    <h1>Scrims</h1>
    {#if list}
      <span class="counts">
        <strong>{list.games} {list.games === 1 ? 'game' : 'games'}</strong>
        {#if list.known_results}<span>Won <Wins won={list.wins} games={list.known_results} /></span>{/if}
      </span>
    {/if}
  </div>
  {#if list}
    <!-- Not in the line with the counts: those change width with each filter and would move them. -->
    <div class="filters">
      {@render filter('Opponent', them, (v) => (them = v), list.opponents.map((o) => ({ id: o, name: o })))}
      {@render filter('Patch', patch, (v) => (patch = v), list.patches.map((p) => ({ id: p, name: p })))}
      {@render filter('Player', player, (v) => (player = v), list.players.map((p) => ({ id: p, name: p })))}
      {@render filter('Champion', champion, (v) => (champion = v), list.champions)}
      {@render filter('Decided by', decided, (v) => (decided = v), choices)}
    </div>
    {@const lost = lostLine(list.lost)}
    {#if lost}<p class="muted">{lost}</p>{/if}
  {/if}

  {#if listError}<p class="error" role="alert">{listError}</p>{/if}
  {#if openError}<p class="error" role="alert">{openError}</p>{/if}

  {#if opened}
    {@const view = opened}
    {#key view.row.id}
      {#if editing}
        <ScrimForm
          title="Correct this game"
          view={view.edit}
          {busy}
          error={gameError}
          save="Save"
          onsave={(form) => change(view.row.id, form)}
          oncancel={() => (editing = false)}
        />
      {:else}
        {@render game(view)}
      {/if}
    {/key}
  {/if}

  {#if list}
    {#if list.rows.length}
      <ul class="games">
        {#each list.rows as row (row.id)}
          <li>
            <!-- Another game would throw away what was typed into the correction form. -->
            <button class:current={opened?.row.id === row.id} disabled={busy || editing} onclick={(e) => open(row.id, e.currentTarget)}>
              <span class="sr">{row.text}</span>
              <span class="cells" aria-hidden="true">
                <span>{row.date}</span>
                <span class="them">{row.them}</span>
                <span>G{row.game}</span>
                <span class={row.side.toLowerCase()}>{row.side}</span>
                <span class={resultClass(row.we_won)}>{result(row.we_won)}</span>
                <span class="picks">{#each row.ours as p (p.role)}<Icon name={p.champion} size={28} />{/each}</span>
                <span class="by muted">entered by {row.by}</span>
              </span>
            </button>
          </li>
        {/each}
      </ul>
    {:else if list.total}
      <p class="muted">No game matches.</p>
    {:else if !list.unreadable.length}
      <!-- With files that can't be read there may well be scrims. -->
      <p class="muted">No scrims yet. Draft one, then press Save as scrim on the Draft screen.</p>
    {/if}
    <p class="folder muted">The games are kept in {list.folder}</p>
    {#if list.unreadable.length}
      <div class="warning">
        <p>These files can't be read:</p>
        <ul>
          {#each list.unreadable as file (file)}<li>{file}</li>{/each}
        </ul>
      </div>
    {/if}
  {:else if !listError}
    <p class="muted">Loading…</p>
  {/if}
</section>

<style>
  .scrims { display: flex; flex-direction: column; gap: 14px; }
  .topbar, .filters { display: flex; align-items: center; gap: 12px 16px; flex-wrap: wrap; }
  .counts { display: flex; align-items: baseline; gap: 14px; }
  label { display: flex; align-items: center; gap: 6px; color: var(--muted); font-size: 13px; min-width: 0; }
  /* Narrow enough for the five to share a line in the smallest window. */
  select { max-width: 180px; }
  ul { list-style: none; margin: 0; padding: 0; }
  p { margin: 0; }
  .games { display: flex; flex-direction: column; gap: 6px; }
  /* The sentence for screen readers is placed against its row. */
  .games button { position: relative; display: block; width: 100%; padding: 7px 12px; text-align: left; border-color: var(--frame); }
  .games button.current { border-color: var(--gold); }
  .cells {
    display: grid; align-items: center; column-gap: 12px;
    grid-template-columns: 82px minmax(0, 1.2fr) 30px 36px 66px auto minmax(0, 1fr);
  }
  .them, .by { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .them { font-weight: 600; }
  .by { font-size: 12px; }
  .blue { color: var(--blue-side); }
  .red { color: var(--red-side); }
  .picks { display: flex; gap: 4px; }
  .opened { display: flex; flex-direction: column; gap: 14px; }
  .heading { display: flex; align-items: baseline; gap: 8px 14px; flex-wrap: wrap; }
  .heading button { margin-left: auto; }
  .detail { display: flex; flex-wrap: wrap; align-items: flex-start; gap: 18px 28px; }
  .draft { display: flex; gap: 18px; }
  .facts { flex: 1 1 340px; min-width: 0; display: flex; flex-direction: column; gap: 12px; overflow-wrap: anywhere; }
  table { border-collapse: collapse; width: 100%; }
  th, td { padding: 4px 10px 4px 0; text-align: left; vertical-align: top; font-weight: 400; }
  thead th, tbody th { color: var(--muted); font-size: 13px; }
  .log, .folder { font-size: 12px; overflow-wrap: anywhere; }
  .actions { display: flex; align-items: center; gap: 10px; flex-wrap: wrap; }
  .warning { padding-left: 10px; border-left: 2px solid var(--gold); color: var(--gold); font-size: 13px; overflow-wrap: anywhere; }
  .error { color: var(--red-side); }
</style>
