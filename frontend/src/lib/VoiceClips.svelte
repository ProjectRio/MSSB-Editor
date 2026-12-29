<script lang="ts">
  // The voice clips of a character: play, replace, silence, restore. Each change is saved at once.
  import { api, urls, type RosterSounds } from './api'
  import { app } from './state.svelte'
  import { to } from './router.svelte'
  import AssetName from './AssetName.svelte'
  import ReplaceSound from './ReplaceSound.svelte'

  let { sounds, onchanged }: { sounds: RosterSounds; onchanged: () => Promise<void> } = $props()

  let player: HTMLAudioElement | undefined = $state()
  let playing = $state<number | null>(null)
  let replacing = $state<number | null>(null)     // the clip whose sound is being replaced
  let changed = $state<number[]>([])
  let note = $state<{ text: string; bad: boolean } | null>(null)
  $effect(() => {
    const e = sounds.entry
    void app.version
    if (!app.canEdit) { changed = []; return }
    api.changedSounds(e).then(r => (changed = r.changed)).catch(() => (changed = []))
  })
  $effect(() => { if (app.undos) note = null })   // what it says was undone

  function play(n: number) {
    if (playing === n) { player?.pause(); playing = null; return }
    playing = n
    queueMicrotask(() => { if (player) { player.src = urls.audio(sounds.entry, n) + '?v=' + app.version; player.load(); player.play().catch(() => {}) } })
  }
  // what the game plays a clip for; a clip can have more than one use
  const usesOf = (n: number) => sounds.sfx.filter(f => f.name && f.streams.includes(n))
  const nameOf = (n: number) => [...new Set(usesOf(n).map(f => f.name))].join(' / ') || `Clip ${n + 1}`
  const about = (n: number) => usesOf(n).map(f => f.symbol + (f.note ? `: ${f.note}` : '') + (f.probable ? ' (probable)' : '')).join('\n')
  const secs = (s: number) => s >= 1 ? s.toFixed(2) + ' s' : Math.round(s * 1000) + ' ms'

  async function replaced(text: string) {
    replacing = null
    note = { text, bad: false }
    await onchanged()
  }
  async function change(n: number, silent: boolean) {
    note = null
    try {
      await (silent ? api.silenceSound : api.restoreSound)(sounds.entry, n, false)
      note = { text: silent ? `${nameOf(n)} is silent now` : `Restored ${nameOf(n)}`, bad: false }
      await onchanged()
    } catch (e: any) { note = { text: e.message, bad: true } }
  }
</script>

{#if note}<p class={note.bad ? 'warn small' : 'ok small'} role="status">{note.text}</p>{/if}
<ul>
  {#each sounds.samples as s (s.n)}
    <li class:on={playing === s.n}>
      <div class="line">
        <button class="play" onclick={() => play(s.n)} title={s.label} aria-label="{playing === s.n ? 'Stop' : 'Play'} {nameOf(s.n)}">{playing === s.n ? '⏹' : '▶'}</button>
        <span class="nm" title={about(s.n)}>{nameOf(s.n)}{#if changed.includes(s.n)} <span class="dot" title="changed"></span>{/if}</span>
        <span class="dim small">{secs(s.seconds)}</span>
      </div>
      <div class="line acts">
        {#if app.canEdit}
          <button onclick={() => { replacing = replacing === s.n ? null : s.n; note = null }}>Replace…</button>
          <button onclick={() => change(s.n, true)} title="The game then plays nothing here">Silence</button>
          {#if changed.includes(s.n)}<button onclick={() => change(s.n, false)}>Restore</button>{/if}
        {/if}
        <a class="small" href={urls.audioDownload(sounds.entry, s.n)}>WAV</a>
      </div>
      {#if replacing === s.n}
        <ReplaceSound entry={sounds.entry} sample={s.n} stereo={false} rate={s.rate} name={nameOf(s.n)} oncancel={() => (replacing = null)} ondone={replaced} />
      {/if}
    </li>
  {/each}
</ul>
<audio bind:this={player} onended={() => (playing = null)} style="display:none"></audio>
<p class="small" title="MusyX sound-effect group {sounds.group}"><a href={urls.data(sounds.entry)}>Download the sound group</a> · <a href={to('file', sounds.entry)}>Open its file</a><br><AssetName id={sounds.entry} /></p>

<style>
  ul { list-style: none; margin: 0; padding: 0; }
  li { padding: 7px 0; border-bottom: 1px solid var(--line); }
  li.on .nm { color: var(--acc); }
  .line { display: flex; align-items: center; gap: 8px; min-width: 0; }
  .nm { flex: 1; min-width: 0; overflow-wrap: anywhere; line-height: 1.25; }
  .play { width: 28px; height: 28px; padding: 0; border-radius: 14px; flex-shrink: 0; }
  .acts { flex-wrap: wrap; margin: 5px 0 0 36px; }
  .acts button { padding: 2px 8px; font-size: 12px; }
  .dot { display: inline-block; width: 8px; height: 8px; border-radius: 4px; background: #3fb950; }
  p { margin: 8px 0; }
</style>
