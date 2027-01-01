// @vitest-environment jsdom
import { afterEach, describe, expect, it, vi } from 'vitest'

async function fresh(hash: string, mode = 'test') {
  vi.resetModules()
  vi.stubEnv('MODE', mode)
  location.hash = hash
  return import('./nav.svelte')
}
afterEach(() => vi.unstubAllEnvs())

describe('nav', () => {
  it('opens on the draft, or on the screen in the address', async () => {
    expect((await fresh('')).nav.screen).toBe('draft')
    expect((await fresh('#scout')).nav.screen).toBe('scout')
    expect((await fresh('#nonsense')).nav.screen).toBe('draft')
  })

  it('follows the browser’s Back button', async () => {
    const { nav } = await fresh('')
    nav.go('scout')
    expect([nav.screen, location.hash]).toEqual(['scout', '#scout'])
    location.hash = '#draft'
    dispatchEvent(new HashChangeEvent('hashchange'))
    expect(nav.screen).toBe('draft')
  })

  it('has Settings on the desktop and About on the web', async () => {
    const last = async (mode: string) => (await fresh('', mode)).SCREENS.at(-1)?.id
    expect(await last('test')).toBe('settings')
    expect(await last('web')).toBe('about')
  })

  it('has Scrims on the desktop only', async () => {
    const desktop = await fresh('#scrims')
    expect(desktop.SCREENS.map((s) => s.label)).toEqual(['Draft', 'Scout', 'Scrims', 'Replay', 'Settings'])
    expect(desktop.nav.screen).toBe('scrims')
    const web = await fresh('#scrims', 'web')
    expect(web.SCREENS.map((s) => s.label)).not.toContain('Scrims')
    expect(web.nav.screen).toBe('draft')
  })
})
