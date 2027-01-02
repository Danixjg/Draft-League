import { expect, it } from 'vitest'
import type { PickForm, SeriesView } from './bindings'
import { lostLine, saveLabel, swapChampion, today, unsavedText } from './scrims'

const series = (over: Partial<SeriesView>): SeriesView => ({
  game: 4, best_of: 5, wins: 2, losses: 1, locked: [], can_next: false, over: false, we_choose: null, chance: null,
  scrim: false, unsaved: [], saved: false,
  ...over,
})

it('names the save button after what is left to save', () => {
  expect(saveLabel(series({ unsaved: [] }))).toBeNull()
  expect(saveLabel(series({ unsaved: [1, 2, 3], saved: false }))).toBe('Save as scrim')
  expect(saveLabel(series({ unsaved: [4], saved: true }))).toBe('Save game 4')
  expect(saveLabel(series({ unsaved: [2, 4], saved: true }))).toBe('Save games 2 and 4')
})

it('says which games of a scrim would be lost', () => {
  expect(unsavedText(series({ scrim: true, unsaved: [2] }))).toBe("Game 2 isn't saved as a scrim.")
  expect(unsavedText(series({ scrim: true, unsaved: [1, 2, 3] }))).toBe("Games 1, 2 and 3 aren't saved as scrims.")
  expect(unsavedText(series({ scrim: true, unsaved: [] }))).toBeNull()
  expect(unsavedText(series({ scrim: false, unsaved: [1] }))).toBeNull()
})

it('says that a drafted game without a result would be lost too', () => {
  const third = "Game 3 has no result yet. Press We won, We lost or Next game to keep it."
  const on = { scrim: true, game: 3, can_next: true }
  expect(unsavedText(series({ ...on, unsaved: [] }))).toBe(third)
  expect(unsavedText(series({ ...on, unsaved: [1, 2] }))).toBe(`Games 1 and 2 aren't saved as scrims. ${third}`)
})

it('asks about an ordinary series only once a game of it is saved', () => {
  expect(unsavedText(series({ saved: true, unsaved: [2] }))).toBe("Game 2 isn't saved as a scrim.")
  expect(unsavedText(series({ saved: true, unsaved: [], game: 2, can_next: true }))).toContain('Game 2 has no result yet.')
  expect(unsavedText(series({ saved: true, unsaved: [] }))).toBeNull()
  expect(unsavedText(series({ saved: false, unsaved: [1], game: 2, can_next: true }))).toBeNull()
})

it('says how the games were lost', () => {
  expect(lostLine([{ by: 'Draft', games: 2 }, { by: 'Mistake', games: 1 }, { by: null, games: 2 }]))
    .toBe('Lost 5: the draft 2 · one mistake 1 · not entered 2')
  expect(lostLine([])).toBeNull()
})

it("takes today from the coach's own calendar", () => {
  expect(today(new Date(2026, 11, 29, 23, 30))).toBe('2026-12-29')
  expect(today(new Date(2027, 0, 5, 0, 10))).toBe('2027-01-05')
})

it('swaps two champions and leaves the players with their role', () => {
  const rows: PickForm[] = [
    { role: 'Top', champion: 'Gnar', name: 'Gnar', player: 'Player A' },
    { role: 'Mid', champion: 'Azir', name: 'Azir', player: 'Player C' },
  ]
  expect(swapChampion(rows, 'Top', 'Azir')).toEqual([
    { role: 'Top', champion: 'Azir', name: 'Azir', player: 'Player A' },
    { role: 'Mid', champion: 'Gnar', name: 'Gnar', player: 'Player C' },
  ])
  expect(rows[0].champion).toBe('Gnar')
})
