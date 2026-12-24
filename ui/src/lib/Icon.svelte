<!--
  A champion's icon: `name` is the Data Dragon id ("MonkeyKing"). A circle with a 2 px
  ring in the team's colour; bans render in greyscale (never struck through). A missing
  icon shows initials in the same ring, never a broken image.
-->
<script lang="ts">
  import { ariaLabel, iconStyle, resolveIcon, RING } from './icon'
  import { iconStore, type IconStore } from './iconStore.svelte'

  interface Props {
    name: string
    size?: number
    side?: 'Blue' | 'Red' | null
    banned?: boolean
    /** Injected in tests; defaults to the app-wide store. */
    store?: IconStore
  }

  let { name, size = 48, side = null, banned = false, store = iconStore() }: Props = $props()

  $effect(() => {
    void store.load()
  })

  const icon = $derived(resolveIcon(store.lookup, name))
</script>

<span
  class="icon"
  class:banned
  class:blue={side === 'Blue'}
  class:red={side === 'Red'}
  role="img"
  aria-label={ariaLabel(icon.label, banned)}
  title={icon.label}
  style="width: {size}px; height: {size}px; border-width: {RING}px"
>
  {#if icon.mode === 'sprite'}
    <span class="inner" style={iconStyle(icon.sprite, icon.sheet, size)}></span>
  {:else}
    <span class="inner initials" style="font-size: {Math.max(8, Math.round(size * 0.36))}px">{icon.text}</span>
  {/if}
</span>

<style>
  .icon {
    display: inline-flex;
    box-sizing: border-box;
    flex: none;
    overflow: hidden;
    border-style: solid;
    border-color: var(--frame-strong);
    border-radius: 50%;
    background: var(--panel);
    vertical-align: middle;
  }
  .icon.blue {
    border-color: var(--blue-side);
  }
  .icon.red {
    border-color: var(--red-side);
  }
  .inner {
    display: block;
    width: 100%;
    height: 100%;
    border-radius: 50%;
    background-repeat: no-repeat;
  }
  .initials {
    display: flex;
    align-items: center;
    justify-content: center;
    color: var(--muted);
    font-family: var(--heading-font, Cinzel, serif);
    letter-spacing: 0.02em;
    user-select: none;
  }
  .banned .inner {
    filter: grayscale(1) brightness(0.7);
  }
</style>
