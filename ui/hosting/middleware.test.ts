import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import middleware from './middleware.js'

const PASSWORD = 'correct horse battery: 7'
const ask = (header?: string, path = '/') =>
  middleware(new Request(`https://example.com${path}`, header ? { headers: { authorization: header } } : undefined))
const basic = (text: string) => `Basic ${Buffer.from(text, 'utf8').toString('base64')}`

const open = (r: Response) => r.headers.get('x-middleware-next') === '1'

beforeEach(() => vi.stubEnv('SITE_PASSWORD', PASSWORD))
afterEach(() => vi.unstubAllEnvs())

describe('the password in front of the web version', () => {
  it('opens with the password, whatever the name', async () => {
    expect(open(await ask(basic(`judge:${PASSWORD}`)))).toBe(true)
    expect(open(await ask(basic(`:${PASSWORD}`)))).toBe(true)
  })

  it('asks for it on every path, the match data included, and says nothing else', async () => {
    for (const path of ['/', '/index.html', '/breaking-league.data', '/assets/index.js', '/%2e%2e/x', '/no-such-file']) {
      const r = await ask(undefined, path)
      expect([open(r), r.status], path).toEqual([false, 401])
      expect(r.headers.get('www-authenticate')).toMatch(/^Basic /)
      expect(r.headers.get('cache-control')).toBe('no-store')
    }
  })

  it('stays shut for anything but the password', async () => {
    const wrong = [
      basic('judge:'), basic('judge'), basic(PASSWORD), basic(`judge:${PASSWORD} `), basic(`judge:${PASSWORD.toUpperCase()}`),
      basic(`judge:${PASSWORD.slice(0, -1)}`), 'Basic', 'Basic %%%', `Bearer ${PASSWORD}`, PASSWORD, 'Basic undefined',
    ]
    for (const header of wrong) {
      const r = await ask(header)
      expect([open(r), r.status], header).toEqual([false, 401])
    }
  })

  it('reads a password with accents', async () => {
    vi.stubEnv('SITE_PASSWORD', 'pässwörd für die Jury')
    expect(open(await ask(basic('judge:pässwörd für die Jury')))).toBe(true)
  })

  it('stays shut for everyone when no real password is set', async () => {
    for (const none of [undefined, '', 'short']) {
      vi.stubEnv('SITE_PASSWORD', none)
      for (const header of [undefined, basic('judge:'), basic(`judge:${none}`)]) {
        const r = await ask(header)
        expect([open(r), r.status]).toEqual([false, 503])
      }
    }
  })
})
