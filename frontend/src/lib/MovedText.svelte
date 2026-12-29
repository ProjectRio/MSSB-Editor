<script lang="ts">
  // What edits that move the game's code can do, and how to put it back.
  import type { Moved } from './api'
  import { to } from './router.svelte'

  let { moved, file, onlink }: { moved: Moved; file?: number; onlink?: () => void } = $props()

  const here = $derived(moved.files.length === 1 ? (moved.files[0].id === file ? 'this file' : 'it') : 'these files')
  const pictures = $derived(moved.files.some(f => f.path.startsWith('tex/')))
</script>

<b>In Project Rio, a match may hang while loading, or the game may crash.</b> It works in plain Dolphin.
<div class="small">
  {#each moved.files as f, i}{i ? ', ' : ''}{#if f.id === file}This file{:else}<a href={to('file', f.id)} onclick={onlink}>{f.path}</a>{/if}
    now takes {Math.abs(f.bytes)} bytes {f.bytes > 0 ? 'more' : 'less'} memory{/each}.
  That moves the game's code, and Rio's codes expect it in its original place.
</div>
<div class="small">
  To fix it, {#if moved.letters}make any text in {here} {moved.letters} {moved.letters === 1 ? 'letter' : 'letters'} shorter{:else if pictures}restore the pictures you replaced in {here}{:else}restore {here}{/if}, or use Undo.
</div>

<style>
  .small { margin-top: 4px; }
</style>
