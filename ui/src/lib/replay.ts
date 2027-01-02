// Pure helpers for the Replay screen.
import type { ActionKind, ReplayChoice, ReplayGame, ReplayOption } from './bindings'

/** How many suggestions a turn shows. */
const SHOWN = 5

export function seriesOf(all: ReplayOption[], team: string): ReplayOption[] {
  return all.filter((s) => s.teams.some((t) => t.id === team))
}

/** "2026-10-03 · 1–3 against LYON · LCS - Split 3 2026", from `team`'s side. */
export function optionLabel(s: ReplayOption, team: string): string {
  const us = s.teams[0].id === team ? 0 : 1
  return `${s.date} · ${s.wins[us]}–${s.wins[1 - us]} against ${s.teams[1 - us].name} · ${s.event}`
}

const ENDINGS = new Map([['one', 'st'], ['two', 'nd'], ['few', 'rd'], ['other', 'th']])
const rules = new Intl.PluralRules('en', { type: 'ordinal' })
const ordinal = (n: number) => `${n}${ENDINGS.get(rules.select(n))}`

/** "LYON picked Azir: 2nd in our list, 1st for Mid." */
export function choiceLine(c: ReplayChoice, kind: ActionKind, names: { us: string; them: string }): string {
  const who = c.ours ? names.us : names.them
  if (c.place === null) return `${who} lost this ban.`
  const head = `${who} ${kind === 'Ban' ? 'banned' : 'picked'} ${c.name}: ${ordinal(c.place)} in our list`
  if (!c.role) return `${head}.`
  if (c.place_in_role === null) return `${head}. Nobody had played it as ${c.role} before.`
  return `${head}, ${ordinal(c.place_in_role)} for ${c.role}.`
}

/** Whether a choice was among our five suggestions, or among the five for its role. */
export type Mark = 'five' | 'role' | 'neither' | 'none'

export function mark(c: ReplayChoice): Mark {
  if (c.place === null) return 'none'
  if (c.place <= SHOWN) return 'five'
  return c.place_in_role !== null && c.place_in_role <= SHOWN ? 'role' : 'neither'
}

export type Position = { game: number; turn: number }

/** One turn on or back, into the next or last game; `null` at either end of the series. */
export function step(games: ReplayGame[], at: Position, by: 1 | -1): Position | null {
  const turn = at.turn + by
  if (games[at.game].turns[turn]) return { game: at.game, turn }
  const game = at.game + by
  if (!games[game]) return null
  return { game, turn: by > 0 ? 0 : games[game].turns.length - 1 }
}
