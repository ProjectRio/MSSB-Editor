<script lang="ts">
  // Play (Dolphin/Rio on the game; a decomp folder is built first when anything changed), and
  // Make ISO (an extracted game).
  import { api, native, pollJob, type Job, type Moved } from './api'
  import { app } from './state.svelte'
  import { mayGo, BUILD, MAKE_ISO, PLAY } from './unsaved.svelte'
  import MovedDialog from './MovedDialog.svelte'
  import MovedNotice from './MovedNotice.svelte'
  import StopJob from './StopJob.svelte'

  let job = $state<Job | null>(null)
  let open = $state(false)
  let menu = $state(false)
  let starting = $state(false)
  let playMsg = $state('')
  let playBad = $state(false)   // the message is an error, or a warning: it stays until dismissed
  let logEl = $state<HTMLPreElement>()

  const building = $derived(job?.state === 'running')

  async function buildOnly() {
    menu = false
    if (await mayGo(BUILD)) await build()
  }

  /** Builds the decomp folder. True when it worked. */
  async function build(): Promise<boolean> {
    job = { id: '', state: 'running', progress: 0, log: [] }
    open = true
    playMsg = ''
    try {
      const { job: id } = await api.build()
      job = await pollJob(id, api.job, j => (job = j))
    } catch (e: any) {
      job = { id: '', state: 'error', progress: 0, error: e.message, log: job?.log }
    }
    // added files the build makes are new now, also when it failed after making them
    if ([...app.entries.values()].some(e => e.tag === 'added:built')) {
      await api.refreshAdded().then(() => app.edited()).catch(() => {})
    }
    return job.state === 'done'
  }

  // the ISO of an extracted game
  let iso = $state<Job | null>(null)
  let isoOpen = $state(false)
  async function makeIso() {
    if (!(await mayGo(MAKE_ISO))) return
    playMsg = ''; playBad = false
    try {
      const path = await native()?.save_iso()
      if (!path) return
      const { job: id } = await api.makeIso(/\.iso$/i.test(path) ? path : path + '.iso')
      isoOpen = true
      iso = await pollJob(id, api.job, j => (iso = j))
    } catch (e: any) { playMsg = e.message; playBad = true }
  }

  // the question that waits for an answer before the game starts
  let asked = $state<{ moved: Moved; answer: (play: boolean) => void } | null>(null)
  async function mayPlay(): Promise<boolean> {
    const moved = await api.moved()
    if (!moved) return true
    const go = await new Promise<boolean>(answer => (asked = { moved, answer }))
    asked = null
    return go
  }

  async function play(made = false) {
    if (!made && !(await mayGo(PLAY))) return
    playMsg = ''; playBad = false; menu = false; starting = true
    try {
      if (!made && app.game?.project && await api.buildNeeded()) {
        if (!(await build())) return   // the log is open and says why
        open = false
      }
      // the ISO that was just made says it beside its Play button
      if (!made && !(await mayPlay())) return
      const r = await api.play(made)
      playMsg = `Started ${r.emulator.split(/[\\/]/).pop()} on ${r.target.split(/[\\/]/).pop()}`
      if (r.without_edits) {
        playMsg += '. This is the original disc, without your changes: your folder has only part of the game. Make an ISO to play them.'
        playBad = true
      } else {
        setTimeout(() => { if (!playBad) playMsg = '' }, 6000)
      }
    } catch (e: any) {
      playMsg = e.message
      playBad = true
    } finally { starting = false }
  }
  function dismiss() { playMsg = ''; playBad = false }

  $effect(() => {
    job?.log?.length
    if (logEl) logEl.scrollTop = logEl.scrollHeight
  })
</script>

{#if app.game?.ok}
  {#if app.game.writable && !app.game.project}
    <button disabled={iso?.state === 'running'} onclick={makeIso} title="write the game with your changes to an ISO, to play it outside the editor">{iso?.state === 'running' ? 'Making ISO…' : 'Make ISO…'}</button>
  {/if}
  <span class="play">
    <button disabled={building || starting} onclick={() => play()} title={app.game.project ? 'Starts the game in Dolphin/Rio. Builds it first when anything changed.' : 'Starts the game in Dolphin/Rio'}>{building ? 'Building…' : starting ? 'Starting…' : 'Play'}</button>
    {#if app.game.project}
      <button class="more" onclick={() => (menu = !menu)} aria-expanded={menu} aria-label="Build" title="Build only, and the build's log">▾</button>
      {#if menu}
        <div class="menu">
          <button disabled={building} onclick={buildOnly}>Build only</button>
          <button disabled={!job} onclick={() => { menu = false; open = true }} title={job ? '' : 'Nothing was built yet since the editor started'}>Show the log</button>
        </div>
      {/if}
    {/if}
  </span>
  {#if playMsg}
    <span class="msg" class:warn={playBad} class:dim={!playBad}>{playMsg}</span>
    {#if playBad}<button class="close" onclick={dismiss} title="hide this message" aria-label="hide this message">✕</button>{/if}
  {/if}
{/if}

<svelte:window onclick={e => { if (menu && !(e.target as Element).closest('.play')) menu = false }} onkeydown={e => { if (e.key === 'Escape') menu = false }} />

{#if asked}<MovedDialog moved={asked.moved} onanswer={asked.answer} />{/if}

{#if isoOpen && iso}
  <div class="buildlog">
    <div class="head">
      <b>ISO</b>
      {#if iso.state === 'running'}<span class="bar"><i style="width:{Math.round(iso.progress * 100)}%"></i></span> {Math.round(iso.progress * 100)}% <StopJob job={iso} />
      {:else if iso.state === 'done'}<span class="ok" title={iso.result?.iso}>Saved {iso.result?.iso}</span>
        <button class="primary" onclick={() => play(true)}>Play it</button>
      {:else if iso.state === 'stopped'}<span class="dim">Stopped. No ISO was saved.</span>
      {:else}<span class="warn">The ISO was not saved</span>{/if}
      <button class="close" onclick={() => (isoOpen = false)} title={iso.state === 'running' ? 'hide (the ISO is still being written)' : 'hide'}>✕</button>
    </div>
    {#if iso.state === 'error'}<div class="err">{iso.error}</div>{/if}
    {#if iso.state === 'done'}<div class="after"><MovedNotice /></div>{/if}
  </div>
{/if}

{#if open && job}
  <div class="buildlog">
    <div class="head">
      <b>Build</b>
      {#if job.state === 'running'}{#if job.progress}<span class="bar"><i style="width:{Math.round(job.progress * 100)}%"></i></span>{/if}<span class="dim">{job.note}</span>{#if job.id}<StopJob {job} />{/if}
      {:else if job.state === 'done'}<span class="ok">Built {job.result?.iso}</span>
        {#if !starting}<button class="primary" onclick={() => play()}>Play</button>{/if}
      {:else if job.state === 'stopped'}<span class="dim">Build stopped. The last ISO is unchanged.</span>
      {:else}<span class="warn">Build failed</span>{/if}
      <button class="close" onclick={() => (open = false)} title="hide (the build keeps running)">✕</button>
    </div>
    {#if job.state === 'error'}<div class="err">{job.error}</div>{/if}
    <pre bind:this={logEl}>{(job.log ?? []).join('\n')}</pre>
    {#if job.state === 'done'}<div class="after"><MovedNotice /></div>{/if}
  </div>
{/if}

<style>
  .play { position: relative; display: inline-flex; }
  .play > button:first-child:not(:last-child) { border-radius: 6px 0 0 6px; }
  .more { border-left: none; border-radius: 0 6px 6px 0; padding: 6px 8px; }
  .menu { position: absolute; right: 0; top: calc(100% + 4px); z-index: 60; display: flex; flex-direction: column; min-width: 140px; padding: 4px;
    background: var(--panel); border: 1px solid var(--line); border-radius: var(--radius); box-shadow: 0 8px 30px #0008; }
  .menu button { background: none; border: none; text-align: left; white-space: nowrap; }
  .menu button:hover:not(:disabled) { background: var(--sel); }
  .msg { font-size: 12px; max-width: 340px; overflow: hidden; text-overflow: ellipsis; }
  .err { padding: 8px 10px; color: var(--warn); white-space: pre-wrap; overflow-wrap: anywhere; user-select: text; font-size: 13px; max-height: 30vh; overflow: auto; border-bottom: 1px solid var(--line); }
  .buildlog { position: fixed; right: 16px; top: 52px; width: min(760px, calc(100vw - 32px)); max-height: 60vh; display: flex; flex-direction: column;
    background: var(--panel); border: 1px solid var(--line); border-radius: var(--radius); box-shadow: 0 8px 30px #0008; z-index: 50; white-space: normal; }
  .head { display: flex; gap: 10px; align-items: center; padding: 8px 10px; border-bottom: 1px solid var(--line); }
  .head span { flex: 1; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-size: 13px; }
  .after { padding: 0 10px; }
  .close { margin-left: auto; background: none; border: none; color: var(--dim); cursor: pointer; }
  pre { margin: 0; padding: 8px 10px; overflow: auto; font-size: 12px; line-height: 1.35; flex: 1; min-height: 120px; white-space: pre-wrap; }
</style>
