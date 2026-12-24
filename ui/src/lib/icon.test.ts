import { describe, expect, it } from 'vitest'
import { ariaLabel, iconStyle, initials, resolveIcon, type IconLookup } from './icon'

const sprite = { sheet: 'champion0.png', x: 96, y: 48, w: 48, h: 48 }
const sheet = { url: 'asset://champion0.png', width: 480, height: 144 }

describe('initials', () => {
  it('takes the first letter of each of the first two words', () => {
    expect(initials('Miss Fortune')).toBe('MF')
    expect(initials('Dr. Mundo')).toBe('DM')
    expect(initials('Nunu & Willump')).toBe('NW')
  })
  it("splits on apostrophes like Kai'Sa", () => {
    expect(initials("Kai'Sa")).toBe('KS')
  })
  it('uses two letters of a single word', () => {
    expect(initials('Ahri')).toBe('Ah')
  })
  it('never returns an empty string', () => {
    expect(initials('')).toBe('?')
    expect(initials('  ')).toBe('?')
  })
})

describe('iconStyle', () => {
  it('maps a 48 px icon 1:1 when the inner box is 48 px', () => {
    // size 52 with a 2 px ring → 48 px inner box → scale 1.
    const s = iconStyle(sprite, sheet, 52)
    expect(s).toContain('background-image: url("asset://champion0.png")')
    expect(s).toContain('background-size: 480px 144px')
    expect(s).toContain('background-position: -96px -48px')
  })
  it('scales sheet and offset to the space inside the ring', () => {
    // size 28 → 24 px inner → scale 0.5.
    const s = iconStyle(sprite, sheet, 28)
    expect(s).toContain('background-size: 240px 72px')
    expect(s).toContain('background-position: -48px -24px')
  })
  it('fills only the space inside the ring', () => {
    const s = iconStyle(sprite, sheet, 34)
    expect(s).toContain('width: 30px')
    expect(s).toContain('height: 30px')
  })
  it('escapes quotes in the url', () => {
    expect(iconStyle(sprite, { ...sheet, url: 'a"b' }, 52)).toContain('url("a\\"b")')
  })
})

describe('ariaLabel', () => {
  it('names the icon and marks bans', () => {
    expect(ariaLabel('Ahri', false)).toBe('Ahri')
    expect(ariaLabel('Ahri', true)).toBe('Banned Ahri')
  })
})

const lookup: IconLookup = {
  index: { version: '16.23.1', champions: { Ahri: { name: 'Ahri', sprite } } },
  sheets: { 'champion0.png': sheet },
}

describe('resolveIcon', () => {
  it('draws a known champion from its sheet', () => {
    expect(resolveIcon(lookup, 'Ahri')).toEqual({ mode: 'sprite', label: 'Ahri', sprite, sheet })
  })
  it('falls back to initials while the sheet or the index is missing', () => {
    const initials = { mode: 'initials', text: 'Ah', label: 'Ahri' }
    expect(resolveIcon({ ...lookup, sheets: {} }, 'Ahri')).toEqual(initials)
    expect(resolveIcon({ index: null, sheets: {} }, 'Ahri')).toEqual(initials)
  })
  it('falls back to initials of the raw name for unknown champions', () => {
    expect(resolveIcon(lookup, 'Brandnewchamp')).toEqual({ mode: 'initials', text: 'Br', label: 'Brandnewchamp' })
  })
})
