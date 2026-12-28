<script lang="ts">
  // The characters: a gallery, and one character's page.
  import { api } from './api'
  import { app } from './state.svelte'
  import { to, router } from './router.svelte'
  import AddButton from './AddButton.svelte'
  import CharacterPage from './CharacterPage.svelte'
  import Thumb from './Thumb.svelte'
  import { characterShot } from './thumb3d'

  let filter = $state('')
  let canClone = $state(false)
  $effect(() => { void app.game; api.characters().then(r => (canClone = r.editable)).catch(() => (canClone = false)) })

  // the character open, or null for the gallery
  const openId = $derived(router.id === '' ? null : Number(router.id))
  const shown = $derived(app.roster.filter(c => {
    const q = filter.trim().toLowerCase()
    return !q || c.name.toLowerCase().includes(q) || c.slots.some(s => s.name.toLowerCase().includes(q))
  }))

</script>

<div class="page">
  {#if openId === null}
    <div class="pagehead">
      <h1>Characters</h1>
      <div class="row"><input type="search" placeholder="Find a character" bind:value={filter}><AddButton kind="characters" canSwap={canClone} /></div>
    </div>
    {#if !app.roster.length}
      <div class="dim">No characters found.</div>
    {:else if !shown.length}
      <div class="dim">No character matches “{filter}”.</div>
    {/if}
    <div class="tiles">
      {#each shown as c (c.id)}
        <a class="tile" href={to('characters', c.id)}>
          <span class="pic checker"><Thumb model={characterShot(c)} tex={c.thumb} /></span>
          <span class="nm">{c.name}</span>
          {#if c.variants > 1}<span class="dim small">{c.variants} colours</span>{/if}
        </a>
      {/each}
    </div>
  {:else}
    <div class="crumb"><a href={to('characters')}>Characters</a></div>
    {#if app.roster.some(c => c.id === openId)}
      {#key app.game}{#key openId}<CharacterPage id={openId} />{/key}{/key}
    {:else}
      <div class="card warn">No character with that number.</div>
    {/if}
  {/if}
</div>

<style>
  .pagehead input[type="search"] { min-width: 240px; }
</style>
