<!-- About, in the web version in place of Settings: what this is, how good the
     suggestions are, and whose data it shows. -->
<script lang="ts">
  import { commands, type ModelStatus, type ScoutIndex } from '../lib/bindings'

  let model = $state<ModelStatus | null>(null)
  let index = $state<ScoutIndex | null>(null)
  let error = $state<string | null>(null)

  Promise.all([commands.modelStatus(), commands.scoutIndex()])
    .then(([m, i]) => ([model, index] = [m, i]))
    .catch((e) => (error = String(e)))
</script>

<section class="about">
  <h1>About</h1>
  {#if error}<p class="error">{error}</p>{/if}

  <div class="panel">
    <h2>What this is</h2>
    <p>Breaking League helps a coach prepare a Fearless Draft series against a chosen team. This page is the desktop app itself, running in your browser. Nothing you enter is sent anywhere, and your draft is kept in this browser for your next visit.</p>
    <p><a href="https://github.com/Danixjg/Draft-League" target="_blank" rel="noreferrer">Source code and desktop app</a></p>
  </div>

  {#if model?.metrics.length}
    <div class="panel">
      <h2>How good the suggestions are</h2>
      <p>Measured on real games that were kept out of training.</p>
      <ul>
        {#each model.metrics as line (line)}<li>{line}</li>{/each}
      </ul>
    </div>
  {/if}

  {#if index}
    <div class="panel">
      <h2>Match data</h2>
      <p>{index.status.games.toLocaleString('en')} professional games of {index.teams.length} teams: {index.events.join(', ')}.</p>
      <p class="muted">Match data © GRID eSports GmbH and Riot Games, Inc., provided by Cloud9 for the Sky's The Limit hackathon and used under its licence. Please don't copy it.</p>
    </div>
  {/if}
</section>

<style>
  .about { display: flex; flex-direction: column; gap: 14px; max-width: 900px; font-size: 14px; line-height: 1.5; }
  p { margin: 8px 0 0; }
  ul { margin: 8px 0 0; padding-left: 18px; }
  a { color: var(--gold-bright); }
  .error { color: var(--red-side); }
</style>
