<script lang="ts">
  // What the decompilation calls a file, and where its code loads it.
  import { sourceUrl, type AssetName, type CodeUse, type EntryDetail, type FileUse } from './api'
  import { router } from './router.svelte'

  let { d, asset, uses, commit }: { d: EntryDetail; asset: AssetName | null; uses: FileUse[]; commit: string } = $props()

  const LIMIT = 6, ROWS = 4
  const added = $derived(d.archive === 'added')
  const main = $derived(uses.filter(u => !u.debug))
  const debug = $derived(uses.filter(u => u.debug))
  let all = $state(false)
  const shown = $derived(all ? main : main.slice(0, LIMIT))
  const base = (file: string) => file.split('/').pop() ?? file
  // each function once, with the file it is in
  const by = (u: FileUse) => u.by.filter((b, i) => i === u.by.findIndex(x => x.file === b.file && x.fn === b.fn && (b.fn || x.line === b.line))) as CodeUse[]

  let copied = $state(false)
  async function copy() {
    await navigator.clipboard.writeText(asset!.name)
    copied = true
    setTimeout(() => (copied = false), 1500)
  }

  // A link from a character or a stadium opens the page here. The view above can still be
  // loading, so it stays in place until the page has settled or the person scrolls.
  let section = $state<HTMLElement>()
  $effect(() => {
    if (!section || router.tab !== 'decomp') return
    const until = performance.now() + 1500
    let on = true
    const stop = () => { on = false }
    const events = ['wheel', 'pointerdown', 'keydown']
    for (const e of events) window.addEventListener(e, stop, { passive: true })
    const step = () => {
      if (!on || performance.now() > until) return
      section?.scrollIntoView({ block: 'center' })
      requestAnimationFrame(step)
    }
    requestAnimationFrame(step)
    return () => { stop(); for (const e of events) window.removeEventListener(e, stop) }
  })
</script>

{#snippet tables(list: FileUse[])}
  <table>
    <thead><tr><th>Place in a table</th><th>Loaded by</th></tr></thead>
    <tbody>
      {#each list as u}
        {@const fns = by(u)}
        <tr>
          <td>
            {#each u.rows.slice(0, ROWS) as r}
              <div>{#if u.file}<a href={sourceUrl(commit, u.file, u.line)} target="_blank" rel="noopener"><code>{r.at}</code></a>{:else}<code>{r.at}</code>{/if}{#if r.means}<span class="dim"> {r.means}</span>{/if}</div>
            {/each}
            {#if u.rows.length > ROWS}<div class="dim" title={u.rows.slice(ROWS).map(r => r.at).join('\n')}>and {u.rows.length - ROWS} more rows</div>{/if}
          </td>
          <td>
            {#each fns as b, i}{i ? ', ' : ''}<a href={sourceUrl(commit, b.file, b.line)} target="_blank" rel="noopener">{b.fn ? `${b.fn} in ` : ''}{base(b.file)}</a>{/each}
            {#if !fns.length}<span class="dim">no function named</span>{/if}
            {#if u.by_total > u.by.length}<span class="dim"> and {u.by_total - u.by.length} more</span>{/if}
          </td>
        </tr>
      {/each}
    </tbody>
  </table>
{/snippet}

<section class="block small" bind:this={section}>
  <h3>In the decomp</h3>
  {#if asset}
    <div class="name">
      <code>{asset.name}</code>
      <button class="small" onclick={copy}>{copied ? 'Copied' : 'Copy'}</button>
      {#if asset.line}<a href={sourceUrl(commit, asset.header, asset.line)} target="_blank" rel="noopener">{base(asset.header)}, line {asset.line}</a>{/if}
    </div>
    {#if asset.original}<p class="dim">The game's developers called it <code>{asset.original}</code>.</p>{/if}
    {#if added}<p class="dim">You added this file, so only your code can load it.</p>{/if}
  {:else if d.archive !== 'ZZZZ.dat'}
    <p class="dim">It has no name of its own there: the decomp's list of assets covers the files inside ZZZZ.dat, and this one is outside it.</p>
  {:else if uses.length}
    <p class="dim">The decomp's list for this release of the game leaves this file out, so it has no name.</p>
  {:else}
    <p class="dim">The game never loads this file: it is in none of the game's tables, so the decomp has no name for it.</p>
  {/if}
  {#if main.length}
    {@render tables(shown)}
    {#if main.length > LIMIT}
      <button class="small" onclick={() => (all = !all)}>{all ? 'Show fewer' : `Show all ${main.length}`}</button>
    {/if}
  {/if}
  {#if debug.length}
    <details style="margin-top:8px">
      <summary class="dim">Also in the debug menu ({debug.length})</summary>
      <div style="margin-top:6px">{@render tables(debug)}</div>
    </details>
  {/if}
</section>

<style>
  .name { display: flex; align-items: center; gap: 10px; flex-wrap: wrap; }
  .name code { user-select: text; overflow-wrap: anywhere; }
  p { margin: 6px 0; }
  table { margin-top: 8px; }
  td { vertical-align: top; }
  td code { overflow-wrap: anywhere; }
</style>
