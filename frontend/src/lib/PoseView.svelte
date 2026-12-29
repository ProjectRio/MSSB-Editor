<script lang="ts">
  // A pose track, played on the hands or the face that it changes, during an animation.
  import { api, type EntryDetail, type Shown, type PoseTrack } from './api'
  import { to } from './router.svelte'
  import ModelViewer from './ModelViewer.svelte'

  let { entry }: { entry: number } = $props()

  let play = $state<Shown | null>(null)
  let who = $state(0)
  let kind = $state('batting')
  let model = $state<EntryDetail | null>(null)
  let note = $state('')
  let clip = $state('')
  let bank = $state('')
  let clipList = $state<{ name: string; frames: number; bank: string; n: number }[]>([])

  const NAMES: Record<string, string> = { batting: 'At bat', running: 'Running', fielding: 'Fielding', pitching: 'Pitching', catching: 'Catching', menus: 'In the menus' }
  $effect(() => {
    const cur = entry
    play = null; model = null; who = 0; note = ''
    api.players(cur).then(p => {
      if (cur !== entry) return
      kind = p.kind || 'batting'
      play = p
    }).catch(e => { if (cur === entry) note = e.message })
  })
  const player = $derived(play?.players[who])
  $effect(() => {
    const p = player
    if (!p) return
    api.entry(p.entry).then(d => { if (p === player) model = d }).catch(e => { if (p === player) note = e.message })
  })
  const kinds = $derived(play ? play.kinds.filter(k => player?.banks?.[k]) : [])
  const key = $derived(player?.banks?.[kind] ?? '')
  $effect(() => { bank = key })
  const list = $derived(play?.tracks?.lists[play.kinds.indexOf(kind)] ?? [])
  const number = $derived(clipList.find(c => c.name === clip && c.bank === key)?.n)
  const which = $derived(number === undefined ? null : list[number] ?? null)
  const track = $derived(which === null ? null : play?.tracks?.tracks[which] ?? null)
  const face = $derived(play?.moves === 'face')
  const part = $derived(face ? 'face' : player?.grips ? 'bat or ball' : play?.kind === 'batting' ? 'hands' : play?.kind === 'pitching' ? 'throwing hand' : 'glove')

  // what a track does, as a line of text
  const steps = (t: PoseTrack) => t.keys.filter((k, i) => !i || k.shape !== t.keys[i - 1].shape || k.weight !== t.keys[i - 1].weight || k.grip !== t.keys[i - 1].grip)
    .map(k => `${k.frame}: shape ${k.shape}${k.weight !== undefined && k.weight < 100 ? ` at ${k.weight}%` : ''}${k.grip && !face ? ', holding' : ''}`).join(' → ')
  const used = (n: number) => play!.kinds.map((k, i) => ({ k, n: play!.tracks!.lists[i]?.filter(t => t === n).length ?? 0 })).filter(x => x.n).map(x => `${NAMES[x.k]} (${x.n})`).join(', ')
</script>

{#if note}<p class="warn">{note}</p>{/if}
{#if play}
  {#if !player}
    <p>It can't be played. {play.why}</p>
  {:else}
    <div class="row who">
      <label>Played on
        <select bind:value={who}>
          {#each play.players as p, i}<option value={i}>{p.name}{p.own ? '' : ' (stand-in)'}</option>{/each}
        </select></label>
      <label>during
        <select bind:value={kind}>{#each kinds as k}<option value={k}>{NAMES[k]}</option>{/each}</select></label>
      <a class="small" href={to('file', player.entry)}>Open this model</a>
    </div>
    {#if !player.own}<p class="guide small">{player.name} is a stand-in: no character is set to use this file, and this one's face has the shapes that it asks for.</p>{/if}
    {#if player.grips}<p class="small dim">In place of hands, {player.name} has a bat or a ball. The game draws it only while the track says that it is held.</p>{/if}
    {#if play.tracks?.absent}<p class="small dim">{play.tracks.absent} animations ask for a track that isn't in this file. Nothing changes during those.</p>{/if}
    <p class="small" aria-live="polite">{#if number === undefined}&nbsp;{:else if track}The {part} during this animation: track {which! + 1}, {steps(track)}.{:else}This animation has no track, so the {part} {face ? 'doesn\'t' : part === 'hands' ? 'don\'t' : 'doesn\'t'} change during it.{/if}</p>
    {#if model && model.id === player.entry}
      {#key `${entry} ${player.entry}`}
        <ModelViewer single entry={player.entry} models={model.models.filter(m => m.section === player.section)} section={player.section}
          banks={[{ key, entry, section: 0, label: NAMES[kind], sequences: null }]} bind:bank bind:clip bind:clipList
          parts={face ? model.parts : player.parts.split(',')} holding={face ? undefined : player.parts} track={{ track, of: play.moves ?? 'face', grips: !!player.grips }} />
      {/key}
    {/if}
  {/if}
  {#if play.tracks}
    <h3 style="margin-top:16px">Tracks in this file</h3>
    <table>
      <thead><tr><th>Track</th><th>Length</th><th>Used by animations</th><th>Shape from each frame on</th></tr></thead>
      <tbody>
        {#each play.tracks.tracks as t, n}
          <tr class:on={which === n}><td>{n + 1}</td><td>{t.frames} frames</td><td>{used(n) || 'none'}</td><td class="small">{steps(t)}</td></tr>
        {/each}
      </tbody>
    </table>
  {/if}
{:else if !note}<p class="dim">loading…</p>{/if}

<style>
  .who { margin-bottom: 8px; }
  tr.on { background: var(--sel); }
</style>
