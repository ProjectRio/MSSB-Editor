<script lang="ts">
  // The name C code has for the file of the selected part. Nothing for a file without one.
  import { api } from './api'
  import { to } from './router.svelte'

  let { id }: { id: number } = $props()
  let name = $state('')
  $effect(() => {
    const cur = id
    name = ''
    api.uses(cur).then(r => { if (cur === id) name = r.asset?.name ?? '' }).catch(() => {})
  })
</script>

{#if name}<a class="asset" href={to('file', id, 'decomp')} title="What this file is called in the decompilation, and the code that loads it">{name}</a>{/if}

<style>
  .asset { display: inline-block; color: var(--dim); font: 11px ui-monospace, Consolas, monospace; overflow-wrap: anywhere; }
</style>
