<script lang="ts">
  // The parts of an asset, in groups that start closed. Up and Down move the selection.
  import { tick, untrack } from 'svelte'
  import type { ListGroup } from './parts'

  let { groups, selected, preset = false, onselect, ontoggle }: {
    groups: ListGroup[]
    selected: string | null
    preset?: boolean                 // the page selected it by itself, so its group stays closed
    onselect: (id: string) => void
    ontoggle?: (group: string) => void
  } = $props()

  let root = $state<HTMLElement>()
  let open = $state<Record<string, boolean>>({})
  const shut = (g: ListGroup) => !open[g.id]

  const itemEl = (id: string) =>
    Array.from(root?.querySelectorAll<HTMLElement>('[data-id]') ?? []).find(el => el.dataset.id === id)

  // a selection made from outside may be off screen
  $effect(() => {
    const id = selected
    if (!id || !root || preset) return
    // or in a group that is closed
    const within = untrack(() => groups.find(g => shut(g) && g.items.some(i => i.id === id)))
    if (within) open[within.id] = true
    tick().then(() => itemEl(id)?.scrollIntoView({ block: 'nearest' }))
  })

  function arrows(e: KeyboardEvent, from: string) {
    if (e.key !== 'ArrowUp' && e.key !== 'ArrowDown') return
    e.preventDefault()
    // only the items that are open, in the order they are shown
    const ids = groups.flatMap(g => shut(g) ? [] : g.items.map(i => i.id))
    const at = ids.indexOf(from)
    const next = ids[Math.min(Math.max(at + (e.key === 'ArrowDown' ? 1 : -1), 0), ids.length - 1)]
    if (next === undefined || next === from) return
    onselect(next)
    // keep the keyboard focus on the item that is now selected
    itemEl(next)?.focus({ preventScroll: true })
  }
</script>

<div class="list" bind:this={root}>
  {#each groups as g (g.id)}
    <section>
      <div class="head">
        <button class="fold" aria-expanded={!shut(g)} onclick={() => (open[g.id] = shut(g))}>
          <span class="chev" class:shut={shut(g)} aria-hidden="true">▾</span>
          <span class="gname">{g.name}</span>
          {#if g.count}<span class="dim small count">{g.count}</span>{/if}
          {#if g.changed}<span class="dot" title="changed"></span>{/if}
        </button>
        {#if g.shown !== undefined}
          <button
            class="eye"
            aria-pressed={g.shown}
            title={g.shown ? 'Hide' : 'Show'}
            aria-label={g.shown ? 'Hide' : 'Show'}
            onclick={() => ontoggle?.(g.id)}
          >
            {#if g.shown}
              <svg viewBox="0 0 24 24" width="15" height="15" aria-hidden="true"><path d="M1.5 12S5.5 5 12 5s10.5 7 10.5 7-4 7-10.5 7S1.5 12 1.5 12z" fill="none" stroke="currentColor" stroke-width="2"/><circle cx="12" cy="12" r="3" fill="none" stroke="currentColor" stroke-width="2"/></svg>
            {:else}
              <svg viewBox="0 0 24 24" width="15" height="15" aria-hidden="true"><path d="M1.5 12S5.5 5 12 5s10.5 7 10.5 7-4 7-10.5 7S1.5 12 1.5 12z" fill="none" stroke="currentColor" stroke-width="2"/><circle cx="12" cy="12" r="3" fill="none" stroke="currentColor" stroke-width="2"/><path d="M3 3l18 18" stroke="currentColor" stroke-width="2"/></svg>
            {/if}
          </button>
        {/if}
      </div>
      {#if !shut(g)}
        {#each g.items as it (it.id)}
          <button
            class="item"
            class:sel={it.id === selected}
            aria-current={it.id === selected ? 'true' : undefined}
            data-id={it.id}
            onclick={() => onselect(it.id)}
            onkeydown={(e) => arrows(e, it.id)}
          >
            <span class="line">
              <span class="nm">{it.name}</span>
              {#if it.mark}<span class="mark">{it.mark}</span>{:else if it.tag}<span class="mark">{it.tag}</span>{/if}
              {#if it.changed}<span class="dot" title="changed"></span>{/if}
            </span>
            {#if it.note}<span class="note">{it.note}</span>{/if}
          </button>
        {/each}
      {/if}
    </section>
  {/each}
</div>

<style>
  .list { height: 100%; overflow-y: auto; font-size: 13px; min-width: 0; }
  .head { display: flex; align-items: center; gap: 4px; padding: 6px 4px 4px 2px; }
  .fold { flex: 1; min-width: 0; display: flex; align-items: center; gap: 6px; background: none; border: none; padding: 2px 4px; color: var(--fg); font-size: 12px; font-weight: 600; text-transform: uppercase; letter-spacing: .04em; text-align: left; }
  .fold:hover { border: none; color: var(--acc); }
  .gname { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; flex-shrink: 0; max-width: calc(100% - 20px); }
  .count { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; text-transform: none; letter-spacing: 0; font-weight: 400; }
  .chev { display: inline-block; color: var(--dim); transition: transform .12s; }
  .chev.shut { transform: rotate(-90deg); }
  .dot { display: inline-block; width: 8px; height: 8px; border-radius: 4px; background: #3fb950; flex-shrink: 0; }
  .eye { flex-shrink: 0; display: inline-flex; padding: 3px 4px; background: none; border: 1px solid transparent; color: var(--dim); line-height: 0; }
  .eye[aria-pressed='true'] { color: var(--fg); }
  .eye:hover { border-color: var(--line); color: var(--fg); }
  .item { display: flex; flex-direction: column; align-items: stretch; width: 100%; min-width: 0; margin: 1px 0; padding: 5px 8px; background: none; border: 1px solid transparent; border-radius: 6px; text-align: left; }
  .item:hover { border-color: var(--line); }
  .item.sel { background: var(--sel); border-color: var(--acc); }
  .line { display: flex; align-items: baseline; gap: 6px; min-width: 0; }
  .nm { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .mark { flex-shrink: 0; font-size: 11px; color: var(--dim); }
  .note { font-size: 12px; color: var(--dim); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
</style>
