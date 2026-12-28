<script lang="ts">
  // Everything that plays as music, in one list with one player: the streamed tracks, the songs
  // that the game plays from notes, and the loops it plays as sound effects.
  import { onMount, tick } from 'svelte'
  import AddButton from './AddButton.svelte'
  import ReplaceSound from './ReplaceSound.svelte'
  import SongImport from './SongImport.svelte'
  import StopJob from './StopJob.svelte'
  import { app } from './state.svelte'
  import { to, router } from './router.svelte'
  import { loopKey, songKey } from './places'
  import { api, urls, kb, native, onDropPaths, pollJob, type MusicInfo, type Track, type MusicLoop, type MusicSong, type Job } from './api'

  let info = $state<MusicInfo | null>(null)
  let loadErr = $state('')
  async function load() {
    try { info = await api.music(); loadErr = '' } catch (e: any) { loadErr = e.message }
  }
  $effect(() => { app.game; app.version; app.undos; load() })

  // one row of the list, whatever the game plays it from
  interface Row {
    key: string; group: string; label: string; note: string; seconds: number; modified: boolean
    src: string; save: string; page: string | null       // what plays it, its WAV file, and the page of a mod's own
    track?: Track; loop?: MusicLoop; song?: MusicSong
  }
  const GROUPS = ['Menus', 'Stadiums', 'Games and cutscenes', 'Short tunes', 'Custom slots', 'Added by you']
  const groupOf = (t: Track) => t.custom ? 'Custom slots' : t.category === 'stadium music' ? 'Stadiums' : t.category === 'menu music' ? 'Menus' : 'Games and cutscenes'
  const rows = $derived.by((): Row[] => {
    if (!info) return []
    const v = '?v=' + app.version
    const out: Row[] = info.loops.map(l => ({
      key: loopKey(l), group: l.label.startsWith('Star Dash') ? 'Games and cutscenes' : 'Menus', label: l.label, note: l.plays, seconds: l.seconds, modified: l.modified, page: null, loop: l,
      src: (l.stereo ? urls.audioStereo(l.entry, l.sample) : urls.audio(l.entry, l.sample)) + v,
      save: l.stereo ? urls.audioStereo(l.entry, l.sample, true) : urls.audioDownload(l.entry, l.sample),
    }))
    for (const t of info.tracks) {
      const there = t.exists && t.entry !== null
      out.push({ key: t.file, group: groupOf(t), label: t.label, note: t.custom ? 'silent until a mod plays it' : '', seconds: t.seconds, modified: t.modified, page: null, track: t,
        src: there ? urls.audio(t.entry!, 0) + v : '', save: there ? urls.audioDownload(t.entry!, 0) : '' })
    }
    for (const s of info.songs) out.push({ key: songKey(s), group: s.added ? 'Added by you' : 'Short tunes', label: s.label, note: 'made of notes', seconds: s.seconds, modified: s.modified,
      page: s.added ? to('file', s.entry) : null, song: s, src: urls.songWav(s.entry, s.n) + v, save: urls.songWav(s.entry, s.n) + '?download=1' })
    for (const e of app.entries.values()) if (e.tag === 'added:stream') out.push({ key: e.path, group: 'Added by you', label: e.name, note: '', seconds: 0, modified: false,
      page: to('file', e.id), src: urls.audio(e.id, 0) + v, save: urls.audioDownload(e.id, 0) })
    return out
  })

  let filter = $state('')
  let emptySlots = $state(false)
  const shown = $derived(rows.filter(r => (r.src || !r.track?.custom || emptySlots) && (!filter.trim() || `${r.label} ${r.note} ${r.group}`.toLowerCase().includes(filter.trim().toLowerCase()))))
  const hiddenSlots = $derived(rows.some(r => r.track?.custom && !r.src))

  // a search result or a link opens on its row
  let marked = $state('')
  $effect(() => {
    const id = router.id
    if (!id || !rows.length || marked === id) return
    marked = id; filter = ''
    tick().then(() => document.getElementById('music-' + id)?.scrollIntoView({ block: 'center' }))
  })

  // the one player
  let now = $state<string | null>(null)
  let paused = $state(true)
  let player: HTMLAudioElement | undefined = $state()
  const playing = $derived(rows.find(r => r.key === now) ?? null)
  async function play(r: Row) {
    if (now === r.key && player) { if (player.paused) player.play().catch(() => {}); else player.pause(); return }
    now = r.key
    await tick()
    if (player) { player.src = r.src; player.play().catch(() => {}) }
  }
  function quiet(r: Row) { if (now === r.key) { player?.pause(); now = null } }

  // replacing and putting back
  let open = $state<string | null>(null)
  let note = $state<{ text: string; bad: boolean } | null>(null)
  let undos = app.undos
  $effect(() => { if (app.undos !== undos) { undos = app.undos; note = null } })
  const why = (r: Row) => r.track ? (info?.root ? '' : 'Extract the game to a folder first') : app.canEdit ? '' : 'Prepare the game for editing first'
  function edit(r: Row) { open = open === r.key ? null : r.key; note = null; file = null; filePath = null; job = null }
  async function restore(r: Row) {
    note = null
    quiet(r)
    try {
      if (r.track) await api.musicRestore(r.track.file)
      else if (r.loop) await api.restoreSound(r.loop.entry, r.loop.sample, r.loop.stereo)
      else if (r.song) await api.restoreSong(r.song.entry, r.song.n)
      await app.edited()
      note = { text: `Restored ${r.label}.`, bad: false }
    } catch (e: any) { note = { text: e.message, bad: true } }
  }

  // a streamed track takes any sound file, which is converted
  let file = $state<File | null>(null)
  let filePath = $state<string | null>(null)
  let over = $state(false)
  let job = $state<Job | null>(null)
  function chose(f: File | null, p: string | null) { file = f; filePath = p; job = null; note = null }
  async function pickNative(e: Event) {
    const n = native()
    if (!n) return  // let the <input type=file> open
    e.preventDefault()
    const p = await n.pick_audio()
    if (p) chose(null, p)
  }
  function drop(e: DragEvent) {
    e.preventDefault(); over = false
    const f = e.dataTransfer?.files[0]
    if (f) chose(f, null)
  }
  onMount(() => onDropPaths(ps => { if (ps.length && rows.find(r => r.key === open)?.track) chose(null, ps[0]) }, on => (over = on)))
  async function install(r: Row) {
    const fd = new FormData()
    if (file) fd.append('file', file); else fd.append('path', filePath!)
    fd.append('track', r.track!.file)
    note = null
    quiet(r)
    try {
      const { job: id } = await api.musicInstall(fd)
      job = await pollJob(id, api.musicJob, j => (job = j))
      if (job.state === 'done') {
        const x = job.result
        note = { text: `Replaced ${r.label}: ${time(x.seconds)}${x.resampled ? `, converted from ${x.source_rate} Hz` : ''}.`, bad: false }
        open = null; file = null; filePath = null
      } else if (job.state === 'stopped') note = { text: `Stopped. ${r.label} is unchanged.`, bad: false }
      else note = { text: job.error ?? 'failed', bad: true }
      job = null
      await app.edited()
    } catch (e: any) { note = { text: e.message, bad: true } }
  }
  const converting = $derived(job?.state === 'running')
  const time = (s: number) => s < 60 ? `${Math.round(s * 10) / 10} s` : `${Math.floor(s / 60)}:${String(Math.floor(s % 60)).padStart(2, '0')}`

  // Saves each as a WAV, one after another, so the browser never runs them at once.
  let saving = $state<{ i: number; n: number; label: string } | null>(null)
  let saveMsg = $state('')
  let stop: AbortController | null = null
  async function saveAll() {
    const list = shown.filter(r => r.save)
    saveMsg = ''
    const ac = new AbortController()
    stop = ac
    try {
      for (const [i, r] of list.entries()) {
        saving = { i: i + 1, n: list.length, label: r.label }
        const x = await fetch(r.save, { signal: ac.signal })
        if (!x.ok) throw new Error(`${r.label} could not be saved (${x.status}).`)
        const href = URL.createObjectURL(await x.blob())
        const a = document.createElement('a')
        a.href = href
        a.download = `${r.group} - ${r.label}`.replace(/[\\/:*?"<>|]+/g, '-') + '.wav'
        document.body.appendChild(a); a.click(); a.remove()
        setTimeout(() => URL.revokeObjectURL(href), 10000)
      }
      saveMsg = `Saved ${list.length} ${list.length === 1 ? 'track' : 'tracks'} as WAV.`
    } catch (e: any) {
      saveMsg = e.name === 'AbortError' ? 'Stopped. Tracks already saved are in your downloads.' : e.message
    } finally {
      saving = null; stop = null
    }
  }
</script>

<div class="page music">
  <div class="pagehead">
    <div>
      <h1>Music</h1>
      <div class="dim small">Everything the game plays as music. Voices, crowds and effects are on <a href={to('sounds')}>Sounds</a>.</div>
    </div>
    <div class="row">
      <input type="search" placeholder="Find music…" bind:value={filter}>
      {#if saving}
        <span class="dim small">Saving {saving.i} of {saving.n}: {saving.label}</span>
        <button onclick={() => stop?.abort()}>Cancel</button>
      {:else}
        <button onclick={saveAll} disabled={!shown.some(r => r.save)}>Save all as WAV</button>
      {/if}
      <AddButton kind="music" />
    </div>
  </div>
  {#if saveMsg}<p class="dim small">{saveMsg}</p>{/if}
  {#if loadErr}<div class="card warn">{loadErr}</div>{/if}
  {#if !info}
    {#if !loadErr}<div class="dim">loading…</div>{/if}
  {:else}
    {#if !info.root}<div class="card warn">Your game is view only (a disc image). <a href={to('settings')}>Extract it to a folder</a> to replace music. You can still listen.</div>{/if}
    {#if note && !open}<p class="small {note.bad ? 'warn' : 'ok'}">{note.text}</p>{/if}
    {#each GROUPS as g}
      {@const list = shown.filter(r => r.group === g)}
      {#if list.length}
        <h2>{g}</h2>
        <ul>
          {#each list as r (r.key)}
            <li id={'music-' + r.key} class:on={now === r.key} class:marked={marked === r.key}>
              <div class="line">
                <button class="go" onclick={() => play(r)} disabled={!r.src} title={r.src ? 'play' : 'not on the disc'} aria-label={`play ${r.label}`}>{now === r.key && !paused ? '⏸' : '▶'}</button>
                <span class="nm">{#if r.page}<a href={r.page}>{r.label}</a>{:else}{r.label}{/if}{#if r.note}<span class="dim small">{r.note}</span>{/if}</span>
                {#if r.modified}<span class="ok small">replaced</span>{/if}
                {#if r.track && !r.src}<span class="dim small">empty</span>{/if}
                <span class="dim len">{r.seconds ? time(r.seconds) : ''}</span>
                {#if r.save}<a class="small" href={r.save} download>WAV</a>{/if}
                {#if r.song}<a class="small" href={urls.midi(r.song.entry, r.song.n)} title="the notes alone">MIDI</a><a class="small" href={urls.songKit(r.song.entry, r.song.n)} title="the notes, the game's instruments and a Read me, to change the song in a music program">Kit</a>{/if}
                {#if !r.page}
                  <button onclick={() => edit(r)} disabled={!!why(r) || converting} title={why(r)} aria-expanded={open === r.key}>Replace…</button>
                  {#if r.modified}<button class="danger" onclick={() => restore(r)} disabled={!!why(r) || converting}>Restore</button>{/if}
                {/if}
              </div>
              {#if open === r.key}
                <div class="form">
                  {#if r.track}
                    <div class="drop" class:over ondragover={e => { e.preventDefault(); over = true }} ondragleave={() => (over = false)} ondrop={drop} role="region" aria-label="drop audio">
                      <label class="btn" onclick={pickNative}>{file || filePath ? 'Choose another…' : 'Choose a song…'} <input type="file" accept="audio/*,.wav,.mp3,.flac,.ogg,.m4a,.aac,.opus,.wma" hidden onchange={e => chose((e.target as HTMLInputElement).files?.[0] ?? null, null)}></label>
                      {#if file || filePath}<b>{file ? file.name : filePath?.split(/[\\/]/).pop()}</b>{#if file}<span class="dim">{kb(file.size)}</span>{/if}
                      {:else}<span class="dim small">or drop one here. wav{info.backends.length ? ', mp3, flac, ogg' : ''}{info.backends.includes('ffmpeg') ? ', m4a, aac, opus, wma' : ''}</span>{/if}
                      <span class="grow"></span>
                      {#if converting}<span class="bar"><i style="width:{Math.round(job!.progress * 100)}%"></i></span> {Math.round(job!.progress * 100)}% <StopJob job={job!} />
                      {:else}<button class="primary" disabled={!file && !filePath} onclick={() => install(r)}>Replace {r.label}</button>{/if}
                    </div>
                    <p class="dim small">Your song can have any length.{r.track.category.includes('stadium') || r.track.category.includes('menu') ? ' The game starts it again at the end.' : ''}</p>
                    {#if note}<p class="small {note.bad ? 'warn' : 'ok'}">{note.text}</p>{/if}
                  {:else if r.loop}
                    <ReplaceSound entry={r.loop.entry} sample={r.loop.sample} stereo={r.loop.stereo} rate={r.loop.rate} name={r.label} room={r.loop.room} oncancel={() => (open = null)}
                      ondone={async text => { quiet(r); open = null; note = { text: text + '.', bad: false }; await app.edited() }} />
                  {:else if r.song}
                    {#key r.key}<SongImport id={r.song.entry} n={r.song.n} title={r.label} onchanged={() => app.edited()} onclose={() => (open = null)} />{/key}
                  {/if}
                </div>
              {/if}
            </li>
          {/each}
        </ul>
      {/if}
    {/each}
    {#if hiddenSlots && !filter.trim()}<label class="small dim"><input type="checkbox" bind:checked={emptySlots}> Show the empty custom slots, which only a mod plays</label>{/if}
    {#if !shown.length && filter.trim()}<p class="dim">Nothing matches.</p>{/if}
  {/if}
  {#if playing}
    <div class="player">
      <b>{playing.label}</b>
      <audio controls bind:this={player} bind:paused></audio>
      <button onclick={() => quiet(playing!)} title="close the player" aria-label="close the player">✕</button>
    </div>
  {/if}
</div>

<style>
  h2 { font-size: 14px; margin: 18px 0 6px; }
  ul { list-style: none; margin: 0; padding: 0; border: 1px solid var(--line); border-radius: var(--radius); background: var(--panel); }
  li + li { border-top: 1px solid var(--line); }
  li.on { background: var(--sel); }
  li.marked { box-shadow: inset 3px 0 var(--acc); }
  .line { display: flex; align-items: center; gap: 12px; padding: 5px 10px; }
  .go { width: 32px; height: 30px; padding: 0; border-radius: 15px; flex: none; }
  .nm { flex: 1; min-width: 0; display: flex; flex-wrap: wrap; align-items: baseline; gap: 0 10px; }
  .len { width: 56px; text-align: right; font-variant-numeric: tabular-nums; }
  .form { padding: 4px 10px 10px 54px; }
  .drop { display: flex; align-items: center; gap: 10px; flex-wrap: wrap; text-align: left; padding: 10px 12px; }
  .grow { flex: 1; }
  p { margin: 6px 0; }
  .player { position: sticky; bottom: 0; display: flex; align-items: center; gap: 12px; margin-top: 16px; padding: 8px 12px; background: var(--panel); border: 1px solid var(--line); border-radius: var(--radius); box-shadow: 0 -4px 16px #0006; z-index: 5; }
  .player audio { flex: 1; height: 34px; }
</style>
