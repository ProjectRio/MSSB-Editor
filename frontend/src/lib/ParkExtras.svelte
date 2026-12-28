<script lang="ts">
  // What belongs to a park and isn't in its files: its music, its sounds and its pictures in the
  // menus. Each change is saved at once and is one step for Undo, as on the Music and Sounds pages.
  import { api, urls, type EntryDetail, type MenuPicture, type MusicInfo, type ParkExtras } from './api'
  import { app } from './state.svelte'
  import { to } from './router.svelte'
  import ReplaceTrack from './ReplaceTrack.svelte'
  import SoundList from './SoundList.svelte'

  let { what, extras, stadium }: { what: 'music' | 'sounds' | 'pictures'; extras: ParkExtras; stadium: string } = $props()

  let note = $state<{ text: string; bad: boolean } | null>(null)
  let busy = $state(false)
  let player = $state<HTMLAudioElement>()
  $effect(() => { void what; void app.undos; note = null; opened = false })
  async function run(work: () => Promise<string>) {
    busy = true; note = null
    player?.pause()
    try {
      const text = await work()
      await app.edited()
      note = { text, bad: false }
    } catch (e: any) { note = { text: e.message, bad: true } } finally { busy = false }
  }
  const failed = (e: any) => { note = { text: e.message, bad: true } }

  // the music
  let music = $state.raw<MusicInfo | null>(null)
  let opened = $state(false)
  $effect(() => {
    void app.version; void app.undos
    if (what === 'music') api.music().then(m => { music = m }, failed)
  })
  const track = $derived(music?.tracks.find(t => t.file === extras.music))
  const why = $derived(music?.root ? '' : 'Extract the game to a folder first')
  const time = (s: number) => `${Math.floor(s / 60)}:${String(Math.floor(s % 60)).padStart(2, '0')}`

  // the sounds
  let sounds = $state.raw<EntryDetail | null>(null)
  $effect(() => {
    void app.version; void app.undos
    if (what === 'sounds' && extras.sounds !== null) api.entry(extras.sounds).then(e => { sounds = e }, failed)
  })

  // the pictures
  let changed = $state.raw<Record<number, number[]>>({})
  $effect(() => {
    void app.version; void app.undos
    if (what !== 'pictures' || !app.canEdit) return
    const files = [...new Set(extras.pictures.map(p => p.entry))]
    Promise.all(files.map(async f => [f, (await api.changedTextures(f)).changed])).then(all => { changed = Object.fromEntries(all) }, failed)
  })
  function replace(p: MenuPicture, f: File | undefined) {
    if (!f) return
    const fd = new FormData()
    fd.append('file', f)
    run(async () => {
      const { texture: t } = await api.replaceTexture(p.entry, p.n, fd)
      return `Replaced "${p.label}".` + (t.resized ? ` Your picture was ${t.source_width}×${t.source_height} and is ${t.width}×${t.height} now.` : '')
    })
  }
</script>

<div class="extras">
  {#if what === 'music'}
    <h3>Music</h3>
    <p class="dim small">Plays in {stadium}. All other music is on <a href={to('music')}>Music</a>.</p>
    {#if music && track}
      {#if track.exists && track.entry !== null}
        <audio controls bind:this={player} src={urls.audio(track.entry, 0) + '?v=' + app.version}></audio>
      {/if}
      <div class="row">
        <span class="dim">{time(track.seconds)}</span>
        {#if track.modified}<span class="ok small">replaced</span>{/if}
        {#if track.entry !== null}<a class="small" href={urls.audioDownload(track.entry, 0)}>WAV</a>{/if}
        <button onclick={() => (opened = !opened)} disabled={!!why || busy} title={why} aria-expanded={opened}>Replace…</button>
        <button onclick={() => run(async () => { await api.musicSilence(track.file); return 'The music is silent now. Restore brings it back.' })} disabled={!!why || busy} title={why || 'The game then plays nothing here'}>Silence</button>
        {#if track.modified}<button class="danger" onclick={() => run(async () => { await api.musicRestore(track.file); return 'Restored the music.' })} disabled={!!why || busy}>Restore</button>{/if}
      </div>
      {#if opened}
        <ReplaceTrack {track} label="the music" backends={music.backends} bind:busy onstart={() => { player?.pause(); note = null }}
          ondone={async text => { opened = false; await app.edited(); note = { text, bad: false } }} />
      {/if}
      {#if why}<p class="dim small">Your game is view only (a disc image). <a href={to('settings')}>Extract it to a folder</a> to change it.</p>{/if}
    {/if}
  {:else if what === 'sounds'}
    <h3>Sounds</h3>
    <p class="dim small">What the park itself sounds like. The sounds that every park has, such as the crowd, are on <a href={to('sounds')}>Sounds</a>.</p>
    {#if sounds}
      <SoundList entry={sounds.id} audio={sounds.audio} sfx={sounds.sfx} group={sounds.group} onchanged={() => app.edited()} />
    {/if}
  {:else}
    <h3>Menu pictures</h3>
    <p class="dim small">The names and the description are pictures too, so a new name is a new picture. Yours is made to fit the size of the game's.</p>
    <div class="pics">
      {#each extras.pictures as p (p.entry + ':' + p.n)}
        {@const own = changed[p.entry]?.includes(p.n)}
        <figure>
          <div class="checker"><img src={urls.tex(p.entry, p.n) + '&v=' + app.version} alt={p.label} width={p.width} height={p.height}></div>
          <figcaption>
            <span class="nm">{p.label} <span class="dim small">{p.width}×{p.height}</span>{#if own} <span class="ok small">replaced</span>{/if}</span>
            <a class="small" href={urls.tex(p.entry, p.n)} download={`${stadium} - ${p.label}.png`}>PNG</a>
            {#if app.canEdit}
              <label class="btn">Replace… <input type="file" accept="image/png,.png" hidden disabled={busy} onchange={e => { const el = e.target as HTMLInputElement; replace(p, el.files?.[0]); el.value = '' }}></label>
              {#if own}<button class="danger" disabled={busy} onclick={() => run(async () => { await api.restoreTexture(p.entry, p.n); return `Restored "${p.label}".` })}>Restore</button>{/if}
            {/if}
          </figcaption>
        </figure>
      {/each}
    </div>
  {/if}
  {#if note}<p class="small {note.bad ? 'warn' : 'ok'}" role="status">{note.text}</p>{/if}
</div>

<style>
  .extras { padding: 12px 16px; }
  h3 { margin: 0 0 2px; font-size: 15px; }
  p { margin: 4px 0 10px; }
  audio { width: 100%; max-width: 560px; height: 34px; }
  .row { display: flex; align-items: center; gap: 10px; flex-wrap: wrap; margin: 8px 0; }
  .pics { display: grid; grid-template-columns: repeat(auto-fill, minmax(250px, 1fr)); gap: 14px; }
  figure { margin: 0; min-width: 0; display: flex; flex-direction: column; justify-content: space-between; gap: 6px; }
  figure img { display: block; max-width: 100%; height: auto; }
  .checker { align-self: flex-start; max-width: 100%; }
  figcaption { display: flex; align-items: center; gap: 8px; flex-wrap: wrap; font-size: 13px; }
  .nm { flex: 1; min-width: 110px; }
</style>
