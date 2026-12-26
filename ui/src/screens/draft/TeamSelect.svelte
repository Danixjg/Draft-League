<!-- Choose one of the teams in the match data. -->
<script lang="ts">
  import type { TeamOption, TeamRef } from '../../lib/bindings'

  let {
    team,
    teams,
    not,
    none,
    onchoose,
  }: {
    team: TeamRef | null
    teams: TeamOption[]
    /** The other team of the draft, which can't be this one. */
    not?: string
    /** What choosing nobody is called, where that is possible. */
    none?: string
    onchoose: (team: TeamRef | null) => void
  } = $props()

  // A chosen team stays selectable when the match data doesn't have it.
  const missing = $derived(team && !teams.some((t) => t.id === team.id) ? team : null)

  function choose(id: string) {
    const t = teams.find((x) => x.id === id)
    onchoose(t ? { id: t.id, name: t.name } : null)
  }
</script>

<select value={team?.id ?? ''} disabled={!teams.length && !team} onchange={(e) => choose(e.currentTarget.value)}>
  {#if none || !team}<option value="" disabled={!none}>{none ?? '–'}</option>{/if}
  {#if missing}<option value={missing.id}>{missing.name}</option>{/if}
  {#each teams as t (t.id)}<option value={t.id} disabled={t.id === not}>{t.name}</option>{/each}
</select>
