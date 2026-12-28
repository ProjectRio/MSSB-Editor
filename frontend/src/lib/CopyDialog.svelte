<script lang="ts">
  // Asks which of the game's own to put in place of another: pictures to pick from, and what
  // the copy brings.
  import type { Snippet } from 'svelte'
  import type { Shot } from './thumb3d'
  import Thumb from './Thumb.svelte'

  export interface Pick { id: number; name: string; note?: string; model?: Shot; tex?: number | null; why?: string }
  let { title, items, about, action = 'Replace', onpick, onclose }: {
    title: string; items: Pick[]; action?: string
    about: Snippet<[Pick | null]>                     // below the pictures; gets the one that is picked
    onpick: (p: Pick) => Promise<void>; onclose: () => void
  } = $props()

  let picked = $state<number | null>(null)
  let busy = $state(false)
  let error = $state('')
  let find = $state('')
  let box: HTMLDivElement | undefined = $state()
  $effect(() => box?.focus())
  const one = $derived(items.find(i => i.id === picked) ?? null)
  const shown = $derived(items.filter(i => i.name.toLowerCase().includes(find.trim().toLowerCase())))

  async function go() {
    if (!one || busy) return
    busy = true; error = ''
    try { await onpick(one); onclose() } catch (e: any) { error = e.message } finally { busy = false }
  }
</script>

<svelte:window onkeydown={e => { if (e.key === 'Escape' && !busy) { e.preventDefault(); onclose() } }} />

<div class="scrim">
  <div class="dialog" role="dialog" aria-modal="true" aria-labelledby="copy-title" tabindex="-1" bind:this={box}>
    <h2 id="copy-title">{title}</h2>
    {#if items.length > 12}<input type="search" placeholder="Find one" bind:value={find}>{/if}
    <div class="tiles">
      {#each shown as i (i.id)}
        <button class="tile" class:on={picked === i.id} aria-pressed={picked === i.id} disabled={!!i.why || busy} title={i.why} onclick={() => (picked = i.id)} ondblclick={go}>
          <span class="pic checker"><Thumb model={i.model} tex={i.tex} /></span>
          <span class="nm">{i.name}</span>
          {#if i.why ?? i.note}<span class="dim small">{i.why ?? i.note}</span>{/if}
        </button>
      {/each}
    </div>
    <div class="about small">{@render about(one)}</div>
    {#if error}<p class="warn small">{error}</p>{/if}
    <div class="buttons">
      <button class="primary" onclick={go} disabled={!one || busy}>{busy ? 'Copying…' : action}</button>
      <button onclick={onclose} disabled={busy}>Cancel</button>
    </div>
  </div>
</div>

<style>
  .scrim { position: fixed; inset: 0; background: rgba(0, 0, 0, 0.45); display: flex; align-items: center; justify-content: center; z-index: 100; }
  .dialog { display: flex; flex-direction: column; background: var(--panel); border: 1px solid var(--line); border-radius: 8px; padding: 18px 20px; width: min(760px, calc(100vw - 40px)); max-height: calc(100vh - 40px); outline: none; }
  h2 { margin: 0 0 14px; font-size: 16px; }
  input { margin-bottom: 12px; }
  .tiles { overflow-y: auto; min-height: 120px; align-content: start; }
  .tile { background: var(--bg); font: inherit; align-items: stretch; }
  .tile.on { border-color: var(--acc); background: var(--sel); }
  .tile:disabled { opacity: .55; }
  .tile .nm { white-space: normal; }
  .about { margin-top: 12px; }
  .about :global(p) { margin: 0 0 6px; }
  .buttons { display: flex; gap: 8px; justify-content: flex-end; margin-top: 14px; }
</style>
