import { describe, expect, it } from 'vitest'
import type { Best, Side, SwingStory } from './bindings'
import { clock, curve, earlyLine, loserLine, swingLines } from './story'

const name = (s: Side) => (s === 'Blue' ? 'Team Y' : 'Team X')

const swing = (over: Partial<SwingStory> = {}): SwingStory => ({
  from: 1460, to: 1530, gained: 'Red', deaths: [4, 1],
  objectives: [{ side: 'Red', what: 'Baron', count: 1 }, { side: 'Red', what: 'Tower', count: 2 }],
  lead: [4100, -300], first_death: { side: 'Blue', name: 'Vi' }, ...over,
})

it('writes a time as a game clock', () => {
  expect([clock(1450), clock(2020), clock(605), clock(0)]).toEqual(['24:10', '33:40', '10:05', '0:00'])
})

it('says how the loser had been doing', () => {
  const line = (best: Best | null) => loserLine({ side: 'Blue', best }, name)
  expect(line(null)).toBe('Never ahead after 10:00. Team Y was level or behind from then to the end.')
  expect(line({ at: 1050, gold: 1200, wins_of_ten: null }))
    .toBe("Was ahead at times. Team Y's best chance after 10:00 was a lead of 1,200 gold at 17:30.")
  expect(line({ at: 1450, gold: 4100, wins_of_ten: 8 }))
    .toBe('Lost from ahead. Team Y was 4,100 gold ahead at 24:10. Teams that far ahead at that point win about 8 of 10 games.')
  expect(line({ at: 1450, gold: 9000, wins_of_ten: 10 })).toContain('win nearly every game.')
})

it('says who led at 15:00', () => {
  expect(earlyLine(1900, name)).toBe('At 15:00: Team Y 1,900 ahead')
  expect(earlyLine(-300, name)).toBe('At 15:00: Team X 300 ahead')
  expect(earlyLine(0, name)).toBe('At 15:00: level')
})

describe('swingLines', () => {
  it('says what happened and what it did to the lead', () => {
    expect(swingLines(swing(), name)).toEqual([
      'Team Y lost 4 · Team X lost 1 · Baron and 2 towers for Team X',
      'Team Y 4,100 ahead, then 300 behind · First to die: Vi (Team Y)',
    ])
  })

  it('tells the lead of the team that was ahead before, or from level of the one ahead after', () => {
    const lead = (before: number, after: number) =>
      swingLines(swing({ deaths: [0, 0], objectives: [], first_death: null, lead: [before, after] }), name)
    expect(lead(-2000, -5100)).toEqual(['Team X 2,000 ahead, then 5,100 ahead'])
    expect(lead(0, -3000)).toEqual(['Team X level, then 3,000 ahead'])
    expect(lead(1500, 0)).toEqual(['Team Y 1,500 ahead, then level'])
  })

  it('leaves out what did not happen and counts each side’s objectives', () => {
    const [first] = swingLines(swing({
      deaths: [0, 2],
      objectives: [
        { side: 'Red', what: 'ElderDragon', count: 1 },
        { side: 'Red', what: 'Inhibitor', count: 2 },
        { side: 'Red', what: 'Tower', count: 1 },
        { side: 'Blue', what: 'Dragon', count: 1 },
        { side: 'Blue', what: 'RiftHerald', count: 1 },
      ],
    }), name)
    expect(first).toBe('Team X lost 2 · Elder Dragon, 2 inhibitors and 1 tower for Team X · 1 dragon and Rift Herald for Team Y')
  })
})

describe('curve', () => {
  const points = (path: string) => [...path.matchAll(/(-?[\d.]+),(-?[\d.]+)/g)].map((m) => [Number(m[1]), Number(m[2])])

  it('keeps each side on its side of the line of 0', () => {
    const { blue, red } = curve([0, 100, -100], 200, 100)
    expect(blue.endsWith('Z') && red.endsWith('Z')).toBe(true)
    expect(points(blue).every(([, y]) => y <= 50)).toBe(true)
    expect(points(red).every(([, y]) => y >= 50)).toBe(true)
    // Where the lead changes hands, halfway between the last two readings.
    expect(points(blue)).toContainEqual([150, 50])
    expect(points(red)).toContainEqual([150, 50])
    // One scale for both.
    expect(points(blue)).toContainEqual([100, 0])
    expect(points(red)).toContainEqual([200, 100])
  })

  it('is flat without any lead', () => {
    const { blue, red } = curve([0, 0, 0], 200, 100)
    expect(blue + red).not.toContain('NaN')
    expect([...points(blue), ...points(red)].every(([, y]) => y === 50)).toBe(true)
  })
})
