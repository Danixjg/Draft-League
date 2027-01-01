// Pure helpers for scrims: what is left to save, correcting the form, and the times of a log.
import type { DecidedBy, LostBy, PickForm, Role, SeriesView } from './bindings'

/** What a coach can say decided a game, as worded and ordered in the lists. */
export const DECIDED: Record<DecidedBy, string> = {
  Draft: 'The draft',
  EarlyGame: 'The early game',
  Fight: 'A team fight',
  Mistake: 'One mistake',
}

/** A choice's words inside a sentence: "the draft". */
export function inSentence(by: DecidedBy): string {
  return DECIDED[by].charAt(0).toLowerCase() + DECIDED[by].slice(1)
}

/** How the lost games were lost, as one line; `null` when there is nothing to say. */
export function lostLine(lost: LostBy[]): string | null {
  if (!lost.length) return null
  const total = lost.reduce((sum, l) => sum + l.games, 0)
  const parts = lost.map((l) => `${l.by ? inSentence(l.by) : 'not entered'} ${l.games}`)
  return `Lost ${total}: ${parts.join(' · ')}`
}

/** "2", "2 and 4", "1, 2 and 3". */
function listed(numbers: number[]): string {
  const head = numbers.slice(0, -1).join(', ')
  const last = numbers.at(-1)
  return head ? `${head} and ${last}` : `${last}`
}

/** The text of the series bar's save button; `null` when there is nothing to save. */
export function saveLabel(s: SeriesView): string | null {
  if (!s.unsaved.length) return null
  if (!s.saved) return 'Save as scrim'
  return `Save ${s.unsaved.length > 1 ? 'games' : 'game'} ${listed(s.unsaved)}`
}

/** What ending the series would lose: finished games that aren't saved, and a drafted game
 *  without a result. `null` if nothing, or in an ordinary series of which no game was saved:
 *  a coach who saved one may have forgotten the scrim option. */
export function unsavedText(s: SeriesView): string | null {
  if (!s.scrim && !s.saved) return null
  const lost: string[] = []
  if (s.unsaved.length > 1) lost.push(`Games ${listed(s.unsaved)} aren't saved as scrims.`)
  else if (s.unsaved.length) lost.push(`Game ${s.unsaved[0]} isn't saved as a scrim.`)
  // The game on screen is drafted, but only a result (or Next game) makes it one to save.
  if (s.can_next) lost.push(`Game ${s.game} has no result yet. Press We won, We lost or Next game to keep it.`)
  return lost.join(' ') || null
}

/** The day on the coach's own calendar, `YYYY-MM-DD`: an evening scrim isn't tomorrow's. */
export function today(now: Date): string {
  const two = (n: number) => String(n).padStart(2, '0')
  return `${now.getFullYear()}-${two(now.getMonth() + 1)}-${two(now.getDate())}`
}

/** Give `role` that champion of the same team, and its old one to whoever had it.
 *  Players stay with their role. */
export function swapChampion(rows: PickForm[], role: Role, champion: string): PickForm[] {
  const mine = rows.find((r) => r.role === role)
  const other = rows.find((r) => r.champion === champion)
  if (!mine || !other) return rows
  return rows.map((r) => {
    const from = r === mine ? other : r === other ? mine : r
    return { ...r, champion: from.champion, name: from.name }
  })
}

/** A time from a game's log, in the coach's own zone and format. */
export function when(at: string): string {
  const time = new Date(at)
  // A file edited by hand may hold anything there.
  return Number.isNaN(time.getTime()) ? at : time.toLocaleString(undefined, { dateStyle: 'medium', timeStyle: 'short' })
}
