// @vitest-environment jsdom
import { flushSync, mount, unmount } from 'svelte'
import { afterEach, expect, it, vi } from 'vitest'
import type { SeriesView } from '../../lib/bindings'
import SeriesBar from './SeriesBar.svelte'

vi.mock('../../lib/iconStore.svelte', () => ({ iconStore: () => ({ lookup: { index: null, sheets: {} }, load() {} }) }))

const series: SeriesView = {
  game: 2, best_of: 3, wins: 1, losses: 0, locked: [], can_next: false, over: false, we_choose: null, scrim: false, unsaved: [], saved: false,
  chance: { percent: 64, text: 'Cloud9 win this series about 64 times in 100.' },
}

let app: ReturnType<typeof mount> | null = null
afterEach(() => {
  if (app) unmount(app)
  app = null
  document.body.replaceChildren()
})
const nothing = () => {}
function show(shown: SeriesView | null, on: Partial<Record<'onstart' | 'onend' | 'onreset' | 'onscrim', (...args: any[]) => void>> = {}) {
  // In the document, so ticking a box fires its change event.
  const target = document.body.appendChild(document.createElement('div'))
  const handlers = { onstart: nothing, onnext: nothing, onend: nothing, onreset: nothing, onscrim: nothing, ...on }
  app = mount(SeriesBar, { target, props: { series: shown, us: 'Cloud9', them: 'LYON', ...handlers } })
  flushSync()
  return target
}
const render = (over: Partial<SeriesView> = {}) => show({ ...series, ...over })
const text = (el: Element | null) => el?.textContent?.replace(/\s+/g, ' ').trim()

it('shows how likely each team is to win the series', () => {
  const chance = render().querySelector('.chance')!
  expect(chance.getAttribute('title')).toBe('Cloud9 win this series about 64 times in 100.')
  expect(text(chance.querySelector('.sr'))).toBe('Cloud9 win this series about 64 times in 100.')
  expect(text(chance.querySelector('[aria-hidden]'))).toBe('To win the series: Cloud9 64% 36% LYON')
  expect(chance.querySelector<HTMLElement>('.ours')!.style.width).toBe('64%')
})

it('has no chance to show for an unknown team or a decided series', () => {
  expect(render({ chance: null }).querySelector('.chance')).toBeNull()
})

function start(tick: boolean) {
  const onstart = vi.fn()
  const bar = show(null, { onstart })
  const label = [...bar.querySelectorAll('label')].find((l) => text(l) === 'Scrim: play every game')!
  if (tick) label.querySelector('input')!.click()
  flushSync()
  ;[...bar.querySelectorAll('button')].find((b) => text(b) === 'Start')!.click()
  return onstart
}

it('starts a scrim when the box is ticked', () => {
  expect(start(true)).toHaveBeenCalledWith(3, true)
})

it('starts an ordinary series otherwise', () => {
  expect(start(false)).toHaveBeenCalledWith(3, false)
})

it('ends a scrim by that name', () => {
  const last = [...render({ scrim: true }).querySelectorAll('button')].at(-1)!
  expect(text(last)).toBe('End scrim')
})

const button = (el: Element, name: string) => [...el.querySelectorAll('button')].find((b) => text(b) === name)
function press(el: Element, name: string) {
  button(el, name)!.click()
  flushSync()
}

it('offers to save the games that are left', () => {
  const onscrim = vi.fn()
  press(show({ ...series, unsaved: [1] }, { onscrim }), 'Save as scrim')
  expect(onscrim).toHaveBeenCalled()
})

it('offers nothing to save when every game is saved', () => {
  expect([...render({ saved: true }).querySelectorAll('button')].some((b) => text(b)!.startsWith('Save'))).toBe(false)
})

function endScrim() {
  const on = { onend: vi.fn(), onscrim: vi.fn() }
  const bar = show({ ...series, scrim: true, unsaved: [2], saved: true }, on)
  press(bar, 'End scrim')
  expect(on.onend).not.toHaveBeenCalled()
  expect(text(bar.querySelector('.ask'))).toContain("Game 2 isn't saved as a scrim.")
  return { bar, ...on }
}

it('asks before ending a scrim with unsaved games', () => {
  const { bar, onend } = endScrim()
  press(bar, 'End anyway')
  expect(onend).toHaveBeenCalled()
  expect(bar.querySelector('.ask')).toBeNull()
})

it('opens the form from the question', () => {
  const { bar, onend, onscrim } = endScrim()
  press(bar, 'Save')
  expect(onscrim).toHaveBeenCalled()
  expect(onend).not.toHaveBeenCalled()
  expect(bar.querySelector('.ask')).toBeNull()
})

it('keeps the scrim when the question is cancelled', () => {
  const { bar, onend } = endScrim()
  press(bar, 'Cancel')
  expect(onend).not.toHaveBeenCalled()
  expect(bar.querySelector('.ask')).toBeNull()
})

it('ends an ordinary series with unsaved games at once', () => {
  const onend = vi.fn()
  press(show({ ...series, unsaved: [1] }, { onend }), 'End series')
  expect(onend).toHaveBeenCalled()
})

it('asks without offering to save when only a game without a result would be lost', () => {
  const onend = vi.fn()
  const bar = show({ ...series, scrim: true, game: 3, can_next: true, saved: true }, { onend })
  press(bar, 'End scrim')
  expect(onend).not.toHaveBeenCalled()
  const ask = bar.querySelector('.ask')!
  expect(text(ask)).toContain('Game 3 has no result yet. Press We won, We lost or Next game to keep it.')
  expect(button(ask, 'Save')).toBeUndefined()
  expect(button(ask, 'Cancel')).toBeDefined()
  press(ask, 'End anyway')
  expect(onend).toHaveBeenCalled()
})

it('asks before ending an ordinary series with a saved and an unsaved game', () => {
  const onend = vi.fn()
  const bar = show({ ...series, unsaved: [2], saved: true }, { onend })
  press(bar, 'End series')
  expect(onend).not.toHaveBeenCalled()
  expect(button(bar.querySelector('.ask')!, 'Save')).toBeDefined()
})

it('keeps the buttons that end a game together, and colours winning and losing', () => {
  const buttons = [...render({ can_next: true }).querySelectorAll('.finish button')]
  expect(buttons.map(text)).toEqual(['We won', 'We lost', 'Next game', 'End series'])
  expect(buttons.map((b) => b.className.match(/result-\w+/)?.[0])).toEqual(['result-won', 'result-lost', undefined, undefined])
})

it('keeps the locked champions of both teams beside the name of their game', () => {
  const locked = ['Ahri', 'Jinx'].map((c, i) => ({ champion: c, name: c, game: 1, ours: i === 0 }))
  const game = render({ locked }).querySelector('.locked .game')!
  expect([...game.children].map((el) => el.classList[0])).toEqual(['name', 'teams'])
  // In one box, so that a row that moves down starts where the one above it does.
  expect([...game.querySelectorAll('.teams > .team > span')].map((el) => el.getAttribute('title'))).toEqual(['Ahri', 'Jinx'])
})
