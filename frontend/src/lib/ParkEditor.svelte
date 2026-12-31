<script lang="ts">
  // What stands in a park: a list of the things, the park in 3D and the selected one's settings.
  // Edits stay on this page until Save, which is one step for Undo.
  import { onMount, untrack } from 'svelte'
  import { showLamp } from './stadiumScene'
  import { api, urls, type Can, type Fence, type FenceDraft, type FenceMove, type FenceProblem, type Park, type ParkAim, type ParkDrafts, type ParkExtras as Extras, type ParkKind, type ParkPart, type ParkRules, type PropModel, type StadiumDetail } from './api'
  import { app } from './state.svelte'
  import { go, to } from './router.svelte'
  import { register } from './unsaved.svelte'
  import { modesOf, type Action, type ListGroup, type Row } from './parts'
  import { bend, direction, fenceAt, slotFence } from './fence'
  import { VIEW_HELP, type TagLegend } from './scene3d'
  import ActionBar from './ActionBar.svelte'
  import Inspector from './Inspector.svelte'
  import ParkExtras from './ParkExtras.svelte'
  import PartList from './PartList.svelte'
  import ParkScene, { around, type Layers, type SceneAim, type SceneFence, type SceneItem } from './ParkScene.svelte'

  let { stadium, entry, night, wallFrame, park, onpark, copyOf = $bindable(null) }: {
    stadium: StadiumDetail
    wallFrame: number
    entry: number                   // the park's file that is shown
    night: boolean
    park: Park
    onpark: (p: Park) => void       // the park as it is after a save
    copyOf?: string | null          // the park that this one was replaced with
  } = $props()

  /** A thing as it is on this page. */
  interface Item {
    id: string
    from: number | null             // its row, or the row it was copied from
    pos: number[]; rot: number; scale: number[]; fields: Record<string, number>
    area: number[][]; areaAt: number[]   // the area it walks in, when it stands at `areaAt`
    shaped: boolean                 // its corners were moved on their own
    was: ParkPart | null            // as it is in the game; null for a new one
  }
  const YES: Can = { ok: true, why: null, needs: null }
  const no = (why: string): Can => ({ ok: false, why, needs: null })

  let drafts = $state<Record<string, Item[]>>({})
  let rules = $state<Record<string, Record<string, number>>>({})   // each set of rules as it is on this page
  let selected = $state<string | null>(null)
  let layout = $state('')
  let situation = $state('fielders')   // when the fielders stand where they are shown
  let hidden = $state<Record<string, boolean>>({})
  let layers = $state<Layers>({ field: true, ground: false, foul: false, scenery: true, points: false })
  let fullGrown = $state(false)
  let animate = $state(true)
  let lit = $state(true)
  let mode = $state<'move' | 'turn' | 'area'>('move')
  let busy = $state(false)
  let err = $state('')
  let note = $state('')
  let legend = $state.raw<TagLegend[]>([])
  let names = $state.raw<Record<string, string>>({})
  let view = $state<ParkScene>()
  let made = 0

  const itemOf = (p: ParkPart, id: string, was: ParkPart | null): Item =>
    ({ id, from: p.row, pos: [...p.pos], rot: p.rot, scale: [...p.scale], fields: { ...p.fields }, area: p.area, areaAt: [...p.pos], shaped: false, was })
  const start = (p: Park) => Object.fromEntries(p.kinds.map(k => [k.id, k.parts.map(x => itemOf(x, `${k.id}:${x.row}`, x))]))

  const startRules = (p: Park) => Object.fromEntries(p.rules.map(r => [r.id, Object.fromEntries(r.rules.map(x => [x.id, x.value]))]))

  // The fence: where its points are, what its stretches are, and whether the picture goes along.
  let fence = $state.raw<Fence | null>(null)
  let bent = $state<FenceDraft>({ stamp: '', points: [], surfaces: [], picture: true })
  let problems = $state.raw<FenceProblem[]>([])
  let fenceShown = $state(true)
  const startFence = (f: Fence): FenceDraft => ({ stamp: f.stamp, picture: f.picture, points: f.points.map(p => ({ out: p.out, lift: p.lift })), surfaces: f.stretches.map(s => s.surface) })
  let reads = 0, fenceRead = $state(false)
  async function readFence() {
    const my = ++reads
    const f = await api.fence(stadium.id).catch(() => null)
    if (my !== reads) return
    if (f && f.stamp !== bent.stamp) bent = startFence(f)   // else a save was refused, and the edits stay
    fence = f; fenceRead = true
    copyOf = f?.copy_of ?? null
  }
  $effect(() => { void app.undos; void stadium.id; untrack(readFence) })
  /** The fence, when the file that is shown has it. */
  const here = $derived(fence?.files.includes(entry) ? fence : null)
  const fenceEdits = $derived(!fence || bent.stamp !== fence.stamp ? 0
    : fence.points.filter((p, i) => p.out !== bent.points[i].out || p.lift !== bent.points[i].lift).length
    + fence.stretches.filter((s, i) => s.surface !== bent.surfaces[i]).length + Number(bent.picture !== fence.picture))
  // what a player would notice about it, a moment after the last change
  $effect(() => {
    const d = $state.snapshot(bent), id = stadium.id
    if (!fenceEdits) { problems = []; return }
    let live = true
    const t = setTimeout(() => api.checkFence(id, d).then(r => { if (live) problems = r.problems }, () => {}), 350)
    return () => { live = false; clearTimeout(t) }
  })

  // what the line below the park says was undone
  $effect(() => { if (app.undos) { note = ''; err = '' } })

  // the park was read, or read again after a save or an undo
  $effect.pre(() => {
    const p = park
    untrack(() => {
      drafts = start(p)
      rules = startRules(p)
      if (!p.layouts.some(l => l[0] === layout)) layout = p.layouts[0]?.[0] ?? ''
      if (selected && !find(selected) && !stays(selected)) selected = null
    })
  })

  const kinds = $derived(park.kinds.filter(k => (!k.layout || k.layout === layout) && (!k.situation || k.situation === situation)))
  const stands = $derived(kinds.filter(k => !k.situation))      // what belongs to this park
  /** Shows the fielders of another situation, with the same one selected when it is there too. */
  function showSituation(id: string) {
    const name = kind?.situation ? kind.names[place] : null
    situation = id
    if (name === null) return
    const n = park.kinds.find(k => k.id === id)?.names.indexOf(name) ?? -1
    selected = n < 0 ? null : `${id}:${n}`
  }
  const editable = $derived<Can>(park.kinds[0]?.edit ?? park.rules[0]?.edit ?? YES)
  const kindOf = (id: string) => park.kinds.find(k => id.startsWith(k.id + ':'))
  function find(id: string): Item | undefined { const k = kindOf(id); return k && drafts[k.id]?.find(i => i.id === id) }
  const item = $derived(selected ? find(selected) : undefined)
  const kind = $derived(selected ? kindOf(selected) : undefined)
  const place = $derived(kind && item ? drafts[kind.id].findIndex(i => i.id === item.id) : -1)

  const held = $derived(kind?.held.find(h => h[0] === place)?.[1])   // why the selected one can't be moved

  const same = (a: number[], b: number[]) => a.every((v, i) => v === b[i])
  const areaOf = (i: Item) => i.area.map(([x, z]) => [x + i.pos[0] - i.areaAt[0], z + i.pos[2] - i.areaAt[2]])
  const reshaped = (i: Item) => i.shaped && !(i.was && same(areaOf(i).flat(), i.was.area.flat()))
  const edited = (i: Item) => !!i.was && !(!reshaped(i) && same(i.pos, i.was.pos) && i.rot === i.was.rot && same(i.scale, i.was.scale) && Object.entries(i.was.fields).every(([k, v]) => i.fields[k] === v))
  function changesOf(k: ParkKind): number {
    const now = drafts[k.id] ?? []
    return now.filter(i => !i.was || edited(i)).length + k.parts.length - now.filter(i => i.was).length
  }
  const rulesChanged = (s: ParkRules) => Object.fromEntries(s.rules.filter(r => rules[s.id]?.[r.id] !== r.value).map(r => [r.id, rules[s.id][r.id]]))
  const count = $derived(park.kinds.reduce((n, k) => n + changesOf(k), 0) + park.rules.reduce((n, s) => n + Object.keys(rulesChanged(s)).length, 0) + fenceEdits)
  const rulesOf = (k: ParkKind | undefined) => park.rules.filter(s => s.kind === (k?.id ?? null))
  const differs = (k: ParkKind) => k.changed || rulesOf(k).some(s => s.changed)

  const fieldOf = (k: ParkKind) => k.fields.find(f => !f.layout || f.layout === layout)
  function nameOf(k: ParkKind, i: Item, n: number): string {
    if (k.situation) return k.names[n]
    if (k.names.length) return `${k.name} ${k.names[n]}`
    const f = fieldOf(k), what = f?.options.find(o => o[0] === i.fields[f.id])?.[1]
    return what ? `${n + 1}. ${what}` : `${k.name} ${n + 1}`
  }
  const away = (p: number[]) => `${Math.hypot(p[0], p[2]).toFixed(1)} m`
  const onFence = (id: string | null) => !!id?.startsWith('fence:')
  const PARK = 'park:'
  const stays = (id: string | null) => onFence(id) || !!id?.startsWith(PARK)   // whatever else changes
  const FENCE = 'fence:all'
  const field = (angle: number) => { const d = angle / Math.PI * 180; return Math.abs(d) < 15 ? 'center field' : `${d < 0 ? 'left' : 'right'} ${Math.abs(d) > 45.5 ? 'foul ground' : 'field'}` }
  const angleOf = (f: Fence, n: number) => direction(f.points[n].at[0], f.points[n].at[1])
  const free = $derived(here ? here.points.flatMap((p, i) => p.free ? [i] : []) : [])
  const surface = (s: number | null) => fence?.kinds.find(k => k[0] === s)?.[1] ?? 'Several kinds'
  function fenceName(f: Fence, id: string): string {
    const n = Number(id.slice(7))
    if (id === FENCE) return 'The whole fence'
    if (id[6] === 'p') return `Point ${free.indexOf(n) + 1}, ${field(angleOf(f, n))}`
    const s = f.stretches[n]
    return `Stretch ${n + 1}, ${field((angleOf(f, s.from) + angleOf(f, s.to)) / 2)}`
  }
  const pointMoved = (f: Fence, n: number) => f.points[n].out !== bent.points[n].out || f.points[n].lift !== bent.points[n].lift
  const fenceGroups = $derived.by<ListGroup[]>(() => {
    const f = here
    // its place in the list is there from the start, so that nothing moves when it is read
    if (!f) return fenceRead ? [] : [{ id: 'fence', name: 'The fence', count: 'loading…', items: [], shown: fenceShown }]
    const item = (id: string, note: string, edited: boolean) => ({ id, name: fenceName(f, id), note, mark: edited ? 'edited' as const : undefined })
    return [{
      id: 'fence', name: 'The fence', shown: fenceShown, changed: f.changed, items: [
        item(FENCE, 'every point at once', false),
        ...f.stretches.map((s, n) => item('fence:s' + n, surface(bent.surfaces[n]), s.surface !== bent.surfaces[n])),
        ...free.map(n => item('fence:p' + n, `${(f.points[n].far + bent.points[n].out).toFixed(1)} m from home, ${(f.points[n].top + bent.points[n].lift).toFixed(1)} m high`, pointMoved(f, n))),
      ] }]
  })
  /** The points of the fence that a selection holds. */
  const holds = (f: Fence, id: string): number[] => {
    const n = Number(id.slice(7))
    return id === FENCE ? free : id[6] === 'p' ? [n] : [f.stretches[n].from, f.stretches[n].to]
  }
  const clamp = (v: number, lo: number, hi: number) => Math.round(Math.min(hi, Math.max(lo, v)) * 100) / 100
  function setPoint(f: Fence, n: number, m: FenceMove) {
    const p = f.points[n]
    if (!p.free || !Number.isFinite(m.out + m.lift)) return
    bent.points[n] = { out: clamp(m.out, p.least - p.far, p.most - p.far), lift: clamp(m.lift, p.lowest - p.top, p.highest - p.top) }
  }
  let before: FenceMove[] = []      // where the points were when the handle was taken
  function drag(id: string, out: number, lift: number, first: boolean) {
    const f = here
    if (!f) return
    if (first) before = $state.snapshot(bent.points)
    for (const n of holds(f, id)) setPoint(f, n, { out: before[n].out + out, lift: before[n].lift + lift })
  }
  const PLAIN = "The stretches on its two sides bend along with it, so that nothing opens between them."
  const fenceRows = $derived.by<Row[]>(() => {
    const f = here, id = selected
    if (!f || !id || !onFence(id)) return []
    const num = (key: string, label: string, value: number, min: number, max: number, set: (v: number) => void): Row =>
      ({ kind: 'number', id: key, label, value, min: Math.ceil(min * 10) / 10, max: Math.floor(max * 10) / 10, unit: 'm', step: 0.5, can: f.edit, set })
    const both = (n: number, side = ''): Row[] => {
      const p = f.points[n], m = bent.points[n]
      return [
        num('far' + n, 'Distance' + side, p.far + m.out, p.least, p.most, v => setPoint(f, n, { out: v - p.far, lift: bent.points[n].lift })),
        num('top' + n, 'Height' + side, p.top + m.lift, p.lowest, p.highest, v => setPoint(f, n, { out: bent.points[n].out, lift: v - p.top })),
      ]
    }
    const was = (n: number) => `${f.points[n].far.toFixed(1)} m from home, ${f.points[n].top.toFixed(1)} m high`
    if (id === FENCE) {
      const same = (k: keyof FenceMove) => free.every(n => bent.points[n][k] === bent.points[free[0]][k]) ? bent.points[free[0]][k] : NaN
      const all = (k: keyof FenceMove, v: number) => free.forEach(n => setPoint(f, n, { ...bent.points[n], [k]: v }))
      return [
        num('out', 'Further out by', same('out'), -40, 50, v => all('out', v)),
        num('lift', 'Higher by', same('lift'), -10, 36, v => all('lift', v)),
        { kind: 'head', id: 'what', label: 'What moves', note: 'With "Wall only", the ball hits a wall that players see somewhere else.' },
        { kind: 'choice', id: 'picture', label: 'Picture and wall', value: Number(bent.picture), options: [[1, 'Together'], [0, 'Wall only']], can: f.edit, set: v => (bent.picture = !!v) },
      ]
    }
    if (id[6] === 'p') return [...both(Number(id.slice(7))), { kind: 'text', id: 'was', label: 'In the original game', value: was(Number(id.slice(7))) }]
    const n = Number(id.slice(7)), s = f.stretches[n]
    const kinds = f.kinds.map(k => [k[0], k[1]] as [number, string])
    return [
      ...(s.surface === null ? [] : [
        { kind: 'choice', id: 'surface', label: 'Kind', value: bent.surfaces[n], options: kinds, can: f.edit, set: (v: number) => (bent.surfaces[n] = v) } as Row,
        { kind: 'head', id: 'kind', label: 'What it does', note: f.kinds.find(k => k[0] === bent.surfaces[n])?.[2] } as Row]),
      { kind: 'head', id: 'left', label: 'Left end' }, ...both(s.from),
      { kind: 'head', id: 'right', label: 'Right end' }, ...both(s.to),
    ]
  })
  const fenceHelp = $derived.by(() => {
    if (!here || !selected) return ''
    // the versions of the park with this fence, and the ones with another
    const [these, rest] = [true, false].map(v => stadium.files.filter(f => fence!.files.includes(f.entry) === v))
    const files = these.length > 1 ? `The ${modesOf(these)} versions have this fence and change together.` : ''
    const more = modesOf(rest), many = more.includes(' and ')
    const others = !more ? '' : many ? ` The ${more} versions have another layout and stay as they are.` : ` The ${more} version has another layout and stays as it is.`
    if (selected === FENCE) return `Drag the arrows, or give a number to set every point. ${files}${others}`
    return selected[6] === 'p' ? `Drag the arrows to move it in or out, and up or down. ${PLAIN}` : `Drag the arrows to move both ends. ${PLAIN}`
  })
  // things that stood on the other side of the fence, or that it now goes through
  const crossed = $derived.by(() => {
    const f = here
    if (!f || !f.points.some((_, i) => bent.points[i].out)) return []
    const was = fenceAt(f, STILL(f)), now = fenceAt(f, bent.points)
    return stands.flatMap(k => (drafts[k.id] ?? []).flatMap((i, n) => {
      const a = direction(i.pos[0], i.pos[2]), r = Math.hypot(i.pos[0], i.pos[2])
      const [then, today] = [was(a).far, now(a).far]
      const out = r > 1 && r < then && r > today - 1, into = r >= then && r < today + 1
      return out || into ? [{ id: i.id, name: nameOf(k, i, n), at: [i.pos[0], i.pos[2]], text: out ? 'is now in the fence or behind it' : 'is now in the fence or in front of it' }] : []
    }))
  })
  // Things that stood inside the park's own fence and are behind the one that is there now, or the
  // other way round. Each comes with a place that fits.
  const unfit = $derived.by(() => {
    const f = here, own = f && slotFence(f)
    if (!f || !own || bent.stamp !== f.stamp) return []
    const now = fenceAt(f, bent.points)
    // a copied park brings its dugouts along
    return stands.filter(k => k.id !== 'dugouts').flatMap(k => (drafts[k.id] ?? []).flatMap((i, n) => {
      const [x, , z] = i.pos, a = direction(x, z), r = Math.hypot(x, z)
      const was = own(a), is = now(a).far
      if (r < 1) return []
      const out = r < was && r > is - 1, into = r >= was && r < is + 1
      if (!out && !into) return []
      const far = out ? Math.min(r * is / was, is - 3) : is + Math.max(r - was, 2)
      const c = (v: number) => Math.round(v * far / r * 100) / 100
      return [{ id: i.id, name: nameOf(k, i, n), at: [x, z], to: [c(x), c(z)], text: out ? 'is behind the fence' : 'is in front of the fence' }]
    }))
  })
  function fit() {
    for (const c of unfit) {
      const i = find(c.id)!
      i.pos = [c.to[0], i.pos[1], c.to[1]]
    }
  }
  const STILL = (f: Fence): FenceMove[] => f.points.map(() => ({ out: 0, lift: 0 }))
  /** Moves them by as much as the park around them. */
  function along() {
    const go = here && bend(here, STILL(here), bent.points)
    if (go) for (const c of crossed) {
      const i = find(c.id)!, to = go(i.pos[0], i.pos[1], i.pos[2])
      if (to) i.pos = [Math.round(to[0] * 100) / 100, i.pos[1], Math.round(to[2] * 100) / 100]
    }
  }
  const sceneFence = $derived<SceneFence | null>(here && bent.stamp === here.stamp ? { f: here, points: bent.points.map(p => ({ ...p })), picture: bent.picture, shown: fenceShown, marks: [...problems.flatMap(p => p.at ? [p.at] : []), ...crossed.map(c => c.at), ...unfit.map(c => c.at)] } : null)

  // The park itself: its rules, by what they are under, and what isn't in its files.
  const parkRules = $derived(rulesOf(undefined))
  const ruleItems = $derived([...new Set(parkRules.map(s => s.item))])
  let extras = $state.raw<Extras | null>(null)
  $effect(() => { api.parkExtras(stadium.id).then(e => { extras = e }, () => {}) })
  const EXTRAS = { music: 'Music', sounds: 'Sounds', pictures: 'Menu pictures' }
  const shownExtras = $derived((Object.keys(EXTRAS) as (keyof typeof EXTRAS)[]).filter(k => extras && (k === 'sounds' ? extras.sounds !== null : k === 'pictures' ? extras.pictures.length : true)))
  /** What of the park is selected. Its first rules, when nothing is. */
  const parkItem = $derived(selected === null ? ruleItems[0] ?? '' : selected.startsWith(PARK) ? selected.slice(PARK.length) : '')
  const extra = $derived(shownExtras.find(k => k === parkItem))
  const itemRules = $derived(parkRules.filter(s => s.item === parkItem))
  const whole = $derived<ListGroup[]>(!parkRules.length && !shownExtras.length ? [] : [{
    id: 'the-park', name: 'The park', changed: parkRules.some(s => s.changed),
    items: [
      ...ruleItems.map(name => ({ id: PARK + name, name, mark: parkRules.some(s => s.item === name && Object.keys(rulesChanged(s)).length) ? 'edited' as const : undefined })),
      ...shownExtras.map(k => ({ id: PARK + k, name: EXTRAS[k] })),
    ],
  }])
  const groups = $derived<ListGroup[]>(kinds.map(k => ({
    id: k.id, name: k.plural, shown: !hidden[k.id], changed: differs(k),
    count: k.min === k.max ? `${k.max}` : `${drafts[k.id]?.length ?? 0} of ${k.max}`,
    items: (drafts[k.id] ?? []).map((i, n) => ({ id: i.id, name: nameOf(k, i, n), note: `${away(i.pos)} from home`, mark: !i.was ? 'new' as const : edited(i) ? 'edited' as const : undefined })),
  })))

  // the models: a kind gives their numbers in the park's prop file
  // animations that happen once (a block breaking, a plant eating) are not something to loop
  const ONE_SHOT = /clash|parts00_01|eat|nomikomi|throw|modori|open/
  const models = $derived(new Map(stadium.props.flatMap(p => p.models.map(m => [m.section, { file: p.entry, m }] as const))))
  const forSky = (m: PropModel) => !m.when || m.when === (night ? 'night' : 'day')
  const glb = (file: number, m: PropModel) => urls.glb(file, m.section, m.banks.filter(b => !ONE_SHOT.test(b.name)).map(b => b.key).join(',') || undefined)
  function modelsOf(k: ParkKind, i: Item, n: number): { file: number; m: PropModel }[] {
    const f = fieldOf(k)
    const by = k.by === 'all' ? 0 : k.by === 'row' ? n : f ? i.fields[f.id] : -1
    const sections = k.models.find(x => x[0] === by)?.[1] ?? []
    return sections.flatMap(s => { const p = models.get(s); return p && forSky(p.m) ? [p] : [] })
  }
  const covered = $derived(new Set(park.kinds.flatMap(k => k.models.flatMap(m => m[1]))))
  const scenery = $derived(stadium.props.flatMap(p => p.models.filter(m => m.fixed && !covered.has(m.section) && forSky(m) && showLamp(stadium.id, m.section, wallFrame)).map(m => ({ url: glb(p.entry, m), section: m.section }))))
  const AIMS = [0x5aa9ff, 0xff9a4f]
  const css = (n: number) => '#' + AIMS[n % 2].toString(16)
  const width = (a: ParkAim) => a.id + '.spread'
  const aimsOf = (k: ParkKind, i: Item): SceneAim[] => k.aims.map((a, n) => ({ from: i.fields[a.id], spread: i.fields[width(a)], reach: a.reach, colour: AIMS[n % 2] }))

  const cross = (a: number[], b: number[], p: number[]) => (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0])
  /** Why the game couldn't use an area. */
  function areaProblem(i: Item): string {
    if (!i.shaped) return ''
    const c = around(areaOf(i))
    if (c.some((p, n) => cross(p, c[(n + 1) % 4], c[(n + 2) % 4]) < 0)) return 'The area bends inwards. Move a corner out.'
    return c.some((p, n) => cross(p, c[(n + 1) % 4], [i.pos[0], i.pos[2]]) < 0) ? 'The Klaptrap is outside its area.' : ''
  }
  const BROKEN = 'The original game has corner 1 in the wrong place, so this Klaptrap keeps to a part of its area. With "Corner 1, out" at 61.4 it uses all of it.'
  /** Whether the game can use only a part of an area. One of its own has a corner in the wrong place. */
  const broken = (i: Item) => {
    const c = areaOf(i)
    return c.length === 4 && !i.shaped && (cross(c[0], c[1], c[2]) < 0) !== (cross(c[1], c[3], c[0]) < 0)
  }
  function setCorner(i: Item, n: number, at: number[]) {
    i.area = areaOf(i).map((c, m) => m === n ? at : c)
    i.areaAt = [...i.pos]
    i.shaped = true
  }
  function sceneModels(k: ParkKind, i: Item, n: number) {
    const parts = modelsOf(k, i, n)
    const label = parts.find(p => p.m.panel)
    return {
      urls: parts.map(p => glb(p.file, p.m)),
      face: label && { file: label.file, panel: label.m.panel! },
      frame: k.id === 'letters' ? wallFrame : undefined,
    }
  }
  const items = $derived<SceneItem[]>(kinds.filter(k => !hidden[k.id]).flatMap(k => (drafts[k.id] ?? []).map((i, n) => ({
    restingPlant: k.id === 'plants' && !fullGrown,
    id: i.id, ...sceneModels(k, i, n), pos: [...i.pos], rot: i.rot, scale: i.scale.map(s => s * k.size),
    area: areaOf(i), areaBad: !!areaProblem(i), aims: aimsOf(k, i), person: k.situation ? k.names[n] : undefined,
  }))))

  function select(id: string | null, fromList = false) {
    if (id?.startsWith(PARK)) { selected = id; note = ''; return }
    if (onFence(id)) {
      selected = id; note = ''; mode = 'move'
      if (fromList) { fenceShown = true; if (id !== FENCE && !view?.inView(id!)) view?.look(id!) }
      return
    }
    selected = id
    note = ''
    const k = id ? kindOf(id) : undefined
    if (k && mode === 'turn' && !k.turn.ok || mode === 'area' && !find(id ?? '')?.area.length) mode = 'move'
    if (!id || !k || !fromList) return
    hidden[k.id] = false
    if (!view?.inView(id)) view?.look(id)
  }

  // someone who has the code open needs no button that opens it
  const limit = (c: Can): Can => c.needs === 'mod' && app.game?.layout === 'decomp' ? no(`${c.why} The code would have to change first.`) : c
  const size = (k: ParkKind) => drafts[k.id]?.length ?? 0
  const canAdd = (k: ParkKind): Can => !k.edit.ok ? k.edit : size(k) < k.max ? YES : limit(k.more)
  const canDelete = (k: ParkKind): Can => !k.edit.ok ? k.edit : size(k) > k.min ? YES : limit(k.fewer)

  const LIMIT = 500                 // as far from home as the editor takes
  function put(k: ParkKind, i: Item) {
    drafts[k.id].push(i)
    hidden[k.id] = false
    select(i.id)
  }
  function add(k: ParkKind) {
    if (!k.new) return
    const i = itemOf(k.new, `${k.id}:new${++made}`, null)
    const at = view?.middle() ?? i.pos
    const near = (v: number) => Math.round(Math.max(-110, Math.min(110, v)) * 10) / 10
    i.pos = [near(at[0]), i.pos[1], near(at[2])]
    put(k, i)
    note = 'Added in the middle of the view. Drag the arrows to move it.'
  }
  function duplicate(k: ParkKind, i: Item) {
    put(k, { ...$state.snapshot(i), id: `${k.id}:new${++made}`, pos: [i.pos[0] + 5, i.pos[1], i.pos[2]], was: null })
    note = 'The copy is beside it.'
  }
  function remove(k: ParkKind, i: Item) {
    const n = place
    drafts[k.id].splice(n, 1)
    select(drafts[k.id][Math.min(n, size(k) - 1)]?.id ?? null)
    note = i.was ? `${k.name} deleted. The game won't place it once you save.` : `${k.name} deleted.`
  }

  function setField(k: ParkKind, i: Item, id: string, v: number) {
    i.fields[id] = v
    // one on the ground is drawn there, whatever its height was
    if (k.id === 'star-panels' && v === 5) i.pos[1] = 0.02
  }

  const adds = $derived<Action[]>(stands.filter(k => k.new || k.max > k.min).map(k => ({ id: 'add-' + k.id, label: `Add ${k.name}`, can: canAdd(k), run: () => add(k) })))
  const actions = $derived.by<Action[]>(() => {
    const k = kind, i = item, walls = onFence(selected), part = selected?.startsWith(PARK) ? parkItem : ''
    const pick = no(walls ? 'A park has one fence. It can be moved, raised and changed.' : 'Select one first, in the list or in the park.')
    const model = k && i ? modelsOf(k, i, place)[0] : undefined
    const back = k ? [k] : park.kinds.filter(x => !x.situation && differs(x))
    const sets = k || walls ? [] : (part ? itemRules : parkRules).filter(s => s.changed)
    if (walls || part) back.length = 0
    const line = fence?.changed && (walls || !k && !part)
    const restorable = extra ? no('Each has a Restore of its own, once it is replaced.') : walls && fence && !fence.edit.ok ? fence.edit : !walls && !editable.ok ? editable
      : count ? no('Save or cancel your edits first.')
      : back.some(differs) || sets.length || line ? YES
      : no(walls ? 'The fence is as in the original game.' : part ? 'This is as in the original game.' : k ? `The ${k.plural.toLowerCase()} are as in the original game.` : 'Everything here is as in the original game.')
    return [
      { id: 'duplicate', label: 'Duplicate', can: k && i ? canAdd(k) : pick, run: () => duplicate(k!, i!) },
      { id: 'replace', label: 'Replace model', can: model ? YES : k ? no('It has no model of its own.') : pick, title: 'Opens the file its model is in, where you can put in your own', run: () => go('file', model!.file) },
      { id: 'delete', label: 'Delete', danger: true, can: k && i ? canDelete(k) : pick, run: () => remove(k!, i!) },
      { id: 'restore', label: walls ? 'Restore the fence' : part ? 'Restore' : k ? `Restore ${k.plural}` : 'Restore all', can: restorable, title: 'Puts back what the original game has', run: () => restore([...back, ...sets].map(x => x.id), !!line) },
    ]
  })

  const ruleRows = (sets: ParkRules[]) => sets.flatMap<Row>(s => [
    { kind: 'head', id: s.id, label: s.name, note: s.help, code: s.code },
    ...s.rules.map(({ value, options, colour, ...r }): Row => {
      const row = { ...r, id: `${s.id}.${r.id}`, value: rules[s.id]?.[r.id] ?? value, can: s.edit, set: (v: number) => { rules[s.id][r.id] = v } }
      return colour ? { kind: 'colour', ...row } : options.length ? { kind: 'choice', ...row, options } : { kind: 'number', ...row }
    }),
  ])
  const rows = $derived.by<Row[]>(() => {
    const k = kind, i = item
    if (!k || !i) return ruleRows(itemRules)
    const num = (id: string, label: string, value: number, can: Can, set: (v: number) => void, more = {}): Row =>
      ({ kind: 'number', id, label, value, can: k.edit.ok ? can : k.edit, set, unit: 'm', min: -LIMIT, max: LIMIT, ...more })
    const move = held ? no(held) : YES
    const out: Row[] = k.fields.filter(f => !f.layout || f.layout === layout).map(f =>
      ({ kind: 'choice', id: f.id, label: f.label, value: i.fields[f.id], options: f.options, can: k.edit, set: v => setField(k, i, f.id, v) }))
    out.push(num('x', 'Right of home', i.pos[0], move, v => (i.pos[0] = v)))
    out.push(num('z', 'Out from home', 0 - i.pos[2], move, v => (i.pos[2] = 0 - v)))
    out.push(num('y', 'Height', i.pos[1], k.height, v => (i.pos[1] = v)))
    if (k.turn.ok) out.push(num('rot', 'Turn', i.rot, YES, v => (i.rot = v), { unit: '°', step: 5, min: -3600, max: 3600 }))
    if (k.scale.ok) ['Size, across', 'Size, up', 'Size, deep'].forEach((label, n) =>
      out.push(num('s' + n, label, i.scale[n], YES, v => (i.scale[n] = v), { unit: '×', step: 0.1, min: 0.01, max: 100 })))
    out.push({ kind: 'text', id: 'away', label: 'Distance from home', value: away(i.pos) })
    for (const x of k.numbers) out.push(num(x.id, x.label, i.fields[x.id], YES, v => (i.fields[x.id] = v), x))
    k.aims.forEach((a, n) => {
      out.push({ kind: 'head', id: a.id + '.head', label: a.label, colour: css(n), note: n ? undefined : '0° is straight out from home, 90° is right. It goes with the clock from the first direction.' })
      out.push(num(a.id, 'First direction', i.fields[a.id], YES, v => (i.fields[a.id] = (v % 360 + 360) % 360), { unit: '°', step: 5, min: -360, max: 360 }))
      out.push(num(width(a), 'How wide', i.fields[width(a)], YES, v => (i.fields[width(a)] = v), { unit: '°', step: 5, min: a.least, max: 360 }))
    })
    if (i.area.length) {
      out.push({ kind: 'head', id: 'area', label: 'Area', note: broken(i) ? BROKEN : 'It stays inside this. Press Area in the park to drag the corners.', warn: areaProblem(i) })
      areaOf(i).forEach((c, n) => {
        out.push(num(`c${n}x`, `Corner ${n + 1}, right`, c[0], YES, v => setCorner(i, n, [v, c[1]])))
        out.push(num(`c${n}z`, `Corner ${n + 1}, out`, 0 - c[1], YES, v => setCorner(i, n, [c[0], 0 - v])))
      })
    }
    return [...out, ...ruleRows(rulesOf(k))]
  })

  async function save(): Promise<boolean> {
    if (busy) return false
    busy = true; err = ''; note = ''
    const k = kind, at = place
    try {
      const out: ParkDrafts = { kinds: {}, rules: {}, fence: fenceEdits ? $state.snapshot(bent) : null }
      for (const x of park.kinds) if (changesOf(x)) out.kinds[x.id] = drafts[x.id].map(i => ({ from: i.from, pos: i.pos, rot: i.rot, scale: i.scale, fields: i.fields, area: reshaped(i) ? areaOf(i) : null }))
      for (const s of park.rules) { const r = rulesChanged(s); if (Object.keys(r).length) out.rules[s.id] = r }
      onpark(await api.savePark(stadium.id, park.stamp, out))
      if (!stays(selected)) selected = k && at >= 0 ? `${k.id}:${at}` : null
      if (out.fence) await readFence()
      await app.edited()
      note = 'Saved.'
      return true
    } catch (e: any) { err = e.message; if (fenceEdits) await readFence(); return false } finally { busy = false }
  }
  function cancel() {
    if (fence) bent = startFence(fence)
    drafts = start(park)
    rules = startRules(park)
    if (selected && !find(selected) && !stays(selected)) selected = null
    err = ''; note = ''
  }
  async function restore(ids: string[], line: boolean) {
    if (busy) return
    busy = true; err = ''; note = ''
    try {
      // both are one step for Undo
      const both = line && ids.length
      if (both) await api.undoJoin(`Restore ${stadium.name}`)
      try {
        if (ids.length) onpark(await api.restorePark(stadium.id, ids))
        if (line) { await api.restoreFence(stadium.id); await readFence() }
      } finally { if (both) await api.undoEnd() }
      await app.edited()
      note = 'Restored.'
    } catch (e: any) { err = e.message } finally { busy = false }
  }
  onMount(() => register({ count: () => count, save, discard: cancel }))

  function key(e: KeyboardEvent) {
    if (e.key === 'Escape') select(null)
    if (e.key === 'Delete' && kind && item && canDelete(kind).ok) remove(kind, item)
  }

  const LAYERS: [keyof Layers, string, string][] = [
    ['field', 'Park', "The park's own model"],
    ['scenery', 'Scenery', 'Props that always stand in one place: boats, waves, signs'],
    ['ground', 'Walls and ground', 'What a ball hits, coloured by what it is'],
    ['foul', 'Foul ground', "What the park marks as foul. It can't be changed here, because the game calls most fouls from where the ball is"],
    ['points', 'Bases', "The bases and the mound, which can't be moved"],
  ]
  const shownLegend = $derived(legend.filter(l => l.tag & 0x80 ? layers.foul : layers.ground))
</script>

<div class="tools">
  {#each LAYERS as [id, label, help]}<label title={help}><input type="checkbox" bind:checked={layers[id]}> {label}</label>{/each}
  <span class="sep"></span>
  <label><input type="checkbox" bind:checked={animate}> Animated</label>
  {#if stadium.id === 3}<label><input type="checkbox" bind:checked={fullGrown}> Full-grown plants</label>{/if}
  <label title="a soft light and a headlight on the camera; off shows the game's own shading alone"><input type="checkbox" bind:checked={lit}> Lighting</label>
  {#if park.situations.length}
    <label title="Where the fielders stand depends on what is going on">Fielders <select value={situation} onchange={e => showSituation(e.currentTarget.value)}>{#each park.situations as [id, name]}<option value={id}>{name}</option>{/each}</select></label>
  {/if}
  {#if park.layouts.length}
    <label>Set for <select bind:value={layout}>{#each park.layouts as [id, name]}<option value={id}>{name}</option>{/each}</select></label>
  {/if}
</div>
{#if shownLegend.length}<div class="legend">{#each shownLegend as l}<span title="{l.n} triangles"><i style="background:{l.css}"></i>{names[String(l.tag)] ?? `surface ${l.tag & 0x7f}`}</span>{/each}</div>{/if}

<!-- in two rows, so that the park stays where it is when a selection changes the second -->
<div class="actions"><ActionBar actions={adds} /><ActionBar {actions} /></div>

<div class="frame"><div class="editor">
  <div class="side list"><PartList groups={[...whole, ...fenceGroups, ...groups]} selected={selected ?? PARK + parkItem} preset={selected === null} onselect={id => select(id, true)} ontoggle={g => { if (g === 'fence') fenceShown = !fenceShown; else hidden[g] = !hidden[g] }} /></div>
  <div class="middle">
    <ParkScene bind:this={view} bind:legend bind:names park={{ id: stadium.id, night }} {entry} {items} {scenery} points={park.points} {layers} {selected} {animate} {lit}
      fence={sceneFence} onfence={drag}
      mode={onFence(selected) ? (here?.edit.ok ? 'move' : null) : kind?.edit.ok && !held ? mode : null} height={!!kind?.height.ok} turn={!!kind?.turn.ok}
      onselect={id => select(id)} onkey={key}
      onmove={(id, pos, rot) => { const i = find(id); if (i) { i.pos = pos; i.rot = rot } }}
      oncorner={(id, n, at) => { const i = find(id); if (i) setCorner(i, n, at) }} />
    <div class="over">
      {#if item && kind}
        {#if kind.edit.ok && !held}
          <button class="chip" class:on={mode === 'move'} onclick={() => (mode = 'move')}>Move</button>
          {#if kind.turn.ok}<button class="chip" class:on={mode === 'turn'} onclick={() => (mode = 'turn')}>Turn</button>{/if}
          {#if item.area.length}<button class="chip" class:on={mode === 'area'} onclick={() => (mode = 'area')}>Area</button>{/if}
        {/if}
        <button class="chip" onclick={() => view?.look(item!.id)}>Look at it</button>
      {:else if here && onFence(selected)}
        <button class="chip" onclick={() => view?.look(selected!)}>Look at it</button>
      {/if}
      <span class="push"></span>
      <button class="chip" onclick={() => view?.above()}>From above</button>
      <button class="chip" onclick={() => view?.reset()}>From home</button>
    </div>
  </div>
  {#if extra && extras}<div class="extra"><ParkExtras what={extra} {extras} stadium={stadium.name} /></div>{/if}
  <div class="side" class:gone={!!extra}>
    {#if kind && item}
      <Inspector title={kind.names.length ? nameOf(kind, item, place) : `${kind.name} ${place + 1}`} help={kind.help} {rows} />
      {#if held}<p class="dim small">{held}</p>
      {:else if !kind.height.ok}<p class="dim small">{kind.height.why}</p>{/if}
    {:else if here && selected && onFence(selected)}
      <Inspector title={fenceName(here, selected)} help={fenceHelp} rows={fenceRows} />
      {#if !here.edit.ok}<p class="small">{here.edit.why}</p>{/if}
    {:else}
      {#if !editable.ok}<p class="small">{editable.why}</p>{/if}
      <p class="dim small">Click something in the park or in the list to {editable.ok ? 'move it or change it' : 'see where it is'}.</p>
      {#if rows.length}
        <Inspector title={parkItem} {rows}><a class="small" href={to('values', itemRules[0].tables[0])}>Compare all stadiums</a></Inspector>
      {/if}
      <p class="dim small">{VIEW_HELP}</p>
    {/if}
  </div>
</div></div>

{#if problems.length || crossed.length}
  <ul class="problems small">
    {#each problems as p}<li>{p.text}.</li>{/each}
    {#each crossed as c (c.id)}<li><button class="link" onclick={() => select(c.id, true)}>{c.name}</button> {c.text}.</li>{/each}
  </ul>
  {#if crossed.length}<button class="chip" onclick={along}>Move {crossed.length > 1 ? 'them' : 'it'} along with the fence</button>{/if}
{/if}

{#if unfit.length}
  <p class="small fit">{copyOf ? `The park is a copy of ${copyOf}, and these stand where ${stadium.name} had room for them:` : 'The fence is another one now, and these stand where the old one had room for them:'}</p>
  <ul class="problems small">
    {#each unfit as c (c.id)}<li><button class="link" onclick={() => select(c.id, true)}>{c.name}</button> {c.text}.</li>{/each}
  </ul>
  <button class="chip" disabled={!editable.ok} onclick={fit}>Move {unfit.length > 1 ? 'them' : 'it'} to where {unfit.length > 1 ? 'they fit' : 'it fits'}</button>
{/if}

<div class="savebar" role="status">
  {#if count}
    <span>{count} edit{count === 1 ? '' : 's'} not saved</span>
    <button class="primary" onclick={save} disabled={busy}>Save</button>
    <button onclick={cancel} disabled={busy}>Cancel</button>
  {/if}
  {#if err}<span class="warn">{err}</span>{:else if note}<span class="dim">{note}</span>{/if}
</div>

<style>
  .tools { display: flex; flex-wrap: wrap; gap: 6px 14px; align-items: center; margin-bottom: 8px; font-size: 13px; }
  .tools select { padding: 3px 6px; }
  .sep { width: 1px; height: 16px; background: var(--line); }
  .actions { display: flex; flex-direction: column; gap: 6px; margin-bottom: 10px; }
  .legend { display: flex; gap: 4px 12px; flex-wrap: wrap; font-size: 11px; color: var(--dim); margin-bottom: 8px; }
  .legend i { display: inline-block; width: 10px; height: 10px; border-radius: 2px; margin-right: 4px; vertical-align: -1px; }
  .editor { display: grid; grid-template-columns: 235px minmax(0, 1fr) 250px; grid-template-rows: minmax(0, 1fr); height: max(430px, 100vh - 450px); border: 1px solid var(--line); border-radius: var(--radius); overflow: hidden; background: var(--panel); }
  .side { grid-column: 3; grid-row: 1; min-width: 0; min-height: 0; overflow-y: auto; padding: 10px 12px; }
  .side.list { grid-column: 1; grid-row: 1; padding: 4px; overflow: hidden; }
  .side.gone { visibility: hidden; }
  /* over the park, which stays as it is under it */
  .extra { grid-column: 2 / -1; grid-row: 1 / -1; z-index: 3; min-width: 0; min-height: 0; overflow-y: auto; background: var(--panel); border-left: 1px solid var(--line); }
  .middle { grid-column: 2; grid-row: 1; position: relative; min-width: 0; border: solid var(--line); border-width: 0 1px; }
  .over { position: absolute; inset: 8px 8px auto 8px; display: flex; gap: 6px; flex-wrap: wrap; pointer-events: none; }
  .over .chip { pointer-events: auto; opacity: .92; }
  .push { flex: 1; }
  .fit { margin: 8px 0 0; color: var(--warn); }
  .problems { margin: 8px 0; padding-left: 18px; color: var(--warn); }
  .problems .link { padding: 0; border: 0; background: none; color: inherit; text-decoration: underline; }
  .savebar { display: flex; align-items: center; gap: 10px; flex-wrap: wrap; margin-top: 8px; min-height: 34px; }
  .frame { container-type: inline-size; }
  @container (max-width: 960px) {
    /* the settings go below, so that the park keeps its width; always as tall, so that it stays where it is */
    .editor { grid-template-columns: 190px minmax(0, 1fr); grid-template-rows: minmax(300px, 1fr) 190px; height: max(560px, 100vh - 260px); }
    .side:last-child { grid-column: 1 / -1; grid-row: 2; border-top: 1px solid var(--line); }
    .middle { border-right: 0; }
  }
</style>
