import { describe, expect, it } from 'vitest'
import { dataAge, OLD_AFTER_DAYS } from './dataAge'

/** 2026-10-12 as `DraftView.latest_game` gives it. */
const october12 = Date.UTC(2026, 9, 12) / 86_400_000
/** That many days after it, at some hour of the coach's own day. */
const after = (days: number, hour = 12) => new Date(2026, 9, 12 + days, hour)

describe('dataAge', () => {
  it('counts the days since the latest match', () => {
    expect(dataAge(october12, after(77))).toEqual({ date: '2026-10-12', days: 77, old: true })
  })
  it('is old from two weeks on', () => {
    expect(OLD_AFTER_DAYS).toBe(14)
    expect(dataAge(october12, after(13)).old).toBe(false)
    expect(dataAge(october12, after(14)).old).toBe(true)
  })
  it('goes by the calendar where the coach is, at any hour', () => {
    expect(dataAge(october12, after(14, 0)).days).toBe(14)
    expect(dataAge(october12, after(14, 23)).days).toBe(14)
  })
  it('is not old when the clock is behind the matches', () => {
    expect(dataAge(october12, after(-1)).old).toBe(false)
  })
})
