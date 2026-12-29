<script lang="ts">
  // A file that nobody understands yet: what is known about it, and nothing more.
  import { kb, type EntryDetail } from './api'
  import { app } from './state.svelte'
  import { to } from './router.svelte'

  let { d, used }: { d: EntryDetail; used: boolean } = $props()
  const beside = $derived.by(() => {
    const list = [...app.entries.values()].filter(e => e.archive === d.archive).sort((a, b) => a.offset - b.offset)
    const i = list.findIndex(e => e.id === d.id)
    return [list[i - 1], list[i + 1]].filter(e => e)
  })
</script>

<p>The editor can't show this file, because nobody has worked out yet what it holds. This is what is known:</p>
<ul>
  <li>It is {kb(d.size)} large.</li>
  <li>{used ? 'The list below says which parts of the game load it.' : 'No part of the game is known to load it.'}</li>
  {#if d.archive !== 'added' && beside.length}<li>On the disc it is next to {#each beside as b, i}{i ? ' and ' : ''}<a href={to('file', b.id)}>{app.nameOf(b)}</a>{/each}.</li>{/if}
</ul>
<p class="dim small">Its bytes are under Raw data.</p>
