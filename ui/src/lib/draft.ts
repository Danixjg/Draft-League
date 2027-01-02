// Pure helpers for the Draft screen.
import type { DraftView, LockedView, SeriesView, SideView } from './bindings'

/** Champions already picked or banned (greyed out in the picker). */
export function takenChampions(blue: SideView, red: SideView, series: SeriesView | null = null): Set<string> {
  const out = new Set<string>()
  for (const side of [blue, red])
    for (const slot of [...side.bans, ...side.picks]) if (slot.champion) out.add(slot.champion)
  for (const l of series?.locked ?? []) out.add(l.champion)
  return out
}

/** "Game 2 of 3 · 1–0", or "Series over · …" once decided. A scrim says it is one. */
export function seriesLabel(s: SeriesView): string {
  const game = `${s.scrim ? 'Scrim game' : 'Game'} ${s.game} of ${s.best_of}`
  const head = s.over ? `${s.scrim ? 'Scrim' : 'Series'} over` : game
  return `${head} · ${s.wins}–${s.losses}`
}

/** Who has First Selection, before the first ban of a later game. */
export function firstSelection(s: SeriesView): string | null {
  if (s.we_choose === null) return null
  const [loser, first, rest] = s.we_choose ? ['We', 'we', 'they'] : ['They', 'they', 'we']
  return `${loser} lost the last game, so ${first} choose a side or the draft order, and ${rest} choose the other.`
}

export type LockedGame = { game: number; ours: LockedView[]; theirs: LockedView[] }

/** Locked champions grouped by the game they were played in. */
export function lockedByGame(locked: LockedView[]): LockedGame[] {
  const out: LockedGame[] = []
  for (const l of locked) {
    let g = out.find((x) => x.game === l.game)
    if (!g) out.push((g = { game: l.game, ours: [], theirs: [] }))
    ;(l.ours ? g.ours : g.theirs).push(l)
  }
  return out.sort((a, b) => a.game - b.game)
}

/** The heading over the suggestions: advice for us, a forecast for a known opponent. */
export function suggestionTitle(view: DraftView): string {
  if (!view.suggestions_for) return 'Draft complete'
  const what = view.turn?.kind === 'Ban' ? 'bans' : 'picks'
  const role = view.suggestion_role ? ` · ${view.suggestion_role}` : ''
  const known = view.opponent && !view.opponent.note
  if (known && view.suggestions_for !== view.our_side) return `Likely ${what} for ${view.opponent?.team.name}${role}`
  const side = view.suggestions_for === view.our_side ? (view.us?.team.name ?? view.suggestions_for) : view.suggestions_for
  return `Suggested ${what} for ${side}${role}`
}
