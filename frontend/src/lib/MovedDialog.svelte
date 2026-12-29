<script lang="ts">
  // Asks before the game starts when the edits move its code, which can hang it in Project Rio.
  import type { Moved } from './api'
  import MovedText from './MovedText.svelte'

  let { moved, onanswer }: { moved: Moved; onanswer: (play: boolean) => void } = $props()
  let back: HTMLButtonElement | undefined = $state()
  $effect(() => { back?.focus() })
</script>

<svelte:window onkeydown={e => { if (e.key === 'Escape') { e.preventDefault(); onanswer(false) } }} />

<div class="scrim">
  <div class="dialog" role="alertdialog" aria-modal="true" aria-labelledby="moved-title" aria-describedby="moved-text">
    <h2 id="moved-title">Play the game?</h2>
    <div id="moved-text"><MovedText {moved} onlink={() => onanswer(false)} /></div>
    <div class="buttons">
      <button bind:this={back} onclick={() => onanswer(false)}>Don't play</button>
      <button onclick={() => onanswer(true)}>Play anyway</button>
    </div>
  </div>
</div>

<style>
  .scrim { position: fixed; inset: 0; background: rgba(0, 0, 0, 0.45); display: flex; align-items: center; justify-content: center; z-index: 100; }
  .dialog { background: var(--panel); border: 1px solid var(--line); border-radius: 8px; padding: 18px 20px; width: min(480px, calc(100vw - 40px)); }
  h2 { margin: 0 0 8px; font-size: 16px; }
  .buttons { display: flex; gap: 8px; justify-content: flex-end; flex-wrap: wrap; margin-top: 16px; }
</style>
