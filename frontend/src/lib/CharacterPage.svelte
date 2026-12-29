<script lang="ts">
  // One character: the list of its parts, the 3D view, and the settings of the selected part.
  // Numbers, stats, names and the profile are drafts until Save, which is one step for Undo.
  // Files (models, textures, animations, clips) change at once.
  import { onMount } from 'svelte'
  import { api, urls, kb, KIND_LABEL, type Can, type CharacterDrafts, type CharacterParts, type CharacterPicture, type EntryDetail, type RosterData, type RosterDetail, type RosterFile, type SlotInfo, type StatRow } from './api'
  import { app } from './state.svelte'
  import { to, router, setTab } from './router.svelte'
  import { mayGo, register, type Question } from './unsaved.svelte'
  import type { Action, ListGroup, ListItem, Row } from './parts'
  import { CHOICES, CLASSES, ITEMS, PLAIN, chem, mostOf } from './stats'
  import { characterShot } from './thumb3d'
  import ActionBar from './ActionBar.svelte'
  import CopyDialog, { type Pick } from './CopyDialog.svelte'
  import FileTextures from './FileTextures.svelte'
  import Inspector from './Inspector.svelte'
  import ModelViewer from './ModelViewer.svelte'
  import AssetName from './AssetName.svelte'
  import PartList from './PartList.svelte'
  import PictureGrid from './PictureGrid.svelte'
  import ReplaceAnimation from './ReplaceAnimation.svelte'
  import ReplaceModel from './ReplaceModel.svelte'
  import VoiceClips from './VoiceClips.svelte'

  let { id }: { id: number } = $props()

  let err = $state('')
  let d = $state.raw<RosterDetail | null>(null)
  let parts = $state.raw<CharacterParts | null>(null)
  let stats = $state.raw<RosterData | null>(null)
  let pictures = $state.raw<CharacterPicture[]>([])
  let busy = $state(false)
  let note = $state('')
  let saveErr = $state('')

  let picked = $state('body')               // the item of the list
  let preset = $state(true)                 // until someone picks one
  let slot = $state(0)                      // the colour shown
  let every = $state(false)                 // an edit goes to every colour
  let modelRole = $state('model')           // which of the character's models is shown
  let pose = $state<number | undefined>()   // hand pose for a hand (the bat pose)
  let bank = $state('')                     // animation bank shown in the viewer
  let clip = $state('')                     // and the animation
  let playedBank = $state('')
  let clips = $state<{ name: string; frames: number; bank: string; n: number }[]>([])
  let filesRead = $state(0)                 // counts the changed files, so that the viewer reads them again

  let seq = 0
  async function load() {
    const my = ++seq
    err = ''
    try {
      const [x, p, pics] = await Promise.all([api.character(id), api.characterParts(id), api.characterPictures(id), loadSlots()])
      const s = p.stats === null ? null : await api.rosterData(p.stats)
      if (my !== seq) return
      if (!x.variants.some(v => v.slot === slot)) slot = x.slot
      d = x; parts = p; stats = s; pictures = pics.pictures
      if (![...x.models, ...x.parts].some(m => m.role === modelRole)) modelRole = x.models[0]?.role ?? ''
    } catch (e: any) { if (my === seq) err = e.message }
  }
  // Undo can have changed any of it
  let undos = -1
  $effect(() => {
    if (app.undos === undos) return
    undos = app.undos
    note = ''; saveErr = ''
    load()
  })

  // --- colours -------------------------------------------------------------
  const colours = $derived(d?.variants ?? [])
  const many = $derived(colours.length > 1)
  const colour = $derived(colours.find(v => v.slot === slot) ?? null)
  const base = $derived(d?.slot ?? 0)
  // "Toad (blue)" is blue; "Fire Bro" has no colour in its name
  const short = (name: string) => { const c = /\(([^)]+)\)/.exec(name)?.[1] ?? name; return c[0].toUpperCase() + c.slice(1) }
  const SWATCH: Record<string, string> = { red: '#d8383a', blue: '#3f77d9', yellow: '#e8c63a', green: '#3fa454', purple: '#8b52c4', black: '#33363d', gray: '#a9adb5', white: '#e8eaee' }
  const swatch = (name: string) => SWATCH[short(name).toLowerCase()] ?? SWATCH.gray

  // --- drafts --------------------------------------------------------------
  // "slot|field" -> what it is to be
  let numbers = $state<Record<string, number>>({})
  let statDrafts = $state<Record<string, number>>({})
  let names = $state<Record<string, string>>({})          // "slot|name" and "slot|long_name"
  let about = $state<{ title?: string; text?: string }>({})
  const count = $derived(Object.keys(numbers).length + Object.keys(statDrafts).length + Object.keys(names).length + Object.keys(about).length)
  const put = <T,>(all: Record<string, T>, key: string, v: T, was: T) => { if (v === was) delete all[key]; else all[key] = v }

  // the colours that an edit goes to
  const slotsFor = (all: boolean) => all ? [base] : every ? colours.map(v => v.slot) : [slot]
  const fields = $derived(new Map((parts?.fields ?? []).map(f => [f.id, f])))
  const slotOfField = (f: string) => fields.get(f)?.all ? base : slot
  const number = (f: string) => numbers[`${slotOfField(f)}|${f}`] ?? parts!.slots[slotOfField(f)].values[f]
  function setNumber(f: string, v: number) {
    for (const s of slotsFor(!!fields.get(f)?.all)) put(numbers, `${s}|${f}`, v, parts!.slots[s].values[f])
  }
  const rowOf = (s: number) => stats?.stats.find(r => r.char_id === s)
  const savedStat = (r: StatRow, f: string): number => f.startsWith('chemistry.') ? r.chemistry[+f.slice(10)] : r[f]
  const stat = (f: string) => statDrafts[`${slot}|${f}`] ?? savedStat(rowOf(slot)!, f)
  function setStat(f: string, v: number) {
    for (const s of slotsFor(false)) put(statDrafts, `${s}|${f}`, v, savedStat(rowOf(s)!, f))
  }
  type NameKind = 'name' | 'long_name'
  const nameNow = (k: NameKind) => names[`${slot}|${k}`] ?? parts!.slots[slot][k].now
  function setName(k: NameKind, v: string) {
    for (const s of slotsFor(false)) put(names, `${s}|${k}`, v, parts!.slots[s][k].now)
  }
  const aboutNow = (k: 'title' | 'text') => about[k] ?? parts!.profile![k].now
  function setAbout(k: 'title' | 'text', v: string) { put(about as Record<string, string>, k, v, parts!.profile![k].now) }

  async function save(): Promise<boolean> {
    if (!parts || !count) return true
    busy = true; saveErr = ''; note = ''
    const drafts: CharacterDrafts = { slots: {}, stats: [], profile: Object.keys(about).length ? { ...about } : null }
    const of = (s: string) => (drafts.slots[s] ??= { values: {} })
    for (const [k, v] of Object.entries(numbers)) { const [s, f] = k.split('|'); of(s).values[f] = v }
    for (const [k, v] of Object.entries(names)) { const [s, f] = k.split('|'); of(s)[f as NameKind] = v }
    for (const [k, v] of Object.entries(statDrafts)) { const [s, f] = k.split('|'); drafts.stats.push({ row: +s, field: f, value: v }) }
    try {
      await api.saveCharacter(id, parts.stamp, drafts)
      cancel()
      await app.edited()
      await load()
      note = 'Saved'
      return true
    } catch (e: any) { saveErr = e.message; return false } finally { busy = false }
  }
  function cancel() { numbers = {}; statDrafts = {}; names = {}; about = {}; saveErr = '' }
  onMount(() => register({ count: () => count, save, discard: cancel }))

  // --- the list ------------------------------------------------------------
  const NO: Can = { ok: false, why: null, needs: null }
  const YES: Can = { ok: true, why: null, needs: null }
  const statsCan = $derived<Can>(parts?.stats === null || !app.canEditFile(parts?.stats ?? -1)
    ? { ...NO, why: 'A disc image can only be looked at. Extract the game to change it.', needs: 'folder' } : YES)
  const HANDS = ['left hand', 'right hand', 'left glove', 'right glove']
  const batHands = $derived(d?.parts.filter(p => p.bat_pose !== null && p.bat_pose !== undefined) ?? [])
  const cats = $derived([...new Set(d?.banks.map(b => b.category || 'other') ?? [])])
  const fieldsOf = (item: string) => (parts?.fields ?? []).filter(f => item === 'fielding' ? f.item === 'fielding' || f.item === 'running' : f.item === item)
  const statsIn = (item: string) => item === 'chemistry' ? (stats?.names ?? []).map((_, i) => 'chemistry.' + i) : [...ITEMS[item] ?? [], ...(item === 'fielding' ? ['fielding_flags'] : [])]

  // whether an item of one colour has edits that aren't saved
  function editedIn(item: string, s: number): boolean {
    const st = statsIn(item)
    return fieldsOf(item).some(x => `${x.all ? base : s}|${x.id}` in numbers) || st.some(x => `${s}|${x}` in statDrafts)
      || (item === 'name' && (`${s}|name` in names || `${s}|long_name` in names || Object.keys(about).length > 0))
  }
  // whether what is saved of one colour differs from the disc
  function differsIn(item: string, s: number): boolean {
    const p = parts?.slots[s], r = rowOf(s), about = parts?.profile
    if (!parts || !p) return false
    return fieldsOf(item).some(x => { const c = parts!.slots[x.all ? base : s]; return c.values[x.id] !== c.original[x.id] })
      || (!!r && statsIn(item).some(x => savedStat(r, x) !== parts!.original_stats[s]?.[x]))
      || (item === 'name' && (p.name.now !== p.name.original || p.long_name.now !== p.long_name.original
        || (!!about && (about.title.now !== about.title.original || about.text.now !== about.text.original))))
  }
  // the colours whose own values differ from the disc: a value that all share isn't one colour's
  const changedColours = $derived(colours.map(v => v.slot).filter(s => {
    const p = parts?.slots[s], r = rowOf(s)
    return !!p && (parts!.fields.some(x => !x.all && p.values[x.id] !== p.original[x.id])
      || (!!r && [...Object.keys(ITEMS), 'chemistry'].flatMap(statsIn).some(x => savedStat(r, x) !== parts!.original_stats[s]?.[x]))
      || p.name.now !== p.name.original || p.long_name.now !== p.long_name.original)
  }))
  const standing = (item: string): Standing => ({ mark: editedIn(item, slot) ? 'edited' : undefined, changed: differsIn(item, slot) })
  type Standing = { mark?: 'edited'; changed?: boolean }
  const touched = (ids: (number | undefined)[]) => ids.some(i => i !== undefined && app.modified.includes(i))
  const upper = (s: string) => s[0].toUpperCase() + s.slice(1)

  const groups = $derived.by<ListGroup[]>(() => {
    if (!d || !parts) return []
    const it = (iid: string, name: string, tag?: string | number, more: Partial<ListItem> = {}): ListItem => ({ id: iid, name, tag: tag === undefined ? undefined : String(tag), ...standing(iid), ...more })
    const looks = [
      it('body', 'Body', 'model', { changed: touched(d.models.map(m => m.entry)) }),
      ...(d.parts.length ? [it('hands', 'Hands and gloves', d.parts.length, { changed: touched(d.parts.map(p => p.entry)) })] : []),
      ...(batHands.length ? [it('bat', 'Bat')] : []),
      it('textures', 'Textures', tex?.textures.length, { changed: touched([texId ?? undefined]) }),
      ...(fieldsOf('size').length ? [it('size', 'Size')] : []),
    ]
    const st = stats ? [it('general', 'Class, weight, menu bars'), it('batting', 'Batting'), it('pitching', 'Pitching'), it('fielding', 'Fielding and running'), it('star', 'Star swing and pitch'), it('chemistry', 'Chemistry')] : []
    return [
      { id: 'looks', name: 'Looks', items: looks },
      { id: 'moves', name: 'Animations', items: cats.map(c => { const b = d!.banks.filter(x => (x.category || 'other') === c); return it('anim:' + c, upper(c), b.reduce((n, x) => n + x.playable, 0), { changed: touched(b.map(x => x.entry)) }) }) },
      { id: 'stats', name: 'Stats', items: st },
      { id: 'sounds', name: 'Sounds', items: d.sounds?.samples.length ? [it('voice', 'Voice', `${d.sounds.samples.length} clips`, { changed: touched([d.sounds.entry]) })] : [] },
      { id: 'menus', name: 'In the menus', items: [
        ...(parts.slots[base]?.name.now || parts.profile ? [it('name', 'Name and profile')] : []),
        ...PICTURES.flatMap(([iid, name]) => { const all = picturesOf(iid); return all.length ? [it(iid, name, all.length, { changed: all.some(p => p.changed) })] : [] }),
      ] },
      { id: 'files', name: 'Files', items: [it('files', 'Every file', d.files.length)] },
    ].filter(g => g.items.length)
  })

  // --- the pictures in the menus -------------------------------------------
  const PICTURES = [['pictures', 'Pictures'], ['captain', 'Captain pictures'], ['teams', 'Teams']]
  const picturesOf = (item: string) => pictures.filter(p => item === 'pictures' ? p.group === 'colour' && p.slot === slot : p.group === (item === 'teams' ? 'team' : item))
  const isPictures = $derived(PICTURES.some(([iid]) => iid === picked))
  const shownPictures = $derived(picturesOf(picked).map(p => ({ ...p, ...p.places[0], help: [p.help, sharedNote(p)].filter(Boolean).join(' ') })))
  // the teams one below the other
  const pictureSets = $derived.by<[string, typeof shownPictures][]>(() => {
    if (picked !== 'teams') return [['', shownPictures]]
    const sets = new Map<string, typeof shownPictures>()
    for (const p of shownPictures) { const team = p.label.split(',')[0]; sets.set(team, [...sets.get(team) ?? [], p]) }
    return [...sets]
  })
  const nameOf = (s: number) => colours.find(v => v.slot === s)?.name ?? `slot ${s}`
  const sharedNote = (p: CharacterPicture) => p.shared.length ? `The game has just one for ${[p.slot, ...p.shared].map(nameOf).join(' and ')}, so it changes for ${p.shared.length > 1 ? 'all of them' : 'both'}.` : ''
  async function changePicture(work: () => Promise<string>) {
    busy = true; note = ''; saveErr = ''
    try {
      const text = await work()
      await app.edited()
      await load()
      note = text
    } catch (e: any) { saveErr = e.message } finally { busy = false }
  }
  const replacePicture = (p: CharacterPicture, file: File) => changePicture(async () => {
    const fd = new FormData()
    fd.append('file', file)
    const r = await api.replaceMenuPicture(id, p, fd)
    const fits = r.source_width === p.width && r.source_height === p.height
    return `Replaced "${p.label}".` + (fits ? '' : ` Your picture was ${r.source_width}×${r.source_height} and is ${p.width}×${p.height} now.`)
  })

  const isHand = (role: string) => !!d?.parts.some(p => p.role === role)
  function select(item: string) {
    picked = item
    preset = false
    if (item === 'hands') { if (!isHand(modelRole)) modelRole = d!.parts[0].role; pose = undefined; return }
    if (item === 'bat') { const p = batHands.find(x => x.role === modelRole) ?? batHands[batHands.length - 1]; modelRole = p.role; pose = p.bat_pose!; return }
    pose = undefined
    if (isHand(modelRole)) modelRole = d!.models[0]?.role ?? ''
    if (item.startsWith('anim:')) {
      const own = d!.banks.filter(b => 'anim:' + (b.category || 'other') === item)
      if (!own.some(b => b.key === bank)) bank = own.find(b => b.playable)?.key ?? own[0].key
    }
  }

  // --- the model shown -----------------------------------------------------
  const model = $derived(d?.models.find(m => m.role === modelRole) ?? d?.parts.find(m => m.role === modelRole) ?? d?.models[0] ?? null)
  const isBody = $derived(!!d && d.models.some(m => m.role === modelRole))
  const LOW = 'low-detail model'
  // every colour has a whole low-detail model; the others share the model and have only textures, except for one like red Dry Bones
  const ownModel = (v: { slot: number; models: Record<string, number> | null }) =>
    v.models?.[modelRole] ?? (modelRole === LOW && v.slot !== base ? d?.files.find(f => f.slot === v.slot && f.role.startsWith(LOW))?.entry : undefined)
  const shownEntry = $derived(isBody && colour ? ownModel(colour) ?? model?.entry ?? null : model?.entry ?? null)
  const viewerBanks = $derived(d && isBody ? d.banks.map(b => ({ key: b.key, entry: b.entry, section: 0, label: b.label, sequences: b.playable })) : [])
  const viewerVariants = $derived(d && isBody ? d.variants.filter(v => v.slot !== base && (v.texture_entry !== null || ownModel(v) !== undefined))
    .map(v => ({ slot: v.slot, name: v.name, entry: v.texture_entry ?? undefined, model: ownModel(v) })) : [])
  const viewerParts = $derived(d && isBody ? d.viewer_parts.flatMap(p => [`L_${p}`, `R_${p}`]) : [])
  const variant = $derived(slot === base ? undefined : slot)
  const roleName = (role: string) => ({ model: 'close up', [LOW]: 'far away', 'body model (ARAM copy)': 'close up, second copy' })[role] ?? role

  // textures: the file of the model shown, or of the colour when that has its own. The hands use the body's
  const texId = $derived.by(() => {
    if (!d) return null
    const own = colour ? ownModel(colour) : undefined
    return own ?? (modelRole === LOW ? undefined : colour?.texture_entry) ?? (isBody ? model : d.models[0])?.entry ?? null
  })
  let tex = $state.raw<EntryDetail | null>(null)
  let modelFile = $state.raw<EntryDetail | null>(null)
  $effect(() => {
    const t = texId, m = shownEntry
    void app.version
    if (t !== null) api.entry(t).then(x => { if (t === texId) tex = x }).catch(() => {})
    if (m !== null) api.entry(m).then(x => { if (m === shownEntry) modelFile = x }).catch(() => {})
  })
  // after a file changed: the archive list, the page and the viewer read it again
  async function fileChanged() {
    await app.edited()
    filesRead++
    await load()
  }

  // --- the settings of the selected item -----------------------------------
  const rows = $derived.by<Row[]>(() => {
    if (!d || !parts) return []
    const out: Row[] = []
    const text = (rid: string, label: string, value: string | number) => out.push({ kind: 'text', id: rid, label, value: String(value) })
    if (['body', 'hands', 'bat'].includes(picked) && model) {
      const m = modelFile?.models.find(x => x.section === model.section)
      text('tris', 'Triangles', (m?.triangles ?? model.triangles).toLocaleString())
      text('size', 'File size', kb(modelFile?.size ?? model.size))
      text('tex', 'Textures', model.textures || "the body's")
      text('mesh', 'Made of', model.meshes.join(', '))
      return out
    }
    if (picked === 'chemistry' && stats) {
      stats.names.forEach((name, i) => {
        const f = 'chemistry.' + i
        const v = stat(f)
        out.push({ kind: 'number', id: f, label: name, value: v, unit: chem(v) === 'good' ? '♪' : chem(v) === 'bad' ? '✕' : ' ', min: 0, max: 255, can: statsCan, set: x => setStat(f, Math.round(x)) })
      })
      return out
    }
    if (stats) for (const f of ITEMS[picked] ?? []) {
      const options = f === 'character_class' ? CLASSES.map(upper) : CHOICES[f]
      if (options) {
        const v = stat(f)
        const list = options.map((n, i): [number, string] => [i, n])
        if (v >= options.length) list.push([v, String(v)])
        out.push({ kind: 'choice', id: f, label: PLAIN[f], value: v, options: list, can: statsCan, set: x => setStat(f, x) })
      } else out.push({ kind: 'number', id: f, label: PLAIN[f], value: stat(f), min: 0, max: mostOf(f), can: statsCan, set: x => setStat(f, Math.round(x)) })
    }
    let head = ''
    for (const f of fieldsOf(picked)) {
      if (f.head !== head) { head = f.head; out.push({ kind: 'head', id: 'head:' + head, label: head, note: HEADS[head] + (f.all && many ? ` All ${colours.length} colours share it.` : '') }) }
      const whole = f.step === 1
      out.push({ kind: 'number', id: f.id, label: f.label, value: number(f.id), unit: f.unit, step: f.step, min: f.min, max: f.max, can: f.can, set: x => setNumber(f.id, whole ? Math.round(x) : x) })
    }
    return out
  })
  const HEADS: Record<string, string> = {
    'How large it is drawn': 'In a match, a larger character also reaches farther. Height is used for some catches and minigames, and changes nothing you see.',
    'Reach to a ball': 'Times the size in a match. The game has a smallest for some of these.',
    'Size to a pitch': 'How close a pitch has to come to hit the batter.',
    'Charging a swing': 'Counted from the start of the charge. The game counts 60 frames a second.',
    "In the batter's box": 'How far the batter can move from the middle. The game also judges the timing of a hit by the first two.',
    Sliding: 'The game counts 60 frames a second.',
    'Between bases': '',
    'Knocked over by a runner': 'The game counts 60 frames a second.',
  }
  const TITLES: Record<string, [string, string?]> = {
    body: ['Body', 'The model of the character.'], hands: ['Hands and gloves', 'Each is a model of its own, attached to a wrist.'],
    bat: ['Bat', 'The bat is part of the model of the hand that holds it, so a new bat comes with a new hand.'],
    textures: ['Textures'], size: ['Size'], general: ['Class, weight, menu bars', 'The bars are only for show, in the menus.'], batting: ['Batting'], pitching: ['Pitching'],
    fielding: ['Fielding and running'], star: ['Star swing and pitch'],
    chemistry: ['Chemistry', '90 and up is good chemistry (♪), 20 and down is bad (✕). The other character has a number for this one too, on their own page.'],
    voice: ['Voice', 'Every clip the game plays for them.'], name: ['Name and profile'],
    pictures: ['Pictures', 'The game has these as pictures, the name too. Yours is made to fit the size of the game\'s, and see-through parts stay see-through.'],
    captain: ['Captain pictures', 'What the game shows of them as a captain.'],
    teams: ['Teams', 'A captain has four teams to choose from. The game has these pictures in two files, and both change.'],
    files: ['Every file', "The files that the game's tables tie to this character."],
  }
  const title = $derived(picked.startsWith('anim:') ? [upper(picked.slice(5)) + ' animations', ''] : TITLES[picked])

  // which colours a change of this item reaches
  const ONE = ['size', 'general', 'batting', 'pitching', 'fielding', 'star', 'chemistry']
  const reach = $derived.by(() => {
    if (!many || !d || !colour) return ''
    const all = `All ${colours.length} colours share `
    if (picked === 'body') return shownEntry === d.models.find(m => m.role === modelRole)?.entry
      ? modelRole === LOW ? `Only ${colour.name}: each colour has its own.` : all + 'this model.' + (colours.some(v => v.models) ? ` ${colours.filter(v => v.models).map(v => v.name).join(' and ')} has one of its own.` : '')
      : `Only ${colour.name}: this colour has a model of its own.`
    if (picked === 'hands' || picked === 'bat') return all + 'these models.'
    if (picked === 'textures') return `Only ${colour.name}: each colour has its own.`
    if (picked.startsWith('anim:')) return all + 'these animations.'
    if (picked === 'voice') return all + 'these clips.'
    if (picked === 'pictures') return `Only ${colour.name}: each colour has its own.`
    return ''
  })
  const oneColour = $derived(many && (ONE.includes(picked) || picked === 'name'))

  // the numbers the disc has, as edits
  const canPutBack = $derived(['size', ...Object.keys(ITEMS), 'chemistry', 'name'].includes(picked) && slotsFor(false).some(s => differsIn(picked, s)))
  function putBack() {
    for (const s of slotsFor(false)) {
      const c = parts!.slots[s]
      for (const f of fieldsOf(picked)) {
        const at = f.all ? base : s, of = parts!.slots[at]
        put(numbers, `${at}|${f.id}`, of.original[f.id], of.values[f.id])
      }
      const r = rowOf(s)
      if (r) for (const f of statsIn(picked)) put(statDrafts, `${s}|${f}`, parts!.original_stats[s][f], savedStat(r, f))
      if (picked === 'name') for (const k of ['name', 'long_name'] as const) put(names, `${s}|${k}`, c[k].original, c[k].now)
    }
    if (picked === 'name' && parts!.profile) for (const k of ['title', 'text'] as const) setAbout(k, parts!.profile[k].original)
  }

  // --- replace, restore ----------------------------------------------------
  let slots = $state.raw<SlotInfo[]>([])
  let canClone = $state(false)
  let ways = $state(false)
  let copying = $state(false)      // the dialog is open
  let target = $state(0)           // the slot that is replaced: one of this character's colours
  let copy = $state(true)
  async function loadSlots() { try { const r = await api.characters(); slots = r.slots; canClone = r.editable } catch { canClone = false } }
  const slotOf = (n: number) => slots.find(s => s.slot === n)
  const own = $derived(colours.flatMap(v => slotOf(v.slot) ?? []))
  const copies = $derived(own.filter(s => s.clone_of !== null))
  const picks = $derived<Pick[]>(slots.filter(s => s.slot !== target).map(s => {
    const c = app.roster.find(c => c.slots.some(x => x.slot === s.slot))
    return { id: s.slot, name: s.name, note: s.clone_of_name ? `a copy of ${s.clone_of_name}` : undefined, model: c && characterShot(c, s.slot), tex: c?.thumb }
  }))
  const whyNoCopy = $derived(canClone ? own.length && copies.length === own.length ? 'It is a copy already. Restore it first.' : ''
    : app.game?.layout === 'decomp' ? 'In a code mod, change the character tables in the source instead.' : 'Extract the game to change it.')
  const REPLACE: Question = { title: 'Replace the character?', save: 'Save first', other: 'Throw away', discard: true }
  async function pickCopy() {
    ways = false
    if (whyNoCopy || !(await mayGo(REPLACE))) return
    target = own.find(s => s.slot === slot && s.clone_of === null)?.slot ?? own.find(s => s.clone_of === null)?.slot ?? 0
    copying = true
  }
  async function reread() { await app.cloned(); filesRead++; await load() }
  const changed = $derived(copies.length > 0 || !!parts?.changed || pictures.some(p => p.changed) || touched(d?.files.map(f => f.entry) ?? []))
  const RESTORE: Question = { title: 'Restore the character?', save: 'Save first', other: 'Throw away', discard: true }
  async function restore() {
    if (!(await mayGo(RESTORE))) return
    busy = true; note = ''; saveErr = ''
    try { await api.restoreWholeCharacter(id); await reread(); note = `${d!.name} is as on the disc again. Undo takes that back.` } catch (e: any) { saveErr = e.message } finally { busy = false }
  }
  const view: Can = { ok: false, why: 'A disc image can only be looked at. Extract the game to change it.', needs: 'folder' }
  const actions = $derived.by<Action[]>(() => !d ? [] : [
    { id: 'duplicate', label: 'Duplicate', can: { ...NO, why: "Not possible yet: the game has a place for each of its characters and none to spare. Replace… puts a copy in another one's place." }, run: () => {} },
    { id: 'replace', label: 'Replace…', can: app.canEdit ? YES : view, run: () => (ways = !ways), title: 'With a copy of another character, or your own model' },
    { id: 'delete', label: 'Delete', can: { ...NO, why: 'The game needs all of its characters, so one can only be replaced.' }, run: () => {} },
    { id: 'restore', label: `Restore ${d.name}`, can: !app.canEdit ? view : changed && !busy ? YES : { ...NO, why: 'Nothing was changed.' }, run: restore, title: 'Puts back everything that the disc has of this character, in every colour' },
  ])
  // Add… on the gallery leads here
  $effect(() => {
    if (!d || !parts) return
    if (router.tab === 'copy' && own.length) { setTab(''); pickCopy() }
    if (router.tab === 'animation' && cats.length && !picked.startsWith('anim:')) select('anim:' + cats[0])
  })

  // --- files ---------------------------------------------------------------
  let exportMsg = $state('')
  let exporting = $state(false)
  async function exportAll(what: string) {
    if (!d) return
    exporting = true; exportMsg = 'exporting…'
    try { const r = await api.exportCharacter(d.id, what); exportMsg = `${r.written.length} files written to ${r.dest}\\${d.name}` }
    catch (e: any) { exportMsg = e.message } finally { exporting = false }
  }
  // Copies (same role, size and slot) show as one row.
  // A file is called what its own page calls it, without the character's name.
  const fileName = (f: RosterFile) => {
    const e = app.entries.get(f.entry)
    return e ? upper(app.nameOf(e).replace(/^.*? - /, '')) : f.role
  }
  const fileKind = (f: RosterFile) => app.entries.get(f.entry)?.category || KIND_LABEL[f.kind] || f.kind
  type FileRow = { first: RosterFile; entries: number[] }
  const fileRows = $derived.by(() => {
    const all = new Map<string, FileRow>()
    for (const f of d?.files ?? []) {
      const k = `${f.role}|${f.size}|${f.slot}`
      const r = all.get(k)
      if (r) r.entries.push(f.entry)
      else all.set(k, { first: f, entries: [f.entry] })
    }
    return [...all.values()]
  })

  const pos = $derived(app.roster.findIndex(c => c.id === id))
  const prev = $derived(pos > 0 ? app.roster[pos - 1] : null)
  const next = $derived(pos >= 0 && pos < app.roster.length - 1 ? app.roster[pos + 1] : null)
  const good = $derived(stats && rowOf(slot) ? stats.names.filter((_, i) => chem(stat('chemistry.' + i)) === 'good') : [])
  const bad = $derived(stats && rowOf(slot) ? stats.names.filter((_, i) => chem(stat('chemistry.' + i)) === 'bad') : [])
  const flags = $derived(stats && rowOf(slot) ? stat('fielding_flags') : 0)
  const bankList = $derived(d?.banks.filter(b => 'anim:' + (b.category || 'other') === picked) ?? [])
  const bankFile = $derived(bankList.find(b => b.key === bank)?.entry)
  const bankClips = $derived(clips.filter(c => c.bank === bank))
  const clipName = (n: string) => n.split(' / ').pop() ?? n
</script>

<svelte:window onkeydown={e => { if (ways && e.key === 'Escape') { e.preventDefault(); ways = false } }} />

{#if err}
  <div class="card warn">{err}</div>
{:else}
  <div class="pagehead">
    <div>
      <h1>{d?.name ?? app.roster[pos]?.name ?? ' '}</h1>
      <div class="dim small">{#if d}character {d.id + 1} of 32 · roster slot {slot}{#if many}{' · '}{colours.length} colours{/if}{#each copies as s (s.slot)}{' · '}{own.length > 1 ? `${s.name} is ` : ''}a copy of {s.clone_of_name}{/each}{:else}loading…{/if}</div>
    </div>
    <div class="row">
      <button onclick={() => exportAll('models,textures,sounds')} disabled={!d || exporting} title="Writes the model (glb and dae with every animation, obj), textures, colour variants and voice clips into the extracted folder">Download everything</button>
      <button onclick={() => exportAll('dolphin')} disabled={!d || exporting} title="Writes every texture of this character with Dolphin's dump names into extracted/dolphin, in a folder named after the game's ID that you can drop into Dolphin's Load/Textures">Dolphin texture pack</button>
      {#if exportMsg}<span class="dim small">{exportMsg}</span>{/if}
    </div>
  </div>
  <div class="small">
    {#if prev}<a href={to('characters', prev.id)}>← {prev.name}</a>{/if}
    {#if prev && next} · {/if}
    {#if next}<a href={to('characters', next.id)}>{next.name} →</a>{/if}
  </div>

  {#if d && parts}
    <div class="acts">
      <ActionBar {actions} />
      {#if many}
        <div class="colours" role="group" aria-label="Colour">
          <span class="dim small">Colour</span>
          {#each colours as v (v.slot)}<button class="chip" class:on={slot === v.slot} aria-pressed={slot === v.slot} onclick={() => (slot = v.slot)}><i style="background:{swatch(v.name)}"></i>{short(v.name)}{#if changedColours.includes(v.slot)}<span class="dot" title="Has changed numbers or names"></span>{/if}</button>{/each}
        </div>
      {/if}
    </div>
    {#if ways}
      <div class="ways">
        <button class="way" disabled={!!whyNoCopy} onclick={pickCopy}><b>A copy of another character</b><span class="dim small">{whyNoCopy || 'It looks and moves like the other one. The name, stats, voice and menu pictures stay.'}</span></button>
        <button class="way" onclick={() => { ways = false; select('body') }}><b>Your own model</b><span class="dim small">A .glb file, made from the game's model in Blender. Goes to Body, where you choose it.</span></button>
      </div>
    {/if}

    <div class="frame"><div class="editor">
      <div class="side list"><PartList {groups} selected={picked} {preset} onselect={select} /></div>
      <div class="middle">
        {#if picked === 'files'}
          <div class="files">
            <table>
              <thead><tr><th>What</th><th>For</th><th>Type</th><th>Size</th><th></th></tr></thead>
              <tbody>
                {#each fileRows as r (`${r.first.role}|${r.first.size}|${r.first.slot}`)}
                  <tr>
                    <td><a href={to('file', r.first.entry)}>{fileName(r.first)}</a>{#if touched(r.entries)} <span class="dot" title="changed"></span>{/if}</td>
                    <td class="dim">{r.first.slot === null ? '' : colours.find(v => v.slot === r.first.slot)?.name ?? `slot ${r.first.slot}`}</td>
                    <td class="dim">{fileKind(r.first)}{#if r.first.textures} · {r.first.textures} tex{/if}{#if r.first.audio} · {r.first.audio} clips{/if}{#if r.entries.length > 1} · {r.entries.length} copies{/if}</td>
                    <td class="dim">{kb(r.first.size)}</td>
                    <td><a href={urls.data(r.first.entry)}>download</a></td>
                  </tr>
                {/each}
              </tbody>
            </table>
          </div>
        {:else if isPictures}
          <div class="files grid">{#each pictureSets as [head, set] (head)}{#if head}<h3>{head}</h3>{/if}<PictureGrid pictures={set} who={picked === 'pictures' ? colour?.name ?? d.name : d.name} {busy} onreplace={replacePicture} onrestore={p => changePicture(async () => { await api.restoreMenuPicture(id, p); return `Restored "${p.label}".` })} />{/each}</div>
        {:else if model}
          {#key model.entry + ':' + model.section + ':' + app.undos + ':' + filesRead}
            <ModelViewer entry={model.entry} models={model.models} banks={viewerBanks} parts={viewerParts} variants={viewerVariants} fill {variant} bind:bank bind:clip bind:playedBank bind:clipList={clips} {pose} />
          {/key}
        {/if}
      </div>
      <div class="side right">
        <Inspector title={title[0] ?? ''} help={title[1]} {rows}>
          {#snippet lead()}
          {#if reach}<p class="reach small">{reach}</p>{/if}
          {#if oneColour && colour}
            <div class="reach small">
              {every ? `Edits go to all ${colours.length} colours.` : `Edits go to ${colour.name} only.`}
              <label><input type="checkbox" bind:checked={every}> Edit all {colours.length} colours together</label>
            </div>
          {/if}
          {/snippet}

          {#if picked === 'body' || picked === 'hands' || picked === 'bat'}
            <div class="show">
              <span class="dim small">Shown</span>
              {#if picked === 'body'}
                {#each d.models as m}<button class="chip" class:on={modelRole === m.role} onclick={() => (modelRole = m.role)}>{upper(roleName(m.role))}</button>{/each}
              {:else if picked === 'hands'}
                {#each [...d.parts].sort((a, b) => HANDS.indexOf(a.role) - HANDS.indexOf(b.role)) as p}<button class="chip" class:on={modelRole === p.role} onclick={() => { modelRole = p.role; pose = undefined }} title={p.poses ? `${p.poses} hand poses` : undefined}>{upper(p.role)}</button>{/each}
              {:else}
                {#each batHands as p}<button class="chip" class:on={modelRole === p.role} onclick={() => { modelRole = p.role; pose = p.bat_pose! }}>{upper(p.role)}</button>{/each}
              {/if}
            </div>
            {#if picked === 'body'}<p class="dim small">The game shows the simpler model for players farther away, such as the pitcher. Replace changes the one that is shown.</p>{/if}
            {#if model && shownEntry !== null}
              {#if app.canEdit}<ReplaceModel id={shownEntry} section={model.section} copies={modelFile?.copies ?? []} onchanged={fileChanged} />{:else}<a class="btn" href={urls.glb(shownEntry, model.section)}>Download this model (.glb)</a>{/if}
              <p class="small"><a href={to('file', shownEntry)}>Open its file</a><br><AssetName id={shownEntry} /></p>
            {/if}
          {:else if picked === 'textures'}
            <div class="show">
              <span class="dim small">Of the model</span>
              {#each d.models.filter(m => !m.role.includes('ARAM')) as m}<button class="chip" class:on={modelRole === m.role} onclick={() => (modelRole = m.role)}>{upper(roleName(m.role))}</button>{/each}
            </div>
            <p class="dim small">The game shows the far-away model for players farther away, such as the pitcher. It has textures of its own.</p>
            {#if tex}
              {#key tex.id}<FileTextures d={tex} onchanged={fileChanged} />{/key}
              <p class="small"><a href={to('file', tex.id)}>Open their file</a><br><AssetName id={tex.id} /></p>
            {/if}
          {:else if picked.startsWith('anim:')}
            {#if bankList.length > 1}
              <label class="show"><span class="dim small">Set</span> <select bind:value={bank}>{#each bankList as b}<option value={b.key}>{b.label} · {b.playable}</option>{/each}</select></label>
            {/if}
            <div class="clips" role="group" aria-label="Animations">
              {#each bankClips as c (c.name)}<button class:on={clip === c.name} aria-pressed={clip === c.name} onclick={() => (clip = c.name)}><span>{clipName(c.name)}</span><span class="dim small">{c.frames} frames</span></button>{:else}<p class="dim small">loading…</p>{/each}
            </div>
            {#if bankFile !== undefined}<p class="small"><AssetName id={bankFile} /></p>{/if}
            {#if router.tab === 'animation' && app.canAdd}<p class="guide small">Play the animation that yours starts from. Then press <b>Add a new animation…</b> below.</p>{/if}
            {#if app.canEdit && clip && playedBank && isBody && model}
              <ReplaceAnimation id={model.entry} section={model.section} bank={playedBank} {clip} onchanged={fileChanged} />
            {/if}
          {:else if picked === 'fielding' && stats}
            <div class="abilities">
              <b>Abilities</b>
              {#each stats.abilities as name, i}
                {#if !name.startsWith('unassigned')}<label><input type="checkbox" checked={!!((flags >> i) & 1)} disabled={!statsCan.ok} onchange={() => setStat('fielding_flags', flags ^ (1 << i))}> {upper(name)}</label>{/if}
              {/each}
            </div>
          {:else if picked === 'chemistry'}
            <p class="small"><span class="ok">Good with:</span> {good.join(', ') || 'nobody'}<br><span class="warn">Bad with:</span> {bad.join(', ') || 'nobody'}</p>
          {:else if picked === 'voice' && d.sounds}
            <VoiceClips sounds={d.sounds} onchanged={fileChanged} />
          {:else if picked === 'name'}
            {@const off = !parts.words.ok}
            {#if off}<p class="small">{parts.words.why}</p>{/if}
            <label class="words">Name <input type="text" value={nameNow('name')} disabled={off} oninput={e => setName('name', e.currentTarget.value)}></label>
            <p class="dim small">On the stars screens of Challenge mode{many ? `, which have the name of ${d.variants.find(v => v.slot === base)?.name ?? 'the first colour'} for every colour` : ''}. The name on the character select screen is a picture, under Pictures, and sentences have names of their own: those stay.</p>
            <label class="words">Name in full <input type="text" value={nameNow('long_name')} disabled={off} oninput={e => setName('long_name', e.currentTarget.value)}></label>
            <p class="dim small">From a second list of names, which tells some colours apart. Where the game shows it isn't known.</p>
            {#if parts.profile}
              <div class="head"><b>Profile</b><p class="dim small">In the Records book.{many ? ` All ${colours.length} colours share it.` : ''}</p></div>
              <label class="words">Heading <input type="text" value={aboutNow('title')} disabled={off} oninput={e => setAbout('title', e.currentTarget.value)}></label>
              <label class="words">Text <textarea rows="9" disabled={off} value={aboutNow('text')} oninput={e => setAbout('text', e.currentTarget.value)}></textarea></label>
              <p class="dim small">The game doesn't break lines by itself, so keep them about as long as they were.</p>
            {/if}
            <p class="small"><a href={to('text')}>All of the game's text</a></p>
          {:else if picked === 'files'}
            <div class="row">
              <button onclick={() => exportAll('files')} disabled={exporting}>Export all files to a folder</button>
              <button onclick={() => exportAll('textures')} disabled={exporting}>Export textures as PNG</button>
              <button onclick={() => exportAll('sounds')} disabled={exporting}>Export all clips as WAV</button>
            </div>
            {#if exportMsg}<p class="dim small">{exportMsg}</p>{/if}
          {/if}
          {#if canPutBack}<button class="back" onclick={putBack} disabled={busy}>Put the disc's {picked === 'name' ? 'texts' : 'numbers'} back</button>{/if}
        </Inspector>
      </div>
    </div></div>

    <div class="savebar" role="status">
      {#if count}
        <span>{count} edit{count === 1 ? '' : 's'} not saved</span>
        <button class="primary" onclick={save} disabled={busy}>Save</button>
        <button onclick={cancel} disabled={busy}>Cancel</button>
      {/if}
      {#if saveErr}<span class="warn">{saveErr}</span>{:else if note}<span class="dim">{note}</span>{/if}
    </div>
  {/if}
{/if}

{#if copying && d}
  <CopyDialog title={`Replace ${slotOf(target)?.name ?? d.name} with a copy of…`} items={picks} onclose={() => (copying = false)} onpick={async p => { await api.cloneCharacter(p.id, target, copy); await reread() }}>
    {#snippet about(p)}
      <p>{slotOf(target)?.name ?? d!.name} then looks and moves like {p ? p.name : 'the character you pick'}. The name, stats, voice and menu pictures stay.</p>
      {#if own.length > 1}<label>Colour to replace <select bind:value={target}>{#each own as s (s.slot)}<option value={s.slot} disabled={s.clone_of !== null}>{s.name}{s.clone_of !== null ? ' (a copy already)' : ''}</option>{/each}</select></label><br>{/if}
      <label><input type="checkbox" bind:checked={copy}> Copy the files, so that you can recolour it without changing the other one (hands, gloves and bat stay shared)</label>
    {/snippet}
  </CopyDialog>
{/if}

<style>
  .acts { display: flex; align-items: flex-start; justify-content: space-between; gap: 10px 20px; flex-wrap: wrap; margin: 12px 0 10px; }
  .colours { display: flex; align-items: center; gap: 6px; flex-wrap: wrap; }
  .colours i { display: inline-block; width: 12px; height: 12px; border-radius: 6px; margin-right: 6px; vertical-align: -1px; border: 1px solid rgba(255, 255, 255, .3); }
  .ways { display: grid; grid-template-columns: repeat(auto-fit, minmax(260px, 1fr)); gap: 8px; max-width: 760px; margin-bottom: 10px; }
  .way { display: flex; flex-direction: column; gap: 2px; text-align: left; padding: 10px 12px; }
  .frame { container-type: inline-size; }
  .editor { display: grid; grid-template-columns: 220px minmax(0, 1fr) 320px; grid-template-rows: minmax(0, 1fr); height: max(480px, 100vh - 285px); border: 1px solid var(--line); border-radius: var(--radius); overflow: hidden; background: var(--panel); }
  .side { min-width: 0; min-height: 0; overflow-y: auto; padding: 10px 12px; }
  .side.list { padding: 4px; overflow: hidden; }
  .middle { min-width: 0; min-height: 0; border: solid var(--line); border-width: 0 1px; }
  .files { height: 100%; overflow: auto; padding: 6px 8px; }
  .files.grid { padding: 14px 16px; }
  .files h3 { margin: 18px 0 8px; font-size: 14px; }
  .files h3:first-child { margin-top: 0; }
  table { width: 100%; }
  td { padding: 4px 10px; }
  td:nth-last-child(-n+2) { white-space: nowrap; }
  .dot { display: inline-block; width: 8px; height: 8px; border-radius: 4px; background: #3fb950; margin-left: 4px; }
  .right p { margin: 6px 0; }
  .reach { border-left: 3px solid var(--acc); padding: 4px 8px; background: var(--panel2); }
  .reach label { display: block; margin-top: 4px; }
  .show { display: flex; align-items: center; gap: 6px; flex-wrap: wrap; margin: 4px 0; }
  .show select { flex: 1; min-width: 0; padding: 3px 6px; }
  .clips { max-height: 240px; overflow-y: auto; border: 1px solid var(--line); border-radius: 6px; padding: 3px; }
  .clips button { display: flex; justify-content: space-between; gap: 8px; width: 100%; padding: 3px 8px; background: none; border-color: transparent; text-align: left; }
  .clips button.on { background: var(--sel); border-color: var(--acc); }
  .abilities { display: grid; grid-template-columns: repeat(auto-fill, minmax(130px, 1fr)); gap: 4px 10px; border-top: 1px solid var(--line); padding-top: 8px; }
  .abilities b { grid-column: 1 / -1; }
  .words { display: flex; flex-direction: column; gap: 3px; margin: 6px 0; }
  .words input { width: 100%; }
  textarea { width: 100%; resize: vertical; background: var(--bg); color: var(--fg); border: 1px solid var(--line); border-radius: 6px; padding: 6px 8px; font: inherit; }
  .head { border-top: 1px solid var(--line); margin-top: 8px; padding-top: 8px; }
  .back { align-self: flex-start; font-size: 12px; padding: 4px 10px; }
  .savebar { display: flex; align-items: center; gap: 10px; flex-wrap: wrap; margin-top: 8px; min-height: 34px; }
  @container (max-width: 960px) {
    .editor { grid-template-columns: 190px minmax(0, 1fr); grid-template-rows: minmax(300px, 1fr) 260px; height: max(620px, 100vh - 200px); }
    .side.right { grid-column: 1 / -1; border-top: 1px solid var(--line); }
  }
</style>
