// Pure helpers behind <Icon>: sprite-sheet CSS, frames, fallbacks.
import type { IconIndex, Sprite } from './bindings'

/** A sprite sheet ready to draw: asset-protocol URL plus its real pixel size. */
export interface SheetUrl {
  url: string
  width: number
  height: number
}

/** Width of the ring around an icon. */
export const RING = 2

const px = (n: number) => `${Math.round(n * 100) / 100}px`
const cssUrl = (url: string) => `url("${url.replace(/["\\]/g, (c) => `\\${c}`)}")`

/**
 * Inline style for the inside of an icon of outer `size` px: the sheet is scaled so the
 * 48 px sprite fills the box inside the ring.
 */
export function iconStyle(sprite: Sprite, sheet: SheetUrl, size: number): string {
  const inner = Math.max(size - 2 * RING, 1)
  const scale = inner / sprite.w
  return [
    `width: ${px(inner)}`,
    `height: ${px(inner)}`,
    `background-image: ${cssUrl(sheet.url)}`,
    `background-size: ${px(sheet.width * scale)} ${px(sheet.height * scale)}`,
    `background-position: ${px(-sprite.x * scale)} ${px(-sprite.y * scale)}`,
  ].join('; ')
}

/** "Miss Fortune" → "MF", "Kai'Sa" → "KS", "Ahri" → "Ah". Never empty. */
export function initials(name: string): string {
  const words = name.split(/[\s'.&-]+/).filter((w) => w.length > 0)
  if (words.length === 0) return '?'
  if (words.length === 1) {
    const w = words[0]
    return w.charAt(0).toUpperCase() + w.slice(1, 2).toLowerCase()
  }
  return (words[0].charAt(0) + words[1].charAt(0)).toUpperCase()
}

export function ariaLabel(name: string, banned: boolean): string {
  return banned ? `Banned ${name}` : name
}

/** Everything <Icon> needs to decide how to draw itself. */
export interface IconLookup {
  index: IconIndex | null
  /** Cached sheets by file name. */
  sheets: Record<string, SheetUrl>
}

export type ResolvedIcon =
  | { mode: 'sprite'; label: string; sprite: Sprite; sheet: SheetUrl }
  | { mode: 'initials'; label: string; text: string }

/** The champion's sprite once its sheet is cached, initials until then. */
export function resolveIcon(lookup: IconLookup, champion: string): ResolvedIcon {
  const entry = lookup.index?.champions[champion]
  const label = entry?.name ?? champion
  const sheet = entry && lookup.sheets[entry.sprite.sheet]
  if (sheet) return { mode: 'sprite', label, sprite: entry.sprite, sheet }
  return { mode: 'initials', label, text: initials(label) }
}
