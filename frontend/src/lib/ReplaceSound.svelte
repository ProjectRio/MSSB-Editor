<script lang="ts">
  // The form that replaces one sound sample with a sound file. Used on the sounds
  // page and on a character's voice.
  import { api } from './api'

  let { entry, sample, stereo, rate, name, room = 0, oncancel, ondone }: {
    entry: number; sample: number; stereo: boolean; rate: number; name: string
    room?: number     // the most bytes it can take, where that is known
    oncancel: () => void; ondone: (text: string) => Promise<void>
  } = $props()

  let file = $state<File | null>(null)
  let loop = $state<'auto' | 'on' | 'off'>('auto')
  let rateChoice = $state('')
  let busy = $state(false)
  let err = $state('')

  // How long a file can be at a rate: 14 samples take 8 bytes, for each of the two sides.
  const RATES = [48000, 44100, 32000, 22050, 16000, 11025]
  const longest = (hz: number) => room * 14 / 8 / (stereo ? 2 : 1) / hz
  const time = (s: number) => s < 60 ? `${Math.floor(s)} seconds` : `${Math.floor(s / 60)}:${String(Math.floor(s % 60)).padStart(2, '0')}`
  let seconds = $state(0)          // of the chosen file, when the browser can tell
  const tooLong = $derived(room > 0 && seconds > longest(+rateChoice || rate))
  const fits = $derived(RATES.find(hz => hz < rate && seconds <= longest(hz)))
  function choose(f: File | null) {
    file = f; err = ''; seconds = 0
    if (!f || !room) return
    const src = URL.createObjectURL(f), a = new Audio()
    const end = () => URL.revokeObjectURL(src)
    a.onloadedmetadata = () => { if (file === f && Number.isFinite(a.duration)) seconds = a.duration; end() }
    a.onerror = end
    a.src = src
  }

  async function replace() {
    if (!file) return
    const fd = new FormData()
    fd.append('file', file); fd.append('loop', loop); fd.append('rate', rateChoice); fd.append('stereo', stereo ? '1' : '0')
    busy = true; err = ''
    try {
      const r = await api.replaceSound(entry, sample, fd)
      const groups = r.files > 1 ? ` in ${r.files} sound groups` : ''
      await ondone(r.files ? `Replaced ${name}${groups}` : 'Nothing changed')
    } catch (e: any) { err = e.message } finally { busy = false }
  }
</script>

<div class="replace">
  <div class="row">
    <label class="btn">{file ? file.name : 'Choose a sound file…'} <input type="file" accept="audio/*,.wav,.mp3,.flac,.ogg,.m4a,.aac,.aiff,.aif,.opus,.wma" hidden onchange={e => choose((e.target as HTMLInputElement).files?.[0] ?? null)}></label>
    <label>Loop <select bind:value={loop}><option value="auto">as the original</option><option value="on">loop</option><option value="off">play once</option></select></label>
    <label>Rate <select bind:value={rateChoice}><option value="">as the original ({rate} Hz)</option>{#each RATES as x}<option value={String(x)}>{x} Hz</option>{/each}</select></label>
    <button class="primary" disabled={busy || !file || tooLong} onclick={replace}>{busy ? 'Replacing…' : `Replace ${name}`}</button>
    <button disabled={busy} onclick={oncancel}>Cancel</button>
  </div>
  <div class="dim small">{stereo ? 'The left and right channels go into the two samples.' : 'A stereo file is mixed to mono.'} Loop points saved in a WAV are used; otherwise a looping sound repeats from its start. A lower rate takes less of the game's audio memory.</div>
  {#if room}<div class="dim small">The game keeps this music in its audio memory, so there is room for {time(longest(+rateChoice || rate))} at {(+rateChoice || rate).toLocaleString('en')} Hz.</div>{/if}
  {#if tooLong}<div class="warn small">{file?.name} is {time(seconds)} long, which is too long. {#if fits}It fits at {fits.toLocaleString('en')} Hz, with duller sound. <button onclick={() => (rateChoice = String(fits))}>Use {fits.toLocaleString('en')} Hz</button>{:else}Shorten it to {time(longest(16000))} or less, for 16,000 Hz.{/if}</div>{/if}
  {#if err}<div class="warn small">{err}</div>{/if}
</div>

<style>
  .replace { margin: 6px 0; }
  .replace .row { display: flex; align-items: center; gap: 10px; flex-wrap: wrap; margin: 6px 0; }
  .small { font-size: 12px; }
</style>
