// @vitest-environment jsdom
import { flushSync, mount, unmount } from 'svelte'
import { afterEach, describe, expect, it } from 'vitest'
import type { SideView, SlotView } from '../../lib/bindings'
import TeamColumn from './TeamColumn.svelte'

const empty: SlotView = { champion: null, name: null, active: false }

let mounted: ReturnType<typeof mount>[] = []
afterEach(() => {
  mounted.forEach((m) => unmount(m))
  mounted = []
  document.body.innerHTML = ''
})

function render(team: SideView, name?: string) {
  const target = document.createElement('div')
  document.body.appendChild(target)
  mounted.push(mount(TeamColumn, { target, props: { team, name } }))
  flushSync()
  return target
}

describe('TeamColumn', () => {
  it('shows a skipped ban as "No ban", apart from an empty slot', () => {
    const bans = Array.from({ length: 5 }, () => ({ ...empty }))
    bans[0] = { ...empty, name: 'No ban' }
    const el = render({ side: 'Blue', ours: false, first: true, bans, picks: Array.from({ length: 5 }, () => ({ ...empty })) })
    const slots = el.querySelectorAll('.bans li')
    expect(slots[0].querySelector('[aria-label="No ban"]')).not.toBeNull()
    expect(slots[0].querySelector('[title="No ban"]')).not.toBeNull()
    expect(slots[1].querySelector('[aria-label="Empty ban slot"]')).not.toBeNull()
    expect(el.querySelectorAll('[aria-label="No ban"]')).toHaveLength(1)
    expect(el.querySelector('h2')?.textContent).toContain('Drafts first')
  })

  it('gives a name one line and keeps the tag below it, so that the picks of both teams line up', () => {
    const slots = () => Array.from({ length: 5 }, () => ({ ...empty }))
    const side = (first: boolean): SideView => ({ side: first ? 'Blue' : 'Red', ours: first, first, bans: slots(), picks: slots() })
    const [ours, theirs] = [render(side(true), 'Cloud9 Kia · Blue'), render(side(false), 'Team X · Red')]
    expect([ours, theirs].map((el) => el.querySelector('h2')!.textContent!.trim())).toEqual(['Cloud9 Kia · Blue', 'Team X · Red'])
    expect(ours.querySelector('h2')!.getAttribute('title')).toBe('Cloud9 Kia · Blue')
    // There for the team without a tag, too.
    expect([ours, theirs].map((el) => el.querySelector('.tags')?.textContent!.trim())).toEqual(['Drafts first', ''])
  })
})
