// @vitest-environment jsdom
import { flushSync, mount, unmount } from 'svelte'
import { expect, it } from 'vitest'
import type { DraftView } from '../../lib/bindings'
import PickOrder from './PickOrder.svelte'

it('shows every note when two picks have the same one', () => {
  const same = '0% chance the enemy takes it before our turn'
  const view = { our_side: 'Blue', stub: false, plan: { rows: [], trades: [], notes: [same, same] } } as unknown as DraftView
  const target = document.createElement('div')
  const app = mount(PickOrder, { target, props: { view } })
  try {
    flushSync()
    expect(target.querySelectorAll('.note')).toHaveLength(2)
  } finally {
    void unmount(app)
  }
})
