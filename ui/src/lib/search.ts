// Champion search.

/** Same normalisation as the champions crate: lowercase letters and digits only. */
function normalise(s: string): string {
  return s.toLowerCase().replace(/[^a-z0-9]/g, '')
}

export type NamedChampion = { id: string; name: string }

/** Champions whose name or Data Dragon id contains `query`, ignoring punctuation. */
export function filterChampions(list: NamedChampion[], query: string): NamedChampion[] {
  const q = normalise(query)
  return list.filter((c) => normalise(c.name).includes(q) || normalise(c.id).includes(q))
}
