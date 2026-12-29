<script lang="ts">
  // The animations in a file, played on the character they belong to or on a stand-in.
  import { api, type EntryDetail, type Shown } from './api'
  import { to } from './router.svelte'
  import { app } from './state.svelte'
  import ModelViewer from './ModelViewer.svelte'
  import ReplaceAnimation from './ReplaceAnimation.svelte'

  let { entry, canReplace = false, onchanged }: { entry: number; canReplace?: boolean; onchanged: () => Promise<void> } = $props()

  let play = $state<Shown | null>(null)
  let who = $state(0)
  let model = $state<EntryDetail | null>(null)
  let note = $state('')
  let clip = $state('')
  let bank = $state('')
  let playedBank = $state('')
  let loads = $state(0)

  $effect(() => {
    const cur = entry
    play = null; model = null; who = 0; note = ''
    api.players(cur).then(p => { if (cur === entry) { bank = p.bank ?? ''; play = p } }).catch(e => { if (cur === entry) note = e.message })
  })
  const player = $derived(play?.players[who])
  $effect(() => {
    const p = player
    if (!p) return
    api.entry(p.entry).then(d => { if (p === player) model = d }).catch(e => { if (p === player) note = e.message })
  })
  const key = $derived(play?.bank ?? '')
  const meant = $derived(play?.players.find(p => p.named))
  const ownOnes = $derived(play?.players.some(p => p.own))
  async function changed() { await onchanged(); loads++ }
</script>

{#if note}<p class="warn">{note}</p>{/if}
{#if play && !play.players.length}
  <p>It can't be played. {play.why}</p>
{:else if play && player}
  <div class="row who">
    <label>Played on
      <select bind:value={who}>
        {#each play.players as p, i}<option value={i}>{p.name}{p.own || p.named ? '' : ' (stand-in)'}</option>{/each}
      </select></label>
    <a class="small" href={to('file', player.entry)}>Open this model</a>
  </div>
  {#if player.named}
    <p class="guide small">The names of the animations say that they were made for {player.name}. The game's own {player.name} plays them here.</p>
  {:else if !player.own}
    <p class="guide small">{player.name} is a stand-in. {ownOnes || meant ? `The animations are ${meant ? `made for ${meant.name}` : 'of another character'}, whose skeleton is like this one.` : "Nothing says whom these animations were made for, so this is the model whose skeleton fits them best. Every model in the list has all the bones that they move."}</p>
  {/if}
  {#if model && model.id === player.entry}
    {#key `${entry} ${player.entry} ${loads} ${app.undos}`}
      <ModelViewer single entry={player.entry} models={model.models.filter(m => m.section === player.section)} section={player.section}
        banks={[{ key, entry, section: 0, label: 'Animations', sequences: null }]} bind:bank bind:clip bind:playedBank parts={model.parts} />
    {/key}
    {#if canReplace && player.own && clip && playedBank === key}
      <div class="swap"><ReplaceAnimation id={player.entry} section={player.section} bank={playedBank} {clip} onchanged={changed} /></div>
    {/if}
  {/if}
{:else if !note}<p class="dim">loading…</p>{/if}

<style>
  .who { margin-bottom: 8px; }
  .swap { margin-top: 10px; }
</style>
