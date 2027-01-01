// Which screen is showing. It is also the address (`#scout`), so Back and reload work.
import { WEB } from './web'

export type ScreenId = 'draft' | 'scout' | 'scrims' | 'replay' | 'settings' | 'about'

export const SCREENS: { id: ScreenId; label: string }[] = [
  { id: 'draft', label: 'Draft' },
  { id: 'scout', label: 'Scout' },
  // The web version can't save games, so it has none to show.
  ...(WEB ? [] : [{ id: 'scrims', label: 'Scrims' } as const]),
  { id: 'replay', label: 'Replay' },
  // The web version has no folders to set.
  WEB ? { id: 'about', label: 'About' } : { id: 'settings', label: 'Settings' },
]

const current = (): ScreenId => SCREENS.find((s) => `#${s.id}` === location.hash)?.id ?? 'draft'

let screen = $state<ScreenId>(current())
addEventListener('hashchange', () => (screen = current()))

export const nav = {
  get screen() {
    return screen
  },
  go(to: ScreenId) {
    location.hash = to
    screen = to
  },
}
