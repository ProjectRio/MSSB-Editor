<script lang="ts">
  // The actions of an asset page. A blocked action stays clickable and shows why.
  import type { Action } from './parts'
  import { to } from './router.svelte'

  let { actions }: { actions: Action[] } = $props()

  const idsOf = (list: Action[]) => list.map(a => a.id).join('|')
  const ids = $derived(idsOf(actions))

  // the reason is for one action, and only while the same actions are shown
  let why = $state<{ id: string; ids: string; text: string; needs: 'mod' | 'folder' | null } | null>(null)
  const shown = $derived(why && why.ids === ids ? why : null)

  function click(a: Action) {
    if (a.can.ok) {
      why = null
      a.run()
      return
    }
    why = { id: a.id, ids, text: a.can.why ?? 'Not possible now', needs: a.can.needs }
  }
</script>

<div class="acts" role="toolbar">
  {#each actions as a (a.id)}
    <button
      class:danger={a.danger && a.can.ok}
      class:off={!a.can.ok}
      aria-disabled={!a.can.ok}
      title={a.can.ok ? a.title : (a.can.why ?? a.title)}
      onclick={() => click(a)}
    >
      {a.label}
      {#if !a.can.ok && a.can.needs === 'mod'}<span class="badge">Code mod</span>{/if}
    </button>
  {/each}
</div>
{#if shown}
  <p class="why small" role="status">
    {shown.text}
    {#if shown.needs}
      <a href={to('settings')}>{shown.needs === 'mod' ? 'Open or start a code mod' : 'Extract the game'}</a>
    {/if}
  </p>
{/if}

<style>
  .acts { display: flex; flex-wrap: wrap; gap: 6px; }
  .acts button { display: inline-flex; align-items: center; gap: 6px; font-size: 13px; }
  .acts button.off { opacity: .5; }
  .acts button.danger { border-color: var(--warn); color: var(--warn); }
  .why { margin: 6px 0 0; color: var(--warn); overflow-wrap: anywhere; }
</style>
