<script lang="ts">
  // The form that puts a sound file in the place of a streamed track. Any kind of sound file is
  // converted.
  import { onMount } from 'svelte'
  import { api, kb, native, onDropPaths, pollJob, type Job, type Track } from './api'
  import StopJob from './StopJob.svelte'

  let { track, label, backends, busy = $bindable(false), onstart, ondone }: {
    track: Track
    label: string
    backends: string[]              // what can read files here besides WAV
    busy?: boolean
    onstart: () => void             // before the file is written, which can't be while it plays
    ondone: (text: string) => Promise<void>
  } = $props()

  let file = $state<File | null>(null)
  let filePath = $state<string | null>(null)
  let over = $state(false)
  let job = $state<Job | null>(null)
  let note = $state<{ text: string; bad: boolean } | null>(null)
  const time = (s: number) => s < 60 ? `${Math.round(s * 10) / 10} s` : `${Math.floor(s / 60)}:${String(Math.floor(s % 60)).padStart(2, '0')}`

  function chose(f: File | null, p: string | null) { file = f; filePath = p; note = null }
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
  onMount(() => onDropPaths(ps => { if (ps.length && !busy) chose(null, ps[0]) }, on => (over = on)))

  async function install() {
    const fd = new FormData()
    if (file) fd.append('file', file); else fd.append('path', filePath!)
    fd.append('track', track.file)
    note = null; busy = true
    onstart()
    try {
      const { job: id } = await api.musicInstall(fd)
      const end = await pollJob(id, api.musicJob, j => (job = j))
      if (end.state === 'done') {
        const x = end.result
        await ondone(`Replaced ${label}: ${time(x.seconds)}${x.resampled ? `, converted from ${x.source_rate} Hz` : ''}.`)
      } else if (end.state === 'stopped') note = { text: `Stopped. ${label} is unchanged.`, bad: false }
      else note = { text: end.error ?? 'failed', bad: true }
    } catch (e: any) { note = { text: e.message, bad: true } } finally { busy = false; job = null }
  }
</script>

<div class="drop" class:over ondragover={e => { e.preventDefault(); over = true }} ondragleave={() => (over = false)} ondrop={drop} role="region" aria-label="drop audio">
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
  <label class="btn" onclick={pickNative}>{file || filePath ? 'Choose another…' : 'Choose a song…'} <input type="file" accept="audio/*,.wav,.mp3,.flac,.ogg,.m4a,.aac,.opus,.wma" hidden onchange={e => chose((e.target as HTMLInputElement).files?.[0] ?? null, null)}></label>
  {#if file || filePath}<b>{file ? file.name : filePath?.split(/[\\/]/).pop()}</b>{#if file}<span class="dim">{kb(file.size)}</span>{/if}
  {:else}<span class="dim small">or drop one here. wav{backends.length ? ', mp3, flac, ogg' : ''}{backends.includes('ffmpeg') ? ', m4a, aac, opus, wma' : ''}</span>{/if}
  <span class="grow"></span>
  {#if job?.state === 'running'}<span class="bar"><i style="width:{Math.round(job.progress * 100)}%"></i></span> {Math.round(job.progress * 100)}% <StopJob {job} />
  {:else}<button class="primary" disabled={busy || (!file && !filePath)} onclick={install}>Replace {label}</button>{/if}
</div>
<p class="dim small">Your song can have any length.{track.category.includes('stadium') || track.category.includes('menu') ? ' The game starts it again at the end.' : ''}</p>
{#if note}<p class="small {note.bad ? 'warn' : 'ok'}">{note.text}</p>{/if}

<style>
  .drop { display: flex; align-items: center; gap: 10px; flex-wrap: wrap; text-align: left; padding: 10px 12px; }
  .grow { flex: 1; }
  p { margin: 6px 0; }
</style>
