// @vitest-environment jsdom
import { mount, unmount } from 'svelte'
import { expect, it, vi } from 'vitest'

vi.mock('./lib/bindings', () => {
  const fail = () => Promise.reject('breaking-league.data: 404 Not Found')
  const listen = async () => () => {}
  return {
    commands: new Proxy({}, { get: () => fail }),
    events: { gamesReady: { listen }, sheetsReady: { listen } },
  }
})

it('says why it could not start, once', async () => {
  const log = vi.spyOn(console, 'error').mockImplementation(() => {})
  const { default: App } = await import('./App.svelte')
  const target = document.createElement('div')
  const app = mount(App, { target })
  try {
    await vi.waitFor(() => expect(target.querySelector('main')?.textContent).toContain('could not start'))
    expect(target.textContent?.match(/404/g)).toHaveLength(1)
    expect(target.querySelector('.model-banner')).toBeNull()
  } finally {
    await unmount(app)
    log.mockRestore()
  }
})
