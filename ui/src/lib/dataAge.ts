// How old the match data is, to tell when the suggestions fall behind what teams play.

/** From this age on the data is called old (specs/03-draft.md says why). */
export const OLD_AFTER_DAYS = 14

const DAY_MS = 86_400_000

/** `latest` is `DraftView.latest_game`: the day of the latest match, counted from 1970-01-01. */
export function dataAge(latest: number, now: Date): { date: string; days: number; old: boolean } {
  const today = Date.UTC(now.getFullYear(), now.getMonth(), now.getDate()) / DAY_MS
  const days = today - latest
  return { date: new Date(latest * DAY_MS).toISOString().slice(0, 10), days, old: days >= OLD_AFTER_DAYS }
}
