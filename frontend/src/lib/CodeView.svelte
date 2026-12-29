<script lang="ts">
  // What a file of code holds: its source files and their functions, from the decompiled source.
  import { api, sourceUrl } from './api'

  let { entry }: { entry: number } = $props()
  let code = $state<Awaited<ReturnType<typeof api.code>> | null>(null)
  let note = $state('')
  let find = $state('')
  $effect(() => {
    const cur = entry
    code = null; note = ''; find = ''
    api.code(cur).then(c => { if (cur === entry) code = c }).catch(e => { if (cur === entry) note = e.message })
  })
  const q = $derived(find.trim().toLowerCase())
  const shown = $derived((code?.files ?? []).map(f => ({ ...f, hits: !q || f.file.toLowerCase().includes(q) ? f.functions : f.functions.filter(x => x.toLowerCase().includes(q)) })).filter(f => f.hits.length))
  // by folder, in the order of the module
  const folders = $derived.by(() => {
    const m = new Map<string, typeof shown>()
    for (const f of shown) { const at = f.file.split('/').slice(1, -1).join('/'); m.set(at, [...(m.get(at) ?? []), f]) }
    return [...m.entries()]
  })
  const count = $derived((code?.files ?? []).reduce((n, f) => n + f.functions.length, 0))
</script>

{#if note}<p class="warn">{note}</p>
{:else if !code}<p class="dim">loading…</p>
{:else if !code.files.length}<p class="dim">There is no list of the functions for this release of the game.</p>
{:else}
  <p class="small dim">{count.toLocaleString()} functions in {code.files.length} source files. Each file links to its source in the decompilation of the game.</p>
  <input type="search" placeholder="Find a function or a file" bind:value={find} aria-label="Find a function or a file">
  {#each folders as [folder, files]}
    <h3 style="margin-top:14px">{folder}</h3>
    {#each files as f (f.file)}
      <details open={!!q && !f.file.toLowerCase().includes(q)}>
        <summary>{f.file.split('/').pop()} <span class="dim small">{f.hits.length} function{f.hits.length === 1 ? '' : 's'}</span></summary>
        <div class="body small"><a href={sourceUrl(code.commit, f.file)} target="_blank" rel="noopener">Read the source</a>
          <ul>{#each f.hits as x}<li><code>{x}</code></li>{/each}</ul></div>
      </details>
    {/each}
  {:else}<p class="dim">Nothing is called that.</p>{/each}
{/if}

<style>
  summary { cursor: pointer; padding: 3px 0; }
  .body { padding: 2px 0 8px 18px; }
  ul { margin: 6px 0 0; padding: 0; list-style: none; columns: 280px; }
</style>
