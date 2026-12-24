import { describe, expect, it } from 'vitest'
import { filterChampions } from './search'

const champs = [
  { id: 'Ahri', name: 'Ahri' },
  { id: 'DrMundo', name: 'Dr. Mundo' },
  { id: 'KSante', name: "K'Sante" },
  { id: 'MonkeyKing', name: 'Wukong' },
]
const found = (query: string) => filterChampions(champs, query).map((c) => c.id)

describe('filterChampions', () => {
  it('returns everyone for an empty query', () => {
    expect(found('')).toHaveLength(4)
    expect(found("  '")).toHaveLength(4)
  })
  it('ignores case, spaces and punctuation', () => {
    expect(found('ksan')).toEqual(['KSante'])
    expect(found('Dr mundo')).toEqual(['DrMundo'])
  })
  it('also matches the Data Dragon id (MonkeyKing)', () => {
    expect(found('monkey')).toEqual(['MonkeyKing'])
    expect(found('wuk')).toEqual(['MonkeyKing'])
  })
})
