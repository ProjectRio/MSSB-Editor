<script lang="ts">
  // A warning when the edits move the game's code in memory: Project Rio's codes expect it in
  // its original place. With `file`, only on the page of a file that does it.
  import { api, type Moved } from './api'
  import { app } from './state.svelte'
  import MovedText from './MovedText.svelte'

  let { file }: { file?: number } = $props()
  let moved = $state<Moved | null>(null)

  $effect(() => {
    void app.version
    api.moved().then(m => (moved = m)).catch(() => (moved = null))
  })
  const shown = $derived(moved && (file === undefined || moved.files.some(f => f.id === file)) ? moved : null)
</script>

{#if shown}
  <div class="moved"><MovedText moved={shown} {file} /></div>
{/if}

<style>
  .moved { margin: 12px 0; padding: 8px 12px; border: 1px solid var(--warn); border-radius: var(--radius); font-size: 13px; }
</style>
