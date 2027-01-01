<!-- Settings: match data path, cache path, your name, the draft model and champion data. -->
<script lang="ts">
  import { onDestroy } from 'svelte'
  import { commands, events } from '../lib/bindings'
  import Results from '../lib/Results.svelte'
  import { settings } from '../lib/settingsStore.svelte'

  const form = settings.form()
  const view = $derived(form.view)
  let saving = $state(false)
  let error = $state<string | null>(null)
  let saved = $state(false)
  let downloading = $state(false)

  form.load().catch((e) => (error = String(e)))

  async function save() {
    saving = true
    saved = false
    error = null
    try {
      await form.save()
      saved = true
    } catch (e) {
      error = String(e)
    } finally {
      saving = false
    }
  }

  async function download() {
    downloading = true
    try {
      await commands.assetsDownload()
    } catch (e) {
      error = String(e)
      downloading = false
    }
  }
  const unlisten = events.sheetsReady.listen(() => {
    downloading = false
    form.refreshAssets().catch((e) => { if (!view) error = String(e) })
  })
  onDestroy(() => void unlisten.then((f) => f()))
</script>

<section class="settings">
  <h1>Settings</h1>
  {#if error}<p class="error">{error}</p>{/if}

  {#if view}
    <div class="panel">
      <h2>Folders and your name</h2>
      <label>
        GRID data (STL_DATA_DIR)
        <input disabled={saving} oninput={() => (saved = false)} bind:value={form.draft.dataDir} placeholder={view.data_dir.path || 'Path to stl-hackathon-2026-grid-starter'} />
      </label>
      <p class="hint" class:bad={!view.data_dir.ok}>
        {view.data_dir.path || 'Not set'} · {view.data_dir.explain}{#if view.data_dir.path && !view.data_dir.ok} · no lol/ folder here{/if}
      </p>
      <label>
        Cache (images, draft model)
        <input disabled={saving} oninput={() => (saved = false)} bind:value={form.draft.cacheDir} placeholder={view.cache_dir.path} />
      </label>
      <p class="hint">{view.cache_dir.path} · {view.cache_dir.explain}{#if !view.cache_dir.ok} · will be created{/if}</p>
      <label>
        Your name (for the scrims you enter)
        <input disabled={saving} oninput={() => (saved = false)} bind:value={form.draft.name} />
      </label>
      <div class="row">
        <button disabled={saving} onclick={save}>Save</button>
        {#if saved}<span class="muted small">Saved. The model was read again.</span>{/if}
        <span class="muted small">Leave a folder blank to use the default.</span>
      </div>
    </div>

    <div class="panel">
      <h2>Draft model</h2>
      {#if view.model.problem}
        <p class="bad">Not loaded: {view.model.problem}. Run <code>cargo setup</code> in the project folder{#if view.cache_dir.source === 'AppData'}, enter its <code>.cache</code> folder above{/if}, then press Save.</p>
      {:else}
        <p class="ok">Loaded</p>
      {/if}
      <p class="hint path">{view.model.path}</p>
      {#if view.model.results}<Results results={view.model.results} />{/if}
    </div>

    <div class="panel">
      <h2>Champion data</h2>
      <p>Patch {view.champion_data.patch} · {view.champion_data.champions} champions · {view.champion_data.sheets_cached} image sheets cached{#if view.champion_data.sheets_missing}, {view.champion_data.sheets_missing} missing{/if}</p>
      <div class="row">
        <button onclick={download} disabled={downloading}>{downloading ? 'Downloading…' : 'Download missing images'}</button>
      </div>
    </div>
  {:else if !error}
    <p class="muted">Loading…</p>
  {/if}
</section>

<style>
  .settings { display: flex; flex-direction: column; gap: 14px; max-width: 900px; }
  label { display: flex; flex-direction: column; gap: 4px; color: var(--muted); font-size: 13px; margin-top: 8px; }
  input { width: 100%; }
  p.ok, p.bad { margin: 6px 0 0; font-size: 13px; }
  .hint { margin: 2px 0 0; font-size: 12px; color: var(--muted); }
  .bad { color: var(--red-side); }
  .ok { color: var(--gold); }
  .row { display: flex; align-items: center; gap: 12px; margin-top: 10px; }
  .path { word-break: break-all; }
  code { font-size: 12px; }
  .small { font-size: 12px; }
  .error { color: var(--red-side); }
</style>
