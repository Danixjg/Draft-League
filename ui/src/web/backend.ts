// The Rust code of the web version, compiled to WebAssembly (crates/web/src/exports.rs).

/** What the module exports. Text goes in and out as bytes in its memory. */
export interface Exports {
  memory: WebAssembly.Memory
  input(length: number): number
  open(): number
  call(): number
  output(): number
}

type Reply = { ok: unknown; saved?: string } | { error: string }

/** Where the draft is kept between visits. */
const KEY = 'breaking-league-draft'

export type Backend = (command: string, args?: object) => unknown

/** Load the match data into the module, and go on with the draft of an earlier visit. */
export function connect(wasm: Exports, data: Uint8Array, storage: () => Pick<Storage, 'getItem' | 'setItem'>): Backend {
  function ask(request: Uint8Array, answer: () => number): unknown {
    // Any call may grow the memory, which replaces its buffer: look at that only after.
    const address = wasm.input(request.length)
    new Uint8Array(wasm.memory.buffer, address, request.length).set(request)
    const length = answer()
    const text = new TextDecoder().decode(new Uint8Array(wasm.memory.buffer, wasm.output(), length))
    const reply = JSON.parse(text) as Reply
    if ('error' in reply) throw reply.error
    if (reply.saved !== undefined) attempt(() => storage().setItem(KEY, reply.saved!))
    return reply.ok
  }
  const call: Backend = (command, args = {}) =>
    ask(new TextEncoder().encode(JSON.stringify({ command, args })), wasm.call)

  ask(data, wasm.open)
  attempt(() => {
    const saved = storage().getItem(KEY)
    if (saved !== null) call('restore', { saved })
  })
  return call
}

/** Keeping the draft is a convenience: a full or blocked storage doesn't stop the page. */
function attempt(f: () => void) {
  try {
    f()
  } catch (e) {
    console.warn('draft not kept:', e)
  }
}

async function bytes(file: string): Promise<Uint8Array<ArrayBuffer>> {
  const response = await fetch(file)
  if (!response.ok) throw `${file}: ${response.status} ${response.statusText}`
  return new Uint8Array(await response.arrayBuffer())
}

/** Fetch the module and the match data, which `cargo setup --web` puts next to the page. */
export async function load(): Promise<Backend> {
  const [code, data] = await Promise.all([bytes('breaking-league.wasm'), bytes('breaking-league.data')])
  const { instance } = await WebAssembly.instantiate(code)
  return connect(instance.exports as unknown as Exports, data, () => localStorage)
}
