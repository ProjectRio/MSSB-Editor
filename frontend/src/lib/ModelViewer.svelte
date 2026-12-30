<script lang="ts" module>
  import type { PropSpot } from './api'
  /** A prop drawn with the scene: one glb, stood wherever `instances` says (null: where the pack's own actor puts it). */
  export interface SceneProp { url: string; file: number; section: number; frame?: number; instances: PropSpot[] | null }
</script>

<script lang="ts">
  import { onMount, untrack } from 'svelte'
  import * as THREE from 'three'
  import type { OrbitControls } from 'three/examples/jsm/controls/OrbitControls.js'
  import { panelMap, stadiumLook, startFrame, type ParkView } from './stadiumScene'
  import { modelLoader } from './layers'
  import * as SkeletonUtils from 'three/examples/jsm/utils/SkeletonUtils.js'
  import { urls, type BankInfo, type ModelInfo, type PoseTrack } from './api'
  import { pose as showPose, type PoseOf } from './pose'
  import { collisionMesh, disposeScene, dress, isSky, ViewCamera, VIEW_HELP, type CollisionJson, type TagLegend } from './scene3d'

  let { entry, models, banks = [], parts = [], variants = [], ownName = 'own colours', bank = $bindable(''), height = '65vh', pose = undefined, whole = false, overlay = undefined, props = [], park, animateProps = true, variant = $bindable(), section = $bindable(models[0]?.section ?? 0), clip = $bindable(''), playedBank = $bindable(''), clipList = $bindable([]), fill = false, holding = undefined, track = undefined, single = false }: { entry: number; models: (Pick<ModelInfo, 'section' | 'meshes' | 'triangles'> & { title?: string })[]; banks?: BankInfo[]; parts?: string[]; variants?: { slot: number; name: string; entry?: number; model?: number }[]; ownName?: string; bank?: string; height?: string; pose?: number; whole?: boolean; overlay?: string; props?: SceneProp[]; park?: ParkView; animateProps?: boolean; variant?: number; section?: number; clip?: string; playedBank?: string; clipList?: { name: string; frames: number; bank: string; n: number }[]; fill?: boolean; holding?: string; track?: { track: PoseTrack | null; of: PoseOf; grips: boolean }; single?: boolean } = $props()
  // single: the page picks the one bank
  // holding: what the hands start with (L_hand,R_bat); track: a pose track that plays along, see pose.ts
  // fill: as large as what it is in, on a page that picks the model, the colour and the animation itself
  // banks that animate the shown model: a prop pack's banks each belong to one of its models
  const shownBanks = $derived(banks.filter(b => b.model === undefined || b.model === null || b.model === section))
  let showLines = $state(false)   // the collision overlay hides the stadium; ask for it
  let lines: THREE.Group | null = null
  // what hangs on each wrist: '', 'hand', 'glove' or 'bat'; a character starts with its hands on
  const defaultPart = (side: 'L' | 'R') => holding !== undefined ? (holding.split(',').find(p => p.startsWith(side + '_'))?.slice(2) ?? '') : parts.includes(`${side}_hand`) ? 'hand' : ''
  let left = $state(defaultPart('L'))
  let right = $state(defaultPart('R'))
  // the request: per-side mesh names joined by commas (L_hand,R_bat), '' for the body alone
  const part = $derived([left && `L_${left}`, right && `R_${right}`].filter(Boolean).join(','))
  const choices = (side: 'L' | 'R') => (['hand', 'glove', 'bat'] as const).filter(c => parts.includes(`${side}_${c}`))
  // a variant is either a texture set on this model or, like red Dry Bones, a model of its own
  const variantModel = $derived(variants.find(v => v.slot === variant)?.model)
  const shownEntry = $derived(variantModel ?? entry)
  const texVariant = $derived(variantModel === undefined ? variant : undefined)
  let canvas: HTMLCanvasElement
  let wire = $state(false)
  let lit = $state(true)          // lighting on: a soft ambient and a headlight; off: the game's shading alone
  let fmt = $state<'glb' | 'obj' | 'dae'>('glb')   // download format; glb is the only one that carries the rig and the textures together
  // `bank`: animation bank key, '' = static export (bindable so a page can drive it)
  let clips = $state<THREE.AnimationClip[]>([])
  let playing = $state(true)
  const FPS = 30                    // the banks' key times are frames, stepped at 30 a second (anim.FRAME_RATE)
  let speed = $state(1)
  // a sequence: clips (from any of the model's banks) played one after another as one
  // long animation; the banks they come from stay loaded alongside the picked one
  let seq = $state<{ name: string; bank: string }[]>([])
  let seqOn = $state(false)       // playing the sequence rather than the single clip
  let seqLoop = $state(true)
  let blend = $state(0)           // frames each clip fades in over the one before's last pose
  let seqT = 0                    // seconds into the sequence
  let seqIdx = $state(-1)         // the item whose action is playing
  let seqFrame = $state(0)
  let clipNumber = new Map<string, number>()   // clip name -> its place in the bank
  let clipBank = $state(new Map<string, string>())   // clip name -> the bank key it came from
  const animKeys = $derived([...new Set([bank, ...seq.map(x => x.bank)].filter(Boolean))].sort().join(','))
  const seqClips = $derived(seq.map(x => clips.find(c => c.name === x.name)).filter((c): c is THREE.AnimationClip => !!c))
  const seqFrames = $derived(seqClips.map(c => Math.round(c.duration * FPS)))
  const seqTotal = $derived(seqFrames.reduce((a, b) => a + b, 0))
  // a page that changes the clip has to know its bank, which a sequence can take from another
  // while a changed file loads, the clip is still the one before
  $effect(() => { if (!clip) playedBank = ''; else if (clipBank.has(clip)) playedBank = clipBank.get(clip)! })
  $effect(() => { clipList = clips.map(c => ({ name: c.name, frames: Math.round(c.duration * FPS), bank: clipBank.get(c.name) ?? '', n: clipNumber.get(c.name) ?? 0 })) })
  // the page picked another
  $effect(() => { const c = clip; untrack(() => { if (fill && c && action && !seqOn && action.getClip().name !== c && clips.some(x => x.name === c)) pickClip(c) }) })
  // the loaded clips grouped by bank, the picked bank first
  const clipGroups = $derived.by(() => {
    const out = new Map<string, THREE.AnimationClip[]>()
    for (const c of clips) { const k = clipBank.get(c.name) ?? ''; out.set(k, [...(out.get(k) ?? []), c]) }
    return [...out.entries()].sort((a, b) => (b[0] === bank ? 1 : 0) - (a[0] === bank ? 1 : 0))
      .map(([k, cs]) => ({ key: k, label: banks.find(b => b.key === k)?.label ?? k, clips: cs }))
  })
  let frame = $state(0)
  let loose = 0                   // the frame of a pose track that plays without an animation
  let msg = $state('')
  let leftOut = $state('')   // the mesh that is too large to draw with the others
  let renderer: THREE.WebGLRenderer, scene: THREE.Scene, camera: THREE.PerspectiveCamera, controls: OrbitControls
  let root: THREE.Object3D | null = null
  let mixer: THREE.AnimationMixer | null = null
  let action: THREE.AnimationAction | null = null
  let grid: THREE.GridHelper
  let alive = true
  let radius = 1                       // scene size, which sets the camera's speed and the near plane
  let view: ViewCamera                 // the mouse and the keys, see scene3d.ts
  let zoom = $state(1)
  const clock = new THREE.Clock()

  onMount(() => {
    renderer = new THREE.WebGLRenderer({ canvas, antialias: true })
    renderer.setPixelRatio(devicePixelRatio)
    scene = new THREE.Scene()
    scene.background = new THREE.Color(0x101216)
    camera = new THREE.PerspectiveCamera(45, 1, 0.1, 100000)
    view = new ViewCamera(canvas, camera, () => radius, () => [root, ...propRoots.values()], z => (zoom = z))
    controls = view.controls
    // a soft ambient plus a headlight riding on the camera (lit materials only; see dress)
    scene.add(new THREE.AmbientLight(0xffffff, 1.6))
    const head = new THREE.DirectionalLight(0xffffff, 1.8); head.position.set(0.3, 0.6, 1); camera.add(head); scene.add(camera)
    grid = new THREE.GridHelper(1000, 20, 0x334455, 0x223344); scene.add(grid)
    const tick = () => {
      if (!alive) return
      const w = canvas.clientWidth, h = canvas.clientHeight
      if (w && h && (canvas.width !== w * devicePixelRatio || canvas.height !== h * devicePixelRatio)) { renderer.setSize(w, h, false); camera.aspect = w / h; camera.updateProjectionMatrix() }
      const dt = clock.getDelta()
      if (mixer && playing && seqOn && seqClips.length) {
        seqT += dt * speed
        const total = seqTotal / FPS
        if (seqT >= total) { if (seqLoop) seqT %= total; else { seqT = total; playing = false } }
        seqApply(seqT)
      } else if (mixer && playing) { mixer.update(dt * speed); if (action) frame = Math.round(action.time * FPS) }
      if (track && root) {
        if (!action && playing) loose = (loose + dt * speed * FPS) % Math.max(1, track.track?.frames ?? 1)
        showPose(root, track.track, action ? action.time * FPS : loose, track.of, track.grips)
      }
      if (animateProps) for (const g of propRoots.values()) for (const mx of (g.userData.mixers ?? []) as THREE.AnimationMixer[]) mx.update(dt)
      view.update(dt); renderer.render(scene, camera); requestAnimationFrame(tick)
    }
    tick()
    return () => {
      alive = false
      disposeScene(scene, renderer)
    }
  })

  $effect(() => { if (bank && !shownBanks.some(b => b.key === bank)) bank = '' })
  $effect(() => { const s = section, e = shownEntry, b = animKeys, p = part, v = texVariant, k = pose; if (renderer) load(e, s, b, p, v, k) })
  $effect(() => { const w = wire; scene?.traverse(o => { const ms = (o as THREE.Mesh).userData?.mats; if (ms) { ms.lit.wireframe = w; ms.unlit.wireframe = w } }) })
  $effect(() => { const on = lit; scene?.traverse(o => { const ms = (o as THREE.Mesh).userData?.mats; if (ms) (o as THREE.Mesh).material = on ? ms.lit : ms.unlit }) })
  // picking a clip plays it on its own (the sequence sets `clip` too, without this)
  function pickClip(name: string) { clip = name; play(name); playing = true }
  // field lines: fences, walls and base paths from the stadium's collision table
  $effect(() => {
    const url = overlay
    if (lines) { scene.remove(lines); lines = null }
    if (!url || !renderer) return
    fetch(url).then(r => r.json()).then((j: CollisionJson) => {
      tagNames = j.names ?? {}
      if (url !== overlay) return
      // the collision mesh: translucent panels coloured by surface tag, with their edges
      const { group, legend } = collisionMesh(j)
      tagLegend = legend
      group.visible = showLines
      lines = group; scene.add(group)
    }).catch(() => {})
  })
  // read showLines first: an effect only re-runs on what it actually read, and
  // `lines` arrives from a fetch, so `if (lines) ... showLines` registers no
  // dependency on the first pass and the collision overlay then never hides
  $effect(() => { const on = showLines; if (lines) lines.visible = on })
  let lastEntry = entry
  // the parts list can arrive after the entry (the Characters page fetches it), so key on both
  let lastParts = ''
  $effect(() => { const key = parts.join(','); if (entry !== lastEntry || key !== lastParts) { if (entry !== lastEntry) { bank = ''; variant = undefined; seq = []; seqOn = false } lastEntry = entry; lastParts = key; left = defaultPart('L'); right = defaultPart('R') } })

  let loads = 0
  function load(e: number, s: number, b: string, p: string, v?: number, k?: number) {
    const my = ++loads   // a slow answer to an earlier choice is dropped
    msg = 'loading…'
    modelLoader().load(whole ? urls.scene(e) : track ? urls.posed(e, s, b || undefined, p || undefined) : urls.glb(e, s, b || undefined, p || undefined, v, k), g => {
      if (my !== loads || !alive) return
      if (root) scene.remove(root)
      root = g.scene; scene.add(root)
      const tris = dress(root, 0, { lit, wire })
      if (park) stadiumLook(root, park)
      mixer = g.animations.length ? new THREE.AnimationMixer(root) : null
      action = null
      // which bank each clip came from (the server tags each animation with its bank key)
      const raw = (g.parser.json.animations ?? []) as { extras?: { bank?: string; sequence?: number } }[]
      clipNumber = new Map(g.animations.map((a, i) => [a.name, raw[i]?.extras?.sequence ?? i]))
      clipBank = new Map(g.animations.map((a, i) => [a.name, raw[i]?.extras?.bank ?? '']))
      // loading another bank for the sequence keeps the shown clip; picking a bank shows its first
      const keep = clipBank.get(clip) === bank ? clip : ''
      clips = g.animations
      clip = keep || ((g.animations.find(a => clipBank.get(a.name) === bank) ?? g.animations[0])?.name ?? '')
      seqIdx = -1
      if (mixer && seqOn && seq.length) seqApply(seqT)
      else if (mixer) play(clip)
      leftOut = ''
      reset()
      msg = `${Math.round(tris).toLocaleString()} triangles` + (g.animations.length ? ` · ${g.animations.length} animations` : '')
    }, undefined, err => { if (my === loads) msg = 'could not load model: ' + err })
  }

  // props drawn with the scene (a stadium's prop pack): each model loaded once, a copy stood at
  // every place the game puts one, each copy looping its own animation
  const propRoots = new Map<string, THREE.Group>()
  const IDLE = /taiki|normal|kihon|walk/   // of a prop's several animations, the one it rests in
  $effect(() => {
    const want = props
    if (!renderer) return
    const keyOf = (p: SceneProp) => p.url + '|' + JSON.stringify(p.instances)
    const keys = new Set(want.map(keyOf))
    for (const [k, g] of propRoots) if (!keys.has(k)) { scene.remove(g); propRoots.delete(k) }
    for (const p of want) {
      const k = keyOf(p)
      const existing = propRoots.get(k)
      if (existing) {
        if (p.frame !== undefined) for (const mx of existing.userData.posed) mx.setTime(p.frame / FPS)
        continue
      }
      const holder = new THREE.Group(); holder.userData.mixers = []; holder.userData.posed = []; propRoots.set(k, holder); scene.add(holder)
      modelLoader().load(p.url, g => {
        if (!alive || propRoots.get(k) !== holder) return
        const maps = new Map<number, THREE.Texture>()
        const c = g.animations.find(a => IDLE.test(a.name)) ?? g.animations[0]
        for (const at of p.instances ?? [null]) {
          const copy = SkeletonUtils.clone(g.scene)
          dress(copy, 1e5, { lit, wire })   // after the stadium it stands in
          if (park) stadiumLook(copy, park, p.section, at?.panel, panelMap(maps, p.file, at?.panel?.texture))
          const spot = new THREE.Group(); spot.add(copy)
          if (at) { spot.position.fromArray(at.pos); spot.rotation.y = at.rot * Math.PI / 180; spot.scale.fromArray(at.scale) }
          holder.add(spot)
          if (c) {
            const mx = new THREE.AnimationMixer(copy)
            mx.clipAction(c).play()
            // The seven letters and their backs must stay together even when loaded separately.
            const frame = props.find(next => next.url === p.url)?.frame
            if (frame !== undefined) { mx.setTime(frame / FPS); holder.userData.posed.push(mx) }
            else {
              mx.setTime(startFrame(park?.id, p.section) / FPS)
              holder.userData.mixers.push(mx)
            }
          }
        }
      }, undefined, () => {})
    }
  })

  let tagLegend = $state<TagLegend[]>([])
  let tagNames = $state<Record<string, string>>({})
  const tagName = (t: number) => tagNames[String(t)] ?? `surface ${t & 0x7f}${t & 0x80 ? ' (foul)' : ''}`
  function play(name: string) {
    if (!mixer) return
    seqOn = false; seqIdx = -1
    const c = clips.find(x => x.name === name)
    if (!c) return
    mixer.stopAllAction()
    action = mixer.clipAction(c); action.reset().play()
    frame = 0
  }
  function seek(f: number) { if (action) { action.paused = false; action.time = f / FPS; playing = false; action.paused = true; frame = f } }

  // sequence playback: the time is driven here rather than by the mixer, so seeking
  // and the jump from one clip to the next are exact
  function seqApply(t: number) {
    if (!mixer || !seqClips.length) return
    let i = 0, start = 0
    while (i < seqClips.length - 1 && t >= start + seqClips[i].duration) { start += seqClips[i].duration; i++ }
    const c = seqClips[i], local = Math.max(0, Math.min(t - start, c.duration - 1e-4))
    // the clip before: the previous item, or on a loop the last one
    const prev = i > 0 ? seqClips[i - 1] : seqLoop && seqClips.length > 1 && t > 0 ? seqClips[seqClips.length - 1] : null
    const fade = blend / FPS
    const fading = !!prev && prev !== c && fade > 0 && local < fade
    if (i !== seqIdx) { mixer.stopAllAction(); seqIdx = i }
    action = mixer.clipAction(c)
    action.enabled = true; action.paused = false
    if (!action.isRunning()) action.play()
    action.time = local
    action.setEffectiveWeight(fading ? local / fade : 1)
    if (prev && prev !== c) {
      const pa = mixer.clipAction(prev)
      if (fading) {
        // the clip before holds its last pose while this one fades in over it
        pa.enabled = true; pa.paused = false
        if (!pa.isRunning()) pa.play()
        pa.time = prev.duration - 1e-4
        pa.setEffectiveWeight(1 - local / fade)
      } else if (pa.isRunning()) pa.stop()
    }
    mixer.update(0)
    seqFrame = Math.round(t * FPS)
    clip = c.name
  }
  function seqStart() { if (!seq.length) return; seqOn = true; seqT = 0; seqIdx = -1; playing = true; seqApply(0) }
  function seqSeek(f: number) { seqOn = true; seqT = f / FPS; playing = false; seqApply(seqT) }
  function seqAdd() { if (clip) seq = [...seq, { name: clip, bank: clipBank.get(clip) || bank }] }
  function seqRemove(i: number) {
    seq = seq.filter((_, k) => k !== i); seqIdx = -1
    if (!seq.length) { seqOn = false; if (clip) play(clip) }
    else if (seqOn) queueMicrotask(() => seqApply(Math.min(seqT, seqTotal / FPS)))
  }
  function seqMove(i: number, d: number) {
    const j = i + d
    if (j < 0 || j >= seq.length) return
    const s2 = [...seq]; [s2[i], s2[j]] = [s2[j], s2[i]]; seq = s2; seqIdx = -1
    if (seqOn) queueMicrotask(() => seqApply(seqT))
  }
  function seqJump(i: number) { seqSeek(seqFrames.slice(0, i).reduce((a, b) => a + b, 0)) }
  const shortName = (n: string) => n.includes(' / ') ? n.slice(n.indexOf(' / ') + 3) : n
  // One mesh can be thousands of times as large as the others (the bat of a prototype Bowser),
  // and would hide them. It isn't drawn then.
  function leaveOut(root: THREE.Object3D) {
    const sizes: [THREE.Mesh, number][] = []
    root.traverse(o => {
      const m = o as THREE.Mesh
      if (m.isMesh && !isSky(m)) sizes.push([m, new THREE.Box3().setFromObject(m).getSize(new THREE.Vector3()).length()])
    })
    sizes.sort((a, b) => b[1] - a[1])
    if (sizes.length < 2 || sizes[0][1] < 1000 * sizes[1][1] || !sizes[1][1]) return
    sizes[0][0].visible = false
    leftOut = sizes[0][0].name.replace(/_/g, ' ') || 'one part'
  }
  function reset() {
    if (!root) return
    if (mixer) mixer.update(0)
    root.updateMatrixWorld(true)
    // bounds from the meshes in their current pose plus every bone position, so a rigged
    // character is framed as a whole even when the body is skinned
    const box = new THREE.Box3()
    if (!leftOut) leaveOut(root)
    root.traverse(o => {
      if (!o.visible) return
      const m = o as THREE.Mesh
      if (m.isMesh && !(m as THREE.SkinnedMesh).isSkinnedMesh && !isSky(m)) {
        // as it stands: its other shapes can put points far away
        const at = m.geometry.getAttribute('position') as THREE.BufferAttribute | undefined
        if (m.morphTargetInfluences?.length && at) box.union(new THREE.Box3().setFromBufferAttribute(at).applyMatrix4(m.matrixWorld))
        else box.expandByObject(m)
      }
      if (o.name.startsWith('bone')) box.expandByPoint(o.getWorldPosition(new THREE.Vector3()))
    })
    if (box.isEmpty()) box.setFromObject(root)
    const size = box.getSize(new THREE.Vector3()), c = box.getCenter(new THREE.Vector3())
    const r = Math.max(size.x, size.y, size.z, 0.05)   // a hand is about 0.2
    grid.position.y = box.min.y; grid.scale.setScalar(r / 500)
    radius = r
    camera.near = r / 5000; camera.far = r * 50; camera.updateProjectionMatrix()
    controls.minDistance = r / 20000; controls.maxDistance = r * 20
    view.place(new THREE.Vector3(c.x + r * 1.1, c.y + r * 0.35, c.z + r * 1.4), c)
  }
  const duration = $derived(clips.find(x => x.name === clip)?.duration ?? 0)
  // the whole-scene routes only do glb and dae, so obj is not offered there
  const downloadUrl = $derived(whole
    ? (fmt === 'dae' ? urls.sceneDaeZip(entry) : urls.scene(entry))
    : fmt === 'obj' ? urls.obj(shownEntry, section, pose)
    : fmt === 'dae' ? urls.daeZip(shownEntry, section, bank || undefined, part || undefined, texVariant, pose)
    : urls.glb(shownEntry, section, bank || undefined, part || undefined, texVariant, pose))
  $effect(() => { if (action) action.paused = !playing })
</script>

<div class="viewer" class:fill>
<div class="tools">
  {#if models.length > 1 && !whole}
    <select bind:value={section}>
      {#each models as m}<option value={m.section}>{m.title ?? m.meshes.join(', ')} ({m.triangles.toLocaleString()} tris)</option>{/each}
    </select>
  {/if}
  {#if banks.length && !fill && !single}
    <select bind:value={bank} title="Animation bank">
      <option value="">no animation</option>
      {#each shownBanks as b}<option value={b.key}>{b.label}{b.sequences ? ` · ${b.sequences} animations` : ''}</option>{/each}
    </select>
  {/if}
  {#if variants.length && !fill}
    <select bind:value={variant} title="Colour variant">
      <option value={undefined}>{ownName}</option>
      {#each variants as v}<option value={v.slot}>{v.name}</option>{/each}
    </select>
  {/if}
  {#if parts.length}
    {#each [['L', 'left'], ['R', 'right']] as [side, name]}
      {#if choices(side as 'L' | 'R').length}
        <select value={side === 'L' ? left : right} onchange={e => { const v = (e.target as HTMLSelectElement).value; if (side === 'L') left = v; else right = v }} title="What the {name} hand holds (the game's left is on the viewer's right)">
          <option value="">{name}: none</option>
          {#each choices(side as 'L' | 'R') as c}<option value={c}>{name}: {c === 'bat' ? 'bat' : c}</option>{/each}
        </select>
      {/if}
    {/each}
  {/if}
  <label><input type="checkbox" bind:checked={wire}> wireframe</label>
  <label title="a soft ambient light and a headlight on the camera; off shows the game's own shading alone"><input type="checkbox" bind:checked={lit}> lighting</label>
  {#if overlay}<label title="the stadium's collision panels: fences, walls, dugouts"><input type="checkbox" bind:checked={showLines}> collision</label>{/if}
  {#if overlay && showLines && tagLegend.length}<span class="legend">{#each tagLegend as l}<span title="{l.n} triangles"><i style="background:{l.css}"></i>{tagName(l.tag)}</span>{/each}</span>{/if}
  <button onclick={reset}>Reset view</button>
  <select bind:value={fmt} title="Download format">
    <option value="glb" title="glTF binary: the skeleton, the selected animation bank and the textures, all in one file. For the animations, set Blender's scene to 30 frames a second before importing">.glb</option>
    {#if !whole}<option value="obj" title="Wavefront OBJ: geometry in the current pose only - no skeleton, no animation, no vertex colours">.obj</option>{/if}
    <option value="dae" title="COLLADA, with the skeleton and the selected animation bank; downloads as a zip, because the document names its textures as files beside it">.dae (zip)</option>
  </select>
  <a class="btn" href={downloadUrl}>Download{whole ? ' (whole scene)' : ''}</a>
  <span class="dim">{msg}{leftOut ? ` · not drawn: "${leftOut}", which is thousands of times as large as the rest` : ''}</span>
</div>
{#if clips.length}
  <div class="tools anim">
    <select value={clip} onchange={e => pickClip((e.target as HTMLSelectElement).value)}>
      {#each clipGroups as g}
        {#if clipGroups.length > 1}
          <optgroup label={g.label}>{#each g.clips as c}<option value={c.name}>{c.name} ({Math.round(c.duration * FPS)} frames)</option>{/each}</optgroup>
        {:else}
          {#each g.clips as c}<option value={c.name}>{single ? shortName(c.name) : c.name} ({Math.round(c.duration * FPS)} frames)</option>{/each}
        {/if}
      {/each}
    </select>
    <button onclick={seqAdd} title="add this animation to the end of the sequence; a sequence can mix animations from different banks">+ add to sequence</button>
    <button onclick={() => { if (seqOn && !playing && seqFrame >= seqTotal) seqT = 0; playing = !playing }}>{playing ? '⏸ pause' : '▶ play'}</button>
    {#if seqOn && seqClips.length}
      <input type="range" min="0" max={Math.max(1, seqTotal)} value={seqFrame} oninput={e => seqSeek(+(e.target as HTMLInputElement).value)} style="flex:1;min-width:120px">
      <span class="dim mono">sequence frame {seqFrame} / {seqTotal}</span>
    {:else}
      <input type="range" min="0" max={Math.max(1, Math.round(duration * FPS))} value={frame} oninput={e => seek(+(e.target as HTMLInputElement).value)} style="flex:1;min-width:120px">
      <span class="dim mono">frame {frame} / {Math.round(duration * FPS)}</span>
    {/if}
    <select bind:value={speed} title="speed">
      <option value={0.25}>¼×</option><option value={0.5}>½×</option><option value={1}>1×</option><option value={2}>2×</option>
    </select>
  </div>
  {#if seq.length}
    <div class="tools seq">
      <button class:primary={!seqOn} onclick={seqStart} title="play the animations below one after another as one long animation">▶ play sequence</button>
      {#each seq as it, i}
        <span class="item" class:on={seqOn && seqIdx === i} class:missing={!clips.some(c => c.name === it.name)}>
          <button class="lnk" onclick={() => seqJump(i)} title={`${it.name} · starts at sequence frame ${seqFrames.slice(0, i).reduce((a, b) => a + b, 0)}`}>{i + 1}. {shortName(it.name)}</button>
          <button class="x" onclick={() => seqMove(i, -1)} disabled={i === 0} title="move earlier">←</button>
          <button class="x" onclick={() => seqMove(i, 1)} disabled={i === seq.length - 1} title="move later">→</button>
          <button class="x" onclick={() => seqRemove(i)} title="remove">×</button>
        </span>
      {/each}
      <label title="start over after the last animation"><input type="checkbox" bind:checked={seqLoop}> loop</label>
      <select bind:value={blend} title="how each animation takes over from the one before: a straight cut, or a short fade from the previous one's last pose">
        <option value={0}>cut</option><option value={4}>blend 4 frames</option><option value={8}>blend 8 frames</option><option value={15}>blend 15 frames</option>
      </select>
      <button onclick={() => { seq = []; seqOn = false; if (clip) play(clip) }}>clear</button>
      <span class="dim mono">{seq.length} animation{seq.length === 1 ? '' : 's'} · {seqTotal} frames ({(seqTotal / FPS).toFixed(1)} s)</span>
    </div>
  {/if}
{/if}
<div class="view" style:height={fill ? undefined : height} title={fill ? VIEW_HELP : undefined}>
  <canvas bind:this={canvas}></canvas>
  {#if zoom > 1.01}<button class="chip zoom" onclick={() => view.zoom(1)} title="Shift + scroll zooms">Zoom {zoom.toFixed(1)}× · back to 1×</button>{/if}
</div>
{#if !fill}<p class="dim small help">{VIEW_HELP}</p>{/if}
</div>

<style>
  .tools { display: flex; gap: 8px; align-items: center; flex-wrap: wrap; margin-bottom: 8px; }  /* not .bar: app.css uses that for progress bars */
  .seq { gap: 6px; }
  .seq .item { display: inline-flex; align-items: center; gap: 2px; border: 1px solid var(--line); border-radius: 12px; padding: 1px 4px 1px 8px; font-size: 12px; }
  .seq .item.on { border-color: var(--acc); background: color-mix(in srgb, var(--acc) 18%, transparent); }
  .seq .item.missing { opacity: 0.5; }
  .seq .lnk { background: none; border: 0; padding: 0 2px; color: inherit; cursor: pointer; font-size: 12px; }
  .seq .x { background: none; border: 0; padding: 0 3px; color: var(--fg); opacity: 0.7; cursor: pointer; font-size: 13px; line-height: 1; }
  .seq .x:hover:not(:disabled) { opacity: 1; }
  .seq .x:disabled { opacity: 0.2; cursor: default; }
  .mono { font-family: ui-monospace, Consolas, monospace; font-size: 12px; }
  .legend { display: inline-flex; gap: 10px; flex-wrap: wrap; font-size: 11px; color: var(--dim); }
  .legend i { display: inline-block; width: 10px; height: 10px; border-radius: 2px; margin-right: 4px; vertical-align: -1px; }
  .view { position: relative; min-height: 320px; }
  .fill { height: 100%; display: flex; flex-direction: column; }
  .fill .tools { margin: 0; padding: 6px 8px; font-size: 12px; border-bottom: 1px solid var(--line); }
  .fill .tools :is(button, select, .btn) { padding: 3px 7px; font-size: 12px; }
  .fill .view { flex: 1; min-height: 120px; }
  .fill canvas { border: none; border-radius: 0; }
  .zoom { position: absolute; right: 10px; bottom: 8px; }
  .help { margin: 6px 0 0; }
  canvas { position: absolute; inset: 0; width: 100%; height: 100%; display: block; outline: none; border: 1px solid var(--line); border-radius: 6px; background: #101216; }
</style>
