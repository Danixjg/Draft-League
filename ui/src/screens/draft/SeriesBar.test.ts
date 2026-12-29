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
function show(shown: SeriesView | null, onstart: (bestOf: number, scrim: boolean) => void = nothing) {
  // In the document, so ticking a box fires its change event.
  const target = document.body.appendChild(document.createElement('div'))
  app = mount(SeriesBar, { target, props: { series: shown, us: 'Cloud9', them: 'LYON', onstart, onnext: nothing, onend: nothing } })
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
  const bar = show(null, onstart)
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
