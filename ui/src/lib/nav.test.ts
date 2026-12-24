import { expect, it } from 'vitest'
import { nav, SCREENS } from './nav.svelte'

it('starts on the draft and opens every screen that has a tab', () => {
  expect(nav.screen).toBe('draft')
  for (const { id } of [...SCREENS].reverse()) {
    nav.go(id)
    expect(nav.screen).toBe(id)
  }
})
