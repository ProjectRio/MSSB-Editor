<script lang="ts">
  // The Add button of a page: something beside the game's own, as a copy of one of the game's or
  // from a file, or a copy in another's place. Adding needs a code mod, and it says so.
  import { api, type EntrySummary } from './api'
  import { app } from './state.svelte'
  import { go, to, type PageId } from './router.svelte'
  import { isDebug, isModel, isObject, isUnused, hasPictures } from './places'
  import { characterShot, stadiumShot } from './thumb3d'
  import AddedDialog from './AddedDialog.svelte'
  import CopyDialog, { type Pick } from './CopyDialog.svelte'

  type Kind = 'characters' | 'stadiums' | 'objects' | 'pictures' | 'music' | 'sounds'
  let { kind, canSwap = false }: { kind: Kind; canSwap?: boolean } = $props()

  interface Way { name: string; about: string; run: () => void }
  type Step = 'ways' | 'swap' | 'copy' | 'animation' | 'song' | 'name' | 'file'
  let step = $state<Step | null>(null)
  let of = $state.raw<Pick | null>(null)            // the game's file that is copied
  let from = $state({ folder: '', what: '', accept: '' })
  let ways: HTMLDivElement | undefined = $state()
  $effect(() => ways?.focus())

  const IMAGE = '.png', AUDIO = '.wav,.mp3,.flac,.ogg,.m4a,.aac,.opus,.wma'
  const file = (folder: string, what: string, accept: string) => () => { from = { folder, what, accept }; step = 'file' }

  const ownedBy = (e: EntrySummary, page: PageId) => !!app.ownerOf(e)?.href.startsWith('#/' + page)
  const mine = (e: EntrySummary) => kind === 'pictures' ? hasPictures(e) : kind === 'objects' ? isObject(e) : isModel(e) && ownedBy(e, kind)
  const pick = (e: EntrySummary): Pick => ({ id: e.id, name: app.nameOf(e), note: app.ownerOf(e)?.label, model: isModel(e) ? { entry: e.id } : undefined, tex: e.ntex ? e.id : null })
  const byName = (a: Pick, b: Pick) => a.name.localeCompare(b.name)
  const files = $derived(step !== 'copy' ? [] : [...app.entries.values()]
    .filter(e => e.archive === 'ZZZZ.dat' && !isUnused(e) && !isDebug(e) && mine(e))
    // several can have one name, so the folder tells them apart
    .map(e => ({ ...pick(e), note: e.path.split('/').slice(0, -1).join('/') })).sort(byName))
  const songs = $derived(step !== 'song' ? [] : [...app.entries.values()].filter(e => e.kind === 'songs' && e.archive !== 'added').map(pick).sort(byName))
  const people = $derived(app.roster.map(c => ({ id: c.id, name: c.name, model: characterShot(c), tex: c.thumb })))
  const parks = $derived(app.stadiums.map(s => ({ id: s.id, name: s.name, model: stadiumShot(s), tex: s.thumb,
    why: s.id === 6 ? "Toy Field can't be replaced: its panels belong to the game's code" : undefined })))
  const animated = $derived(kind === 'objects' ? [...app.entries.values()]
    .filter(e => step === 'animation' && e.archive === 'ZZZZ.dat' && isObject(e) && !isUnused(e) && !isDebug(e)).map(pick).sort(byName) : people)

  const one = $derived(kind === 'characters' ? 'character' : 'stadium')
  // first, because it is what most people come for
  const swap = $derived<Way | null>(kind === 'characters' || kind === 'stadiums'
    ? { name: `Replace a ${one} with a copy`, about: `Of another ${one}, which you can then change. No code is needed, and Restore brings the old one back.`, run: () => (step = 'swap') } : null)
  const swapWhy = $derived(canSwap ? '' : app.canEdit ? 'In a code mod, change the character tables in the source instead.' : '')
  const COPY: Record<Kind, [string, string] | null> = {
    characters: ['Copy a model', "A second file like one of a character's models. Its pictures can be changed without changing the original."],
    stadiums: ['Copy a park or its props', "A second file like one of a stadium's. Its pictures can be changed without changing the original."],
    objects: ['Copy an object', 'A second file like it. Its pictures can be changed without changing the original.'],
    pictures: ['Copy a picture', 'A second file like it, whose pictures you can change.'],
    music: null, sounds: null,
  }
  const picture: Way = { name: 'Your picture', about: 'A PNG file.', run: file('tex/', 'picture', IMAGE) }
  const model: Way = { name: "A model in the game's format", about: 'Such as the raw file of a model that you replaced with a glTF file.', run: file('model/', 'model', '') }
  const animation: Way = { name: 'Your animation', about: 'A glTF file (.glb), made for the model you pick next.', run: () => (step = 'animation') }
  const list = $derived<Way[]>([
    ...(COPY[kind] ? [{ name: COPY[kind]![0], about: COPY[kind]![1], run: () => (step = 'copy') }] : []),
    ...(kind === 'characters' ? [animation, picture, { name: 'Your voice clip', about: 'A WAV, MP3, FLAC or OGG file.', run: file('voice/', 'voice clip', AUDIO) }, model]
      : kind === 'stadiums' ? [picture, model]
      : kind === 'objects' ? [animation, picture, model]
      : kind === 'pictures' ? [picture]
      : kind === 'music' ? [
          { name: 'Your song', about: 'A WAV, MP3, FLAC or OGG file of any length.', run: file('music/', 'song', AUDIO + ',.adp') },
          { name: 'A song made of notes', about: "A MIDI file. It plays with the instruments of one of the game's songs, which you pick next.", run: () => (step = 'song') }]
      : [{ name: 'Your sound', about: 'A WAV, MP3, FLAC or OGG file. One file can hold several sounds: add more on its page.', run: file('sfx/', 'sound', AUDIO) }]),
  ])
  // what the page does without code
  const INSTEAD: Record<Kind, string> = {
    characters: "Without code you can replace a character's textures, animations, models and voice on its page.",
    stadiums: "Without code you can change a stadium on its page, or put a copy of another one in its place.",
    objects: "Without code you can replace an object's model and pictures on its page.",
    pictures: 'Without code you can replace any picture: open its file.',
    music: "Without code you can replace any of the game's songs on this page.",
    sounds: "Without code you can replace any of the game's sounds on this page.",
  }
  const old = $derived(app.game?.layout === 'decomp')   // a decomp folder that can't take added files

  const named = (e: EntrySummary | undefined) => (e?.path ?? 'copy').replace(/\.[^./]*$/, '') + '_copy'
  async function done(id: number | null) {
    await app.edited()
    step = null
    go('file', id!)
  }
  async function add(name: string, f: File | null, options: Record<string, string>) {
    const fd = new FormData()
    fd.append('name', name)
    if (f) fd.append('file', f)
    for (const [k, v] of Object.entries(options)) fd.append(k, v)
    await done((await api.addFile(fd)).id)
  }
</script>

<svelte:window onkeydown={e => { if (step === 'ways' && e.key === 'Escape') { e.preventDefault(); step = null } }} />

<button class="primary" onclick={() => (step = 'ways')}>Add…</button>

{#snippet nothing()}{/snippet}

{#snippet first(w: Way)}
  <button class="way" disabled={!canSwap} onclick={w.run}><b>{w.name}</b><span class="dim small">{swapWhy || w.about}</span></button>
  <p class="dim small under">Brand-new {kind} aren't possible yet.</p>
{/snippet}

{#if step === 'ways'}
  <div class="scrim">
    <div class="dialog" role="dialog" aria-modal="true" aria-labelledby="add-title" tabindex="-1" bind:this={ways}>
      <h2 id="add-title">Add to {kind}</h2>
      {#if app.canAdd}
        {#if swap}{@render first(swap)}<h3>Parts for your C code</h3>{/if}
      {:else}
        {#if swap && app.canEdit}{@render first(swap)}<h3>Parts for your C code</h3>{/if}
        {#if old}
          <p>This folder can't take added files yet. Extract your disc into it on <a href={to('settings')} onclick={() => (step = null)}>Game and settings</a>.</p>
        {:else}
          <p>To have something beside the game's own, the game's code has to load it. That needs a code mod: a folder with the game's C source, which the editor makes for you.</p>
        {/if}
        <p class="dim">{INSTEAD[kind]}{#if !app.canEdit && !old}{' '}This game has to be <a href={to('settings')} onclick={() => (step = null)}>prepared for editing</a> first.{/if}</p>
      {/if}
      <div class="ways">
        {#each app.canAdd ? list : [] as w}
          <button class="way" onclick={w.run}><b>{w.name}</b><span class="dim small">{w.about}</span></button>
        {/each}
      </div>
      {#if app.canAdd && kind === 'sounds'}<p class="dim small">A copy of a sound group can't be added: both would have the same number, and the game would mix them up.</p>{/if}
      <div class="buttons">
        {#if !app.canAdd && !old}<button class="primary" onclick={() => { step = null; go('settings', '', 'start') }}>Start a code mod…</button>{/if}
        <button onclick={() => (step = null)}>Cancel</button>
      </div>
    </div>
  </div>
{:else if step === 'swap'}
  <CopyDialog title={`Which ${one} makes room?`} action="Next" items={kind === 'characters' ? people : parks} onclose={() => (step = null)} onpick={async p => { step = null; go(kind, p.id, 'copy') }}>
    {#snippet about()}<p class="dim">On its page you pick which one takes its place.</p>{/snippet}
  </CopyDialog>
{:else if step === 'copy'}
  <CopyDialog title={COPY[kind]![0]} action="Next" items={files} about={nothing} onclose={() => { if (step === 'copy') step = null }} onpick={async p => { of = p; step = 'name' }} />
{:else if step === 'animation'}
  <CopyDialog title="Which model does it move?" action="Next" items={animated} onclose={() => (step = null)} onpick={async p => { step = null; if (kind === 'characters') go('characters', p.id, 'animation'); else go('file', p.id, 'model:animation') }}>
    {#snippet about()}<p class="dim">An animation fits one skeleton, so it is added from the model's page.</p>{/snippet}
  </CopyDialog>
{:else if step === 'song'}
  <CopyDialog title="Which songs' instruments should it use?" action="Next" items={songs} onclose={() => (step = null)} onpick={async p => { step = null; go('file', p.id, 'songs') }}>
    {#snippet about()}<p class="dim">On its page, press Import MIDI… on a song, and then Add as a new song….</p>{/snippet}
  </CopyDialog>
{:else if step === 'name' && of}
  <AddedDialog title="Make a copy of {of.name}" action="Make the copy" name={named(app.entries.get(of.id))} onsave={async name => done((await api.copyFile(of!.id, name)).id)} onclose={() => (step = null)} />
{:else if step === 'file'}
  <AddedDialog title="Add your {from.what}" action="Add" pick folder={from.folder} accept={from.accept} stream={from.folder === 'music/'} sound={from.folder === 'voice/' || from.folder === 'sfx/'} onsave={add} onclose={() => (step = null)} />
{/if}

<style>
  .scrim { position: fixed; inset: 0; background: rgba(0, 0, 0, 0.45); display: flex; align-items: center; justify-content: center; z-index: 100; }
  .dialog { background: var(--panel); border: 1px solid var(--line); border-radius: 8px; padding: 18px 20px; width: min(520px, calc(100vw - 40px)); max-height: calc(100vh - 40px); overflow: auto; outline: none; }
  h2 { margin: 0 0 10px; font-size: 16px; }
  p { margin: 0 0 10px; }
  h3 { margin: 14px 0 8px; font-size: 13px; }
  .under { margin-top: 6px; }
  .ways { display: flex; flex-direction: column; gap: 8px; }
  .way { display: flex; width: 100%; flex-direction: column; align-items: flex-start; gap: 2px; text-align: left; white-space: normal; padding: 10px 12px; }
  .way:hover { border-color: var(--acc); }
  .ways + p { margin: 10px 0 0; }
  .buttons { display: flex; gap: 8px; justify-content: flex-end; margin-top: 16px; }
</style>
