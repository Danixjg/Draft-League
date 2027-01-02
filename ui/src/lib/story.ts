// How a game went, worded and drawn for Replay. The facts come from Rust
// (crates/views/src/game_story.rs).
import type { Loser, Side, SwingStory, Taken, TakenCount } from './bindings'

type Name = (side: Side) => string

const number = (n: number) => n.toLocaleString('en')
const other = (side: Side): Side => (side === 'Blue' ? 'Red' : 'Blue')

export const clock = (seconds: number) => `${Math.floor(seconds / 60)}:${String(seconds % 60).padStart(2, '0')}`

export function loserLine(l: Loser, name: Name): string {
  const team = name(l.side)
  if (!l.best) return `Never ahead after 10:00. ${team} was level or behind from then to the end.`
  const { at, gold, wins_of_ten } = l.best
  if (wins_of_ten === null) return `Was ahead at times. ${team}'s best chance after 10:00 was a lead of ${number(gold)} gold at ${clock(at)}.`
  const often = wins_of_ten >= 10 ? 'nearly every game' : `about ${wins_of_ten} of 10 games`
  return `Lost from ahead. ${team} was ${number(gold)} gold ahead at ${clock(at)}. Teams that far ahead at that point win ${often}.`
}

/** `lead` is blue's, as everywhere here. */
export function earlyLine(lead: number, name: Name): string {
  if (lead === 0) return 'At 15:00: level'
  return `At 15:00: ${name(lead > 0 ? 'Blue' : 'Red')} ${number(Math.abs(lead))} ahead`
}

// Only what a game can have several of is always counted.
const OBJECTIVES: Record<Taken, { one: string; many: string }> = {
  Baron: { one: 'Baron', many: 'Barons' },
  ElderDragon: { one: 'Elder Dragon', many: 'Elder Dragons' },
  Dragon: { one: '1 dragon', many: 'dragons' },
  Atakhan: { one: 'Atakhan', many: 'Atakhans' },
  RiftHerald: { one: 'Rift Herald', many: 'Rift Heralds' },
  Inhibitor: { one: '1 inhibitor', many: 'inhibitors' },
  Tower: { one: '1 tower', many: 'towers' },
}

const taken = (t: TakenCount) => (t.count === 1 ? OBJECTIVES[t.what].one : `${t.count} ${OBJECTIVES[t.what].many}`)
const list = (words: string[]) => (words.length < 2 ? words.join('') : `${words.slice(0, -1).join(', ')} and ${words.at(-1)}`)

/** What happened in a swing, then what it did to the lead. */
export function swingLines(s: SwingStory, name: Name): string[] {
  const deaths = (['Blue', 'Red'] as const).flatMap((side, i) => (s.deaths[i] ? [`${name(side)} lost ${s.deaths[i]}`] : []))
  const objectives = [s.gained, other(s.gained)].flatMap((side) => {
    const words = s.objectives.filter((o) => o.side === side).map(taken)
    return words.length ? [`${list(words)} for ${name(side)}`] : []
  })

  const [before, after] = s.lead
  // The team that was ahead before; from level, the one ahead after.
  const told: Side = (before || after) >= 0 ? 'Blue' : 'Red'
  const sign = told === 'Blue' ? 1 : -1
  const standing = (lead: number) => (lead === 0 ? 'level' : `${number(Math.abs(lead))} ${lead * sign > 0 ? 'ahead' : 'behind'}`)
  const first = s.first_death ? [`First to die: ${s.first_death.name} (${name(s.first_death.side)})`] : []
  const lines = [
    [...deaths, ...objectives],
    [`${name(told)} ${standing(before)}, then ${standing(after)}`, ...first],
  ]
  return lines.filter((parts) => parts.length).map((parts) => parts.join(' · '))
}

/** The lead as two areas around the line of 0: blue's above it, red's below, on one scale. */
export function curve(lead: number[], width: number, height: number): { blue: string; red: string } {
  const zero = height / 2
  const most = Math.max(0, ...lead.map(Math.abs))
  const scale = most ? zero / most : 0
  const across = width / Math.max(1, lead.length - 1)

  const points: [number, number][] = []
  lead.forEach((gold, i) => {
    points.push([i * across, gold])
    const next = lead[i + 1]
    // Where the lead changes hands both areas touch the line, so neither leans over.
    if (next !== undefined && gold * next < 0) points.push([(i + gold / (gold - next)) * across, 0])
  })

  const round = (n: number) => Math.round(n * 100) / 100
  const area = (keep: (gold: number) => number) => {
    const edge = points.map(([x, gold]) => `L${round(x)},${round(zero - keep(gold) * scale)}`).join('')
    return `M0,${zero}${edge}L${width},${zero}Z`
  }
  return { blue: area((gold) => Math.max(gold, 0)), red: area((gold) => Math.min(gold, 0)) }
}
