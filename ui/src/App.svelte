<script lang="ts">
  import { settings } from './lib/settingsStore.svelte'
  import { commands } from './lib/bindings'
  import { describe, RIOT_NOTICE } from './lib/appInfo'
  import { nav, SCREENS } from './lib/nav.svelte'
  import Draft from './screens/Draft.svelte'
  import Scout from './screens/Scout.svelte'
  import Scrims from './screens/Scrims.svelte'
  import Replay from './screens/Replay.svelte'
  import Settings from './screens/Settings.svelte'
  import About from './screens/About.svelte'

  let status = $state('Starting…')
  let failed = $state<string | null>(null)

  commands
    .appInfo()
    .then((info) => (status = describe(info)))
    .catch((err) => {
      status = ''
      failed = String(err)
    })
  void settings.refreshModel()
</script>

<div class="shell">
  <header>
    <span class="brand">Breaking League</span>
    <nav aria-label="Screens">
      {#each SCREENS as s (s.id)}
        <button class="tab" class:active={nav.screen === s.id} aria-current={nav.screen === s.id ? 'page' : undefined} onclick={() => nav.go(s.id)}>
          {s.label}
        </button>
      {/each}
    </nav>
    <span class="status" title={status}>{status}</span>
  </header>

  {#if settings.banner && !failed}
    <p class="model-banner" role="status">
      {settings.banner}
      <button class="link" onclick={() => nav.go('settings')}>Open Settings</button>
    </p>
  {/if}

  <main>
    {#if failed}
      <p>Breaking League could not start: {failed}</p>
    {:else if nav.screen === 'draft'}
      <Draft />
    {:else if nav.screen === 'scout'}
      <Scout />
    {:else if nav.screen === 'scrims'}
      <Scrims />
    {:else if nav.screen === 'replay'}
      <Replay />
    {:else if nav.screen === 'about'}
      <About />
    {:else}
      <Settings />
    {/if}
  </main>

  <footer>{RIOT_NOTICE}</footer>
</div>

<style>
  .shell { display: flex; flex-direction: column; height: 100vh; }
  header {
    display: flex; align-items: stretch; gap: 28px; padding: 0 28px; height: 56px; flex: none;
    border-bottom: 1px solid var(--frame);
    background: linear-gradient(180deg, #0a1428 0%, #010a13 100%);
  }
  .brand {
    align-self: center; color: var(--gold); font-family: var(--heading-font); font-weight: 700;
    font-size: 17px; letter-spacing: 0.08em; text-transform: uppercase; white-space: nowrap;
  }
  nav { display: flex; gap: 2px; }
  .tab {
    background: none; border: none; border-bottom: 2px solid transparent; padding: 0 14px;
    color: var(--muted); font-family: var(--heading-font); font-weight: 600; font-size: 13px;
    letter-spacing: 0.08em; text-transform: uppercase;
  }
  .tab:hover:not(:disabled) { color: var(--text); border-color: transparent; border-bottom-color: var(--frame-strong); }
  .tab.active { color: var(--gold-bright); border-bottom-color: var(--gold); }
  .status {
    align-self: center; margin-left: auto; color: var(--muted); font-size: 12px;
    overflow: hidden; text-overflow: ellipsis; white-space: nowrap; min-width: 0;
  }
  /* Relative, or the sentences for screen readers far down a screen would make the window
     scroll as well. */
  main { position: relative; flex: 1; padding: 22px 28px; overflow: auto; }
  .model-banner {
    margin: 0; padding: 8px 28px; font-size: 12px; color: var(--gold);
    border-bottom: 1px solid var(--frame); background: rgba(200, 155, 60, 0.08);
  }
  .link { background: none; border: none; padding: 0 0 0 8px; color: var(--gold-bright); text-decoration: underline; cursor: pointer; }
  footer { padding: 12px 28px; font-size: 11px; color: var(--muted); border-top: 1px solid var(--frame); }
  /* Phones: the page scrolls as a whole. */
  @media (max-width: 700px) {
    .shell { height: auto; min-height: 100vh; }
    header { flex-wrap: wrap; gap: 0; padding: 10px 14px 0; height: auto; }
    .brand { width: 100%; }
    .tab { padding: 10px 14px; }
    .status { display: none; }
    main { padding: 14px; overflow: visible; }
  }
</style>
