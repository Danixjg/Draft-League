import { describe, expect, it } from 'vitest'
import type { ReplayChoice, ReplayGame, ReplayOption } from './bindings'
import { choiceLine, mark, optionLabel, seriesOf, step } from './replay'

const choice = (over: Partial<ReplayChoice> = {}): ReplayChoice => ({
  ours: false, champion: 'Azir', name: 'Azir', place: 2, role: 'Mid', place_in_role: 1, ...over,
})
const ban = (over: Partial<ReplayChoice> = {}) => choice({ role: null, place_in_role: null, ...over })

describe('choiceLine', () => {
  const names = { us: 'Cloud9', them: 'LYON' }
  it('says who chose what and where it was in our lists', () => {
    expect(choiceLine(choice(), 'Pick', names)).toBe('LYON picked Azir: 2nd in our list, 1st for Mid.')
    expect(choiceLine(ban({ ours: true, place: 13 }), 'Ban', names)).toBe('Cloud9 banned Azir: 13th in our list.')
  })
  it('admits a pick nobody had played there', () => {
    expect(choiceLine(choice({ place: 101, place_in_role: null }), 'Pick', names)).toBe(
      'LYON picked Azir: 101st in our list. Nobody had played it as Mid before.',
    )
  })
  it('has no place for a lost ban', () => {
    expect(choiceLine(ban({ champion: null, name: 'No ban', place: null }), 'Ban', names)).toBe('LYON lost this ban.')
  })
})

it('marks a choice as in our five, in our five for its role, or neither', () => {
  expect(mark(choice({ place: 5 }))).toBe('five')
  expect(mark(choice({ place: 6, place_in_role: 5 }))).toBe('role')
  expect(mark(choice({ place: 6, place_in_role: 6 }))).toBe('neither')
  expect(mark(ban({ place: 6 }))).toBe('neither')
  expect(mark(ban({ champion: null, place: null }))).toBe('none')
})

describe('step', () => {
  const games = [{ turns: [1, 2, 3] }, { turns: [1, 2] }] as unknown as ReplayGame[]
  it('goes on to the next game, back to the last, and stops at both ends', () => {
    expect(step(games, { game: 0, turn: 1 }, 1)).toEqual({ game: 0, turn: 2 })
    expect(step(games, { game: 0, turn: 2 }, 1)).toEqual({ game: 1, turn: 0 })
    expect(step(games, { game: 1, turn: 0 }, -1)).toEqual({ game: 0, turn: 2 })
    expect(step(games, { game: 1, turn: 1 }, 1)).toBeNull()
    expect(step(games, { game: 0, turn: 0 }, -1)).toBeNull()
  })
})

it('lists a team’s series from its side', () => {
  const option = (id: string, a: string, b: string): ReplayOption => ({
    id, event: 'LCS', date: '2026-10-03', wins: [3, 1], teams: [{ id: a, name: a }, { id: b, name: b }],
  })
  const all = [option('1', 'LYON', 'C9'), option('2', 'LYON', 'TL'), option('3', 'C9', 'TL')]
  expect(seriesOf(all, 'C9').map((s) => s.id)).toEqual(['1', '3'])
  expect(optionLabel(all[0], 'C9')).toBe('2026-10-03 · 1–3 against LYON · LCS')
  expect(optionLabel(all[2], 'C9')).toBe('2026-10-03 · 3–1 against TL · LCS')
})
