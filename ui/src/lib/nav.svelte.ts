// Which screen is showing. The desktop app has one window and no addresses.
export type ScreenId = 'draft' | 'scout' | 'settings'

export const SCREENS: { id: ScreenId; label: string }[] = [
  { id: 'draft', label: 'Draft' },
  { id: 'scout', label: 'Scout' },
  { id: 'settings', label: 'Settings' },
]

let screen = $state<ScreenId>('draft')

export const nav = {
  get screen() {
    return screen
  },
  go(to: ScreenId) {
    screen = to
  },
}
