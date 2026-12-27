<script lang="ts">
  import { onMount, tick } from 'svelte'
  import { app } from './state.svelte'
  import StartMod from './StartMod.svelte'
  import { router, setTab, to } from './router.svelte'
  import StopJob from './StopJob.svelte'
  import { mayGo, OPEN_GAME, EXTRACT, SWITCH_RELEASE } from './unsaved.svelte'
  import { api, native, onDropPaths, kb, pollJob, type EmulatorState, type FsListing, type Job } from './api'

  // the page's parts, kept in the address (#/settings?updates)
  const TABS = [['game', 'Game'], ['emulator', 'Emulator'], ['updates', 'Updates']] as const
  const tab = $derived(TABS.find(t => t[0] === router.tab)?.[0] ?? 'game')

  // updates
  let updBusy = $state(false)
  let updMsg = $state('')
  let updJob = $state<Job | null>(null)
  async function checkNow() {
    updBusy = true; updMsg = ''
    try { await app.checkUpdates(true); const st = app.update?.status; if (st && !st.available && !st.error && st.latest) updMsg = 'You have the newest version.' }
    finally { updBusy = false }
  }
  async function setAuto(on: boolean) {
    try { const r = await api.updateSettings(on); if (app.update) app.update = { ...app.update, check_updates: r.check_updates } } catch (e: any) { updMsg = e.message }
  }
  async function install() {
    updBusy = true; updMsg = 'downloading…'
    try {
      const { job } = await api.installUpdate()
      const done = await pollJob(job, api.job, j => (updJob = j))
      updMsg = done.state === 'error' ? done.error ?? 'failed' : done.state === 'stopped' ? 'Stopped. Nothing was installed.' : (done.result?.message ?? 'done')
    } catch (e: any) { updMsg = e.message } finally { updBusy = false }
  }
  const status = $derived(app.update?.status ?? null)
  // on Linux the file is only downloaded
  const opensInstaller = $derived(/\.(exe|msi|dmg)$/i.test(status?.asset?.name ?? ''))

  let path = $state('')
  let msg = $state('')
  let busy = $state(false)
  let over = $state(false)
  let byPath = $state(false)   // the part with the path and the folders is open
  let fs = $state<FsListing | null>(null)
  let dump = $state<Job | null>(null)
  let indexJob = $state<Job | null>(null)
  const g = $derived(app.game)
  // no game open, and nothing wrong to report: the first-run page
  const noGame = $derived(!g?.ok && (!g?.problem || g.problem === 'no game selected'))

  async function buildIndex() {
    try {
      const { job } = await api.indexGame()
      indexJob = await pollJob(job, api.job, j => (indexJob = j))
      if (indexJob.state === 'done') await app.refresh()
    } catch (e: any) { msg = e.message; indexJob = null }
  }

  // a disc image that was open before, offered to a decomp folder that needs one
  let lastDisc = $state<{ path: string; version: string | null } | null>(null)
  let top = $state<HTMLElement>()
  let note = $state<HTMLElement>()
  async function use(p: string) {
    p = p.trim().replace(/^"|"$/g, '')
    if (!p || !(await mayGo(OPEN_GAME))) return
    busy = true; msg = ''
    try {
      const old = g
      await api.setGame(p)
      if (old?.ok && old.layout === 'iso' && old.setting) lastDisc = { path: old.setting, version: old.version }
      forget()
      await app.refresh()
      await tick()
      top?.scrollIntoView()
    } catch (e: any) {
      msg = e.message
      await tick()
      note?.scrollIntoView({ block: 'nearest' })
    } finally { busy = false }
  }
  /** Clears what finished jobs said about the game that was open before. */
  function forget() {
    if (dump?.state !== 'running') dump = null
    if (indexJob?.state !== 'running') indexJob = null
    if (discJob?.state !== 'running') discJob = null
    discMsg = ''; relMsg = ''; discPath = ''
  }
  async function browse(p: string) {
    try { fs = await api.fs(p) } catch (e: any) { msg = e.message }
  }
  function join(dir: string, name: string) { return !dir ? name : (dir.endsWith('\\') || dir.endsWith('/') ? dir + name : dir + '/' + name) }
  async function pick(kind: 'iso' | 'folder') {
    const n = native()
    if (!n) { msg = 'File dialogs are not available here. Type the path, or look through the folders below.'; byPath = true; return }
    const p = kind === 'iso' ? await n.pick_iso() : await n.pick_folder()
    if (p) use(p)
  }
  function drop(e: DragEvent) { e.preventDefault(); over = false }
  // what a drop does depends on the part that is open, and on what the game still needs
  onMount(() => onDropPaths(ps => {
    if (!ps.length) return
    if (tab === 'emulator') setEmu(ps[0])
    else if (tab === 'game') { if (needsDisc && IMAGE.test(ps[0])) extractDisc(ps[0]); else use(ps[0]) }
  }, on => (over = on)))
  async function extract(only: string) {
    if (!(await mayGo(EXTRACT))) return
    try {
      const { job } = await api.dumpGame(only)
      dump = await pollJob(job, api.job, j => (dump = j))
      if (dump.state === 'done') await app.refresh()
    } catch (e: any) { msg = e.message }
  }
  // the disc a copy of mssb-dtk takes its files from
  const IMAGE = /\.(iso|gcm|ciso|rvz|wia|gcz|wbfs)$/i
  const needsDisc = $derived(!!g?.takes_disc && !g.ok)
  const discs = $derived(g?.discs_found?.length ? g.discs_found : lastDisc && lastDisc.version === g?.release ? [lastDisc.path] : [])
  let discPath = $state('')
  let discMsg = $state('')
  let discJob = $state<Job | null>(null)
  async function extractDisc(p: string) {
    if (!p || !(await mayGo(EXTRACT))) return
    discPath = p; discMsg = ''
    try {
      const { job } = await api.extractDisc(p)
      discJob = await pollJob(job, api.job, j => (discJob = j))
      if (discJob.state === 'done') await app.refresh()
    } catch (e: any) { discMsg = e.message }
  }
  async function pickDisc() {
    const n = native()
    if (!n) { discMsg = 'File dialogs are not available here. Type the path.'; return }
    const p = await n.pick_iso()
    if (p) extractDisc(p)
  }
  // a new decomp folder: open it, and extract the disc into it
  let starting = $state(router.tab === 'start')   // Add… on a page leads here
  async function started(folder: string, rel: string | null, disc: string) {
    path = folder
    // this page stays while the game opens only when it is the settings page
    location.hash = to('settings')
    forget()
    const now = await api.setGame(folder)
    if (rel && rel !== now.release) await api.setRelease(rel)
    await app.refresh()
    if (disc) await extractDisc(disc)
  }
  // which release a decomp folder is open as
  let relMsg = $state('')
  let relBusy = $state(false)
  async function setRelease(key: string) {
    if (!(await mayGo(SWITCH_RELEASE))) return
    relBusy = true; relMsg = ''
    try { await api.setRelease(key); discJob = null; await app.refresh() } catch (e: any) { relMsg = e.message } finally { relBusy = false }
  }
  const release = $derived(g?.releases?.find(r => r.key === g.release))
  // the emulator Play starts
  let emu = $state<EmulatorState | null>(null)
  let emuPath = $state('')
  let emuMsg = $state('')
  async function setEmu(p: string) {
    emuMsg = ''
    try { emu = await api.setEmulator(p); emuPath = emu.path ?? '' } catch (e: any) { emuMsg = e.message }
  }
  async function setWhole(on: boolean) {
    emuMsg = ''
    try { emu = await api.setWholeEmulator(on) } catch (e: any) { emuMsg = e.message }
  }
  async function pickEmu() {
    const n = native()
    if (!n) { emuMsg = 'File dialogs are not available here. Type the path.'; return }
    const p = await n.pick_emulator()
    if (p) setEmu(p)
  }
  onMount(async () => {
    try { emu = await api.emulator(); emuPath = emu.path ?? '' } catch {}
  })
  onMount(() => {
    path = g?.setting ?? ''
    const start = g?.setting ? (g.layout === 'iso' ? g.setting.replace(/[\\/][^\\/]*$/, '') : g.setting) : ''
    browse(start)
  })
</script>

<!-- a message, with what is between backticks as code -->
{#snippet said(text: string)}{#each text.split('`') as part, i}{#if i % 2}<code>{part}</code>{:else}{part}{/if}{/each}{/snippet}

{#snippet copying(what: string)}
  {#if dump}
    <div class="row gap">
      {#if dump.state === 'running'}<span class="bar"><i style="width:{Math.round(dump.progress * 100)}%"></i></span> {Math.round(dump.progress * 100)}% <StopJob job={dump} />
      {:else if dump.state === 'stopped'}<span class="dim">Stopped. The files copied so far are kept, and starting again goes on from there.</span>
      {:else if dump.state === 'error'}<span class="warn">{dump.error}</span>
      {:else}<span class="ok">{what}</span>{/if}
    </div>
  {/if}
{/snippet}

{#snippet indexing(label: string, first: boolean)}
  <div class="row gap">
    <button class:primary={first} disabled={indexJob?.state === 'running'} onclick={buildIndex}>{label}</button>
    {#if indexJob?.state === 'running'}<span class="dim">{indexJob.note || 'working…'}</span> <StopJob job={indexJob} />
    {:else if indexJob?.state === 'stopped'}<span class="dim">Stopped. No index was saved.</span>
    {:else if indexJob?.state === 'error'}<span class="warn">{indexJob.error}</span>
    {:else if indexJob}<span class="ok">Done. {indexJob.result?.entries} assets.</span>{/if}
  </div>
{/snippet}

{#snippet releases()}
  {#if g?.project && (g.releases?.length ?? 0) > 1}
    <div class="part">
      <div class="row">
        <span>Release</span>
        {#each g.releases ?? [] as r}
          <button class:on={r.key === g.release} class="chip" aria-pressed={r.key === g.release} disabled={relBusy || discJob?.state === 'running'} onclick={() => r.key !== g.release && setRelease(r.key)}>{r.word} ({r.key}){r.extracted ? '' : ' · needs its disc'}</button>
        {/each}
      </div>
      <p class="dim small">Each release has its own files and its own ISO. They share the C source, so a change there can reach the others.</p>
      {#if relMsg}<p class="warn">{relMsg}</p>{/if}
    </div>
  {/if}
{/snippet}

{#snippet extracting()}
  {#if discJob?.state === 'running'}<div class="row gap dim">{discJob.note || 'working…'} <StopJob job={discJob} /></div>
  {:else if discJob?.state === 'stopped'}<p class="dim">Stopped. Extract again to finish it.</p>
  {:else if discJob?.state === 'error'}<p class="warn">{@render said(discJob.error ?? 'failed')}</p>
  {:else if discJob}<p class="ok">Extracted.</p>{/if}
  {#if discMsg}<p class="warn">{discMsg}</p>{/if}
{/snippet}

{#snippet discPathRow()}
  <div class="row gap">
    <input type="text" bind:value={discPath} placeholder="Path of the disc image" aria-label="path of the disc image" onkeydown={e => e.key === 'Enter' && extractDisc(discPath)}>
    <button disabled={discJob?.state === 'running' || !discPath} onclick={() => extractDisc(discPath)}>Extract</button>
  </div>
{/snippet}

<!-- the game that is open: what it is, its state, and the next step -->
{#snippet current()}
  {#if g}
  <section class="card" aria-label="The open game">
    <div class="row">
      <h2>{g.ok ? g.version_name ?? 'Mario Superstar Baseball' : g.project ? 'Decomp folder' : 'This game can\'t be opened'}</h2>
      {#if g.ok && !g.indexed}<span class="pill">Needs an index</span>
      {:else if g.edit_ready}<span class="pill rw">Ready to edit</span>
      {:else if g.ok}<span class="pill">{g.writable ? 'Music only' : 'View only'}</span>
      {:else if needsDisc}<span class="pill">Needs your disc image</span>
      {:else}<span class="pill bad">Problem</span>{/if}
    </div>
    <p class="dim path">{g.setting}</p>
    {#if g.project}
      <p class="dim">A copy of mssb-dtk{g.origin ? `, cloned from ${g.origin} on GitHub` : ''}.</p>
    {:else if g.ok}
      <p class="dim">{g.layout === 'iso' ? 'Disc image' : 'Extracted game folder'}{g.version && g.version !== 'GYQE01' ? '. Fewer files have names here than on the American disc.' : ''}</p>
    {/if}

    {#if needsDisc}
      <p>{release?.extracted ? 'Some of the game\'s files are missing from this folder. Extract your disc image again.' : 'This folder has the game\'s code. The rest of the game comes from your disc image.'}
        It has to be an unmodified copy of the {release?.word ?? 'American'} release.</p>
      {#each discs as d, i}
        <div class="row gap">
          <button class:primary={i === 0} disabled={discJob?.state === 'running'} onclick={() => extractDisc(d)}>Use this disc image</button>
          <span class="dim path">{d}<br><span class="small">{g.discs_found?.includes(d) ? 'Found in this folder' : 'You had it open before'}</span></span>
        </div>
      {/each}
      <div class="row gap">
        <button class:primary={!discs.length} disabled={discJob?.state === 'running'} onclick={pickDisc}>Choose {discs.length ? 'another' : 'your'} disc image…</button>
        <span class="dim small">Takes about 500 MB in the folder. git ignores it. You can also drop the image on this window.</span>
      </div>
      {@render extracting()}
      <details><summary>Type its path</summary>{@render discPathRow()}</details>
      {@render releases()}
    {:else if !g.ok}
      <p class="warn">{@render said(g.problem || g.error || 'No game selected yet.')}</p>
    {:else}
      {#if !g.indexed}
        <p>The editor doesn't know this version yet. It has to read the whole game once, which takes several minutes.</p>
        {@render indexing('Build the asset index', true)}
      {:else if g.index_stale}
        <p class="warn">The asset index doesn't match this copy of the game, so files can be listed in the wrong place. Rebuild it.</p>
        {@render indexing('Rebuild the asset index', true)}
      {/if}
      {#if g.build_problem}<p class="warn">You can edit, but Build won't work: {@render said(g.build_problem)}</p>{/if}

      {#if g.edit_ready}
        <p>{g.project ? `Edit files here and code in src/${g.build_problem ? '' : ', then press Build at the top right to make an ISO'}.` : g.iso ? 'Your changes go to the extracted folder. The disc image stays as it is.' : 'Your changes go to this folder.'}</p>
      {:else if g.writable}
        <p>You can change the music. To change everything else too, the editor copies the game's other files into the folder.</p>
        {#if g.iso}
          <div class="row gap"><button class="primary" disabled={dump?.state === 'running'} onclick={() => extract('ZZZZ.dat,aaaa.dat')}>Prepare for editing (450 MB)</button></div>
        {/if}
      {:else}
        <p>To change the game, copy it out of the disc image into a folder. The image stays as it is.</p>
        <div class="row gap">
          <button class="primary" disabled={dump?.state === 'running'} onclick={() => extract('')}>Extract the whole game (600 MB)</button>
          <button disabled={dump?.state === 'running'} onclick={() => extract('snd/')}>Only the music (180 MB)</button>
        </div>
        <p class="dim small path">It goes to {g.default_dump}</p>
      {/if}
      {@render copying('Done.')}
      {#if g.indexed}<div class="row gap"><a class="btn" href={to('files')}>Browse the game</a></div>{/if}

      <details>
        <summary>More about this game</summary>
        <p class="dim">{g.entries} files found.{#if g.writable && g.files_dir}{' '}Changed files are saved in <span class="path">{g.files_dir}</span>.{/if}</p>
        {#if g.project}<p class="dim">Game values are saved in the folder's C source. To clone a character, change the source yourself.</p>{/if}
        {@render releases()}
        {#if g.takes_disc}
          <div class="part">
            <p class="dim">Extract the disc again if the image moved or the folder was updated. Your edits are kept.</p>
            <div class="row gap"><button disabled={discJob?.state === 'running'} onclick={pickDisc}>Choose disc image…</button></div>
            {@render discPathRow()}
          </div>
        {/if}
      </details>
      {@render extracting()}
    {/if}
  </section>
  {/if}
{/snippet}

{#snippet choices()}
  <section aria-label="Open a game">
    <h2>{noGame ? 'Open your game' : 'Open another game'}</h2>
    {#if noGame}<p class="dim">The editor works with your own copy of Mario Superstar Baseball: the American, European or Japanese disc, or a kiosk demo.</p>{/if}
    <div class="cards">
      <div class="card choice">
        <h3>Disc image</h3>
        <p class="dim">An .iso, .rvz or similar file. Look at everything, and save models, textures and sounds.</p>
        <button class:primary={noGame} disabled={busy} onclick={() => pick('iso')}>Choose disc image…</button>
      </div>
      <div class="card choice">
        <h3>Extracted game folder</h3>
        <p class="dim">The game's files, copied out of a disc image. Change them and play the result.</p>
        <button disabled={busy} onclick={() => pick('folder')}>Choose game folder…</button>
      </div>
      <div class="card choice">
        <h3>mssb-dtk folder you have</h3>
        <p class="dim">Your clone or fork of <a href="https://github.com/ProjectRio/mssb-dtk" target="_blank">mssb-dtk</a>, the game's C source. Also change the code, and build an ISO.</p>
        <button disabled={busy} onclick={() => pick('folder')}>Open clone or fork…</button>
      </div>
      <div class="card choice">
        <h3>New mssb-dtk folder</h3>
        <p class="dim">No clone yet? The editor downloads mssb-dtk, or your fork of it, into a new folder.</p>
        <button aria-expanded={starting} onclick={() => (starting = true)}>Start a code mod…</button>
      </div>
    </div>
    {#if busy}<p class="dim">Opening…</p>{/if}
    {#if msg}<p class="warn say" role="alert" bind:this={note}>{@render said(msg)}</p>{/if}
    <StartMod bind:open={starting} {started} />

    <div class="drop" class:over ondragover={e => { e.preventDefault(); over = true }} ondragleave={() => (over = false)} ondrop={drop} role="region" aria-label="drop zone">
      You can also drop a {needsDisc ? '' : 'disc image or '}folder on this window.
    </div>
    <details bind:open={byPath}>
      <summary>Type a path or look through folders</summary>
      <div class="row gap">
        <input type="text" bind:value={path} placeholder="Path of a disc image or folder" onkeydown={e => e.key === 'Enter' && use(path)} aria-label="path to the game">
        <button disabled={busy} onclick={() => use(path)}>Open</button>
      </div>
      <div class="explorer card">
        <div class="row">
          <button onclick={() => browse(fs?.parent ?? '')} title="up" aria-label="Up one folder">↑</button>
          <input type="text" value={fs?.path ?? ''} aria-label="folder shown" onkeydown={e => e.key === 'Enter' && browse((e.target as HTMLInputElement).value)}>
          <button onclick={() => fs && use(fs.path)}>Open this folder</button>
        </div>
        <ul>
          {#each fs?.dirs ?? [] as d}
            <li tabindex="0" onclick={() => browse(join(fs!.path, d))} onkeydown={e => e.key === 'Enter' && browse(join(fs!.path, d))}><span>📁 {d}</span></li>
          {/each}
          {#each fs?.files ?? [] as f}
            <li class="iso" tabindex="0" onclick={() => use(join(fs!.path, f.name))} onkeydown={e => e.key === 'Enter' && use(join(fs!.path, f.name))}><span>💿 {f.name}</span><span class="dim">{kb(f.size)} · click to open</span></li>
          {/each}
        </ul>
      </div>
    </details>
  </section>
{/snippet}

<div class="page" bind:this={top}>
  <h1>Game and settings</h1>
  <div class="tabs">
    {#each TABS as [id, name]}
      <button class:on={tab === id} aria-pressed={tab === id} onclick={() => setTab(id === 'game' ? '' : id)}>{name}{id === 'updates' && status?.available ? ' · new version' : ''}</button>
    {/each}
  </div>

  <!-- hidden, not removed: a mod that is being started goes on while another part is open -->
  <div class="game" hidden={tab !== 'game'}>
    {#if !noGame}{@render current()}{/if}
    {@render choices()}
  </div>
  {#if tab === 'emulator'}
  <div class="card">
    <h2 style="margin:0 0 6px">Emulator</h2>
    <p class="dim" style="margin:0 0 8px">Play (top right) starts the game in this emulator: {g?.project ? "the decomp folder's ISO, built first when anything changed" : g?.layout === 'iso' ? (g.writable ? 'the disc image, or its extracted folder once you changed something there' : 'the disc image') : 'the extracted folder, through sys/main.dol'}.</p>
    {#if emu?.exists}
      <div class="ok">{emu.configured ? 'Using' : 'Found'} {emu.path}</div>
    {:else}
      <div class="warn">No Dolphin or Rio found yet. Give the path of Dolphin.exe or Project Rio.exe, or the folder holding it.</div>
    {/if}
    <div class="row" style="margin-top:8px">
      <button onclick={pickEmu}>Choose Dolphin or Rio…</button>
      <input type="text" style="flex:1" bind:value={emuPath} placeholder="…or paste the path of Dolphin.exe / Project Rio.exe" />
      <button class="primary" onclick={() => setEmu(emuPath)}>Use</button>
      {#if emu?.configured}<button onclick={() => setEmu('')} title="forget it and look in the usual places">Reset</button>{/if}
    </div>
    <label style="display:block;margin-top:10px"><input type="checkbox" checked={emu?.whole ?? false} disabled={!emu} onchange={e => setWhole(e.currentTarget.checked)}> Show the whole emulator, with its menus and game list. Otherwise only the game's window opens, and closing it ends the emulator.</label>
    {#if emuMsg}<div class="warn" style="margin-top:6px">{emuMsg}</div>{/if}
  </div>

  {:else if tab === 'updates'}
  <div class="card">
    <h2 style="margin:0 0 6px">Updates</h2>
    <div class="row">
      <span>Version <b>{app.update?.version ?? '…'}</b></span>
      {#if status?.latest}<span class="dim">· newest release {status.latest}</span>{/if}
      <button onclick={checkNow} disabled={updBusy}>Check now</button>
      <label class="dim"><input type="checkbox" checked={app.update?.check_updates ?? true} onchange={e => setAuto((e.target as HTMLInputElement).checked)}> check on start-up</label>
      <a href={app.update?.releases ?? '#'} target="_blank" class="dim">all releases</a>
    </div>
    {#if status?.error}
      <p class="dim" style="margin:8px 0 0">Could not check: {status.error}</p>
    {:else if status && !status.latest}
      <p class="dim" style="margin:8px 0 0">No release has been published yet.</p>
    {:else if status?.available}
      <p class="ok" style="margin:8px 0 0">MSSB Editor {status.latest} is available.</p>
      {#if status.notes}<pre style="margin:8px 0;max-height:220px;white-space:pre-wrap">{status.notes}</pre>{/if}
      <div class="row">
        {#if status.asset && status.can_install}
          <button class="primary" onclick={install} disabled={updBusy}>Install {status.latest}</button>
          <span class="dim">downloads {status.asset.name} ({kb(status.asset.size)}){opensInstaller ? ' and opens it; the editor closes itself so it can be replaced' : ''}</span>
        {:else if status.asset}
          <a class="btn" href={status.asset.url}>Download {status.asset.name}</a>
          <span class="dim">a development checkout is not replaced by an installer</span>
        {:else}
          <a class="btn" href={status.url} target="_blank">Open the release page</a>
          <span class="dim">no installer for this platform is attached to the release</span>
        {/if}
      </div>
      {#if updJob && updJob.state === 'running'}<div class="row" style="margin-top:8px"><span class="bar"><i style="width:{Math.round(updJob.progress * 100)}%"></i></span> <StopJob job={updJob} /></div>{/if}
    {/if}
    {#if updMsg}<p class="dim" style="margin:8px 0 0">{updMsg}</p>{/if}
  </div>
  {/if}
</div>

<style>
  .page { max-width: 1160px; }
  h2 { margin: 0; }
  section p { margin: 8px 0 0; }
  section + section { margin-top: 24px; }
  .gap { margin-top: 10px; }
  .path { overflow-wrap: anywhere; }
  .row > .path { flex: 1; min-width: 200px; }
  .row > input { flex: 1; min-width: 200px; }
  .part { margin-top: 12px; padding-top: 12px; border-top: 1px solid var(--line); }
  .say { max-width: 760px; }
  .warn::first-letter { text-transform: uppercase; }
  details { margin-top: 12px; }
  summary { cursor: pointer; color: var(--dim); }
  .cards { display: grid; grid-template-columns: repeat(auto-fit, minmax(230px, 1fr)); gap: 12px; margin: 12px 0; }
  .choice { display: flex; flex-direction: column; }
  .choice h3 { color: var(--fg); font-size: 15px; text-transform: none; letter-spacing: 0; }
  .choice p { margin: 0 0 12px; flex: 1; }
  .choice button { align-self: flex-start; }
  .drop { padding: 12px; margin-top: 12px; }
  .explorer { padding: 8px; margin-top: 10px; }
  .explorer ul { list-style: none; margin: 6px 0 0; padding: 0; max-height: 300px; overflow: auto; }
  .explorer li { padding: 4px 8px; cursor: pointer; display: flex; justify-content: space-between; border-radius: 4px; }
  .explorer li:hover { background: var(--panel2); }
  .explorer li.iso { color: var(--acc2); }
</style>
