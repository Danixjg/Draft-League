import { describe, expect, it, vi } from 'vitest'
import { connect, type Exports } from './backend'

/** A module that answers with `replies` in turn and remembers what it was asked. */
function fake(replies: object[]) {
  const memory = new WebAssembly.Memory({ initial: 1 })
  const asked: string[] = []
  let size = 0
  const answer = () => {
    asked.push(new TextDecoder().decode(new Uint8Array(memory.buffer, 0, size)))
    // As in Rust, the memory may grow in any call, and its old buffer is then gone.
    memory.grow(1)
    const out = new TextEncoder().encode(JSON.stringify(replies.shift()))
    new Uint8Array(memory.buffer, 4096).set(out)
    return out.length
  }
  const input = (length: number) => {
    size = length
    memory.grow(1)
    return 0
  }
  const wasm: Exports = { memory, input, open: answer, call: answer, output: () => 4096 }
  return { wasm, asked }
}

const DATA = new TextEncoder().encode('data')

function store(saved: string | null = null) {
  const storage = { getItem: vi.fn(() => saved), setItem: vi.fn() }
  return Object.assign(() => storage, storage)
}

describe('the web version’s backend', () => {
  it('sends the command with its arguments and returns the answer', () => {
    const { wasm, asked } = fake([{ ok: null }, { ok: { name: "K'Santé" } }, { ok: 1 }])
    const call = connect(wasm, DATA, store())
    expect(call('draft_apply', { champion: 'KSante' })).toEqual({ name: "K'Santé" })
    call('draft_undo')
    expect(asked).toEqual([
      'data',
      '{"command":"draft_apply","args":{"champion":"KSante"}}',
      '{"command":"draft_undo","args":{}}',
    ])
  })

  it('throws the reason, like the desktop app', () => {
    const { wasm } = fake([{ ok: null }, { error: 'already banned' }])
    const call = connect(wasm, DATA, store())
    expect(() => call('draft_apply', { champion: 'Ahri' })).toThrow('already banned')
    expect(() => connect(fake([{ error: 'damaged' }]).wasm, DATA, store())).toThrow('damaged')
  })

  it('keeps a changed draft and restores it on the next visit', () => {
    const storage = store('earlier')
    const { wasm, asked } = fake([{ ok: null }, { ok: {} }, { ok: {}, saved: 'new' }, { ok: {} }])
    const call = connect(wasm, DATA, storage)
    expect(asked[1]).toBe('{"command":"restore","args":{"saved":"earlier"}}')
    call('draft_undo')
    call('draft_suggest', { role: null })
    expect(storage.setItem.mock.calls).toEqual([['breaking-league-draft', 'new']])
  })

  it('works when the browser keeps nothing', () => {
    const warn = vi.spyOn(console, 'warn').mockImplementation(() => {})
    // With site data blocked, even asking for the storage throws.
    const blocked = () => { throw new Error('blocked') }
    const call = connect(fake([{ ok: null }, { ok: 7, saved: 'x' }]).wasm, DATA, blocked)
    expect(call('draft_undo')).toBe(7)
    // A draft an older version kept, which this one can't read.
    expect(() => connect(fake([{ ok: null }, { error: 'unknown champion' }]).wasm, DATA, store('old'))).not.toThrow()
    expect(warn).toHaveBeenCalledTimes(3)
    warn.mockRestore()
  })
})
