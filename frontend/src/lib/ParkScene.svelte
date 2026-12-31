<script lang="ts" module>
  import type { PropSpot } from './api'
  interface Face { file: number; panel: NonNullable<PropSpot['panel']> }
  /** A thing drawn in the park: every model of `urls` at one place. */
  export interface SceneItem { face?: Face; frame?: number; restingPlant?: boolean; id: string; urls: string[]; pos: number[]; rot: number; scale: number[]; area: number[][]; areaBad: boolean; aims: SceneAim[]; person?: string }   // person: a fielder, drawn as a figure with this name
  /** Directions it throws in: degrees with the clock from straight out, seen from above. */
  export interface SceneAim { from: number; spread: number; reach: number; colour: number }
  /** The corners of an area as one goes around it, whatever their own order. */
  export function around(area: number[][]): number[][] {
    const mid = [0, 1].map(n => area.reduce((t, c) => t + c[n], 0) / area.length)
    const turn = (c: number[]) => Math.atan2(c[1] - mid[1], c[0] - mid[0])
    return [...area].sort((a, b) => turn(a) - turn(b))
  }
  /** The fence as it is to be: how each point was moved, and whether the picture goes along. */
  export interface SceneFence { f: Fence; points: FenceMove[]; picture: boolean; shown: boolean; marks: number[][] }
  /** What of the park is drawn. */
  import type { Fence, FenceMove } from './api'
  export interface Layers { field: boolean; ground: boolean; foul: boolean; scenery: boolean; points: boolean }
</script>

<script lang="ts">
  // A park in 3D, with the things that stand in it. Click one to select it, and drag its
  // handles to move or turn it. It draws what it is given and says what was asked for.
  import { onMount, untrack } from 'svelte'
  import * as THREE from 'three'
  import type { OrbitControls } from 'three/examples/jsm/controls/OrbitControls.js'
  import { TransformControls } from 'three/examples/jsm/controls/TransformControls.js'
  import type { GLTF } from 'three/examples/jsm/loaders/GLTFLoader.js'
  import * as SkeletonUtils from 'three/examples/jsm/utils/SkeletonUtils.js'
  import { urls, type ParkPoint } from './api'
  import { bend, fenceAt, type Bend } from './fence'
  import { panelMap, stadiumLook, startFrame, type ParkView } from './stadiumScene'
  import { modelLoader } from './layers'
  import { collisionMesh, disposeScene, dress, isGlare, isSky, ViewCamera, type CollisionJson, type TagLegend } from './scene3d'

  let { park, entry, items, scenery = [], points = [], layers, selected, mode, height, turn, animate = true, lit = true, legend = $bindable([]), names = $bindable({}), fence = null, onselect, onmove, oncorner, onfence, onkey }: {
    entry: number
    items: SceneItem[]
    park: ParkView
    scenery?: { url: string; section: number }[]              // models that stand where their file puts them
    points?: ParkPoint[]
    layers: Layers
    selected: string | null
    mode: 'move' | 'turn' | 'area' | null    // which handles the selected thing has
    height: boolean                 // whether it can be moved up and down
    turn: boolean
    animate?: boolean
    lit?: boolean
    legend?: TagLegend[]
    names?: Record<string, string>
    fence?: SceneFence | null
    onselect: (id: string | null) => void
    onmove: (id: string, pos: number[], rot: number) => void
    oncorner?: (id: string, n: number, at: number[]) => void   // a corner of its area was dragged
    onfence?: (id: string, out: number, lift: number, first: boolean) => void   // since the handle was taken
    onkey?: (e: KeyboardEvent) => void
  } = $props()

  const RADIUS = 200                // about the size of a park, which sets how fast the camera moves
  let zoom = $state(1)
  const IDLE = /taiki|normal|kihon|walk/   // of a thing's several animations, the one it rests in
  const DEG = Math.PI / 180

  let canvas: HTMLCanvasElement
  let msg = $state('loading…')
  let ready = $state(false)
  let renderer: THREE.WebGLRenderer, camera: THREE.PerspectiveCamera, controls: OrbitControls, view: ViewCamera, gizmo: TransformControls
  const scene = new THREE.Scene()
  const thingsRoot = new THREE.Group(), sceneryRoot = new THREE.Group(), pointsRoot = new THREE.Group()
  const cornersRoot = new THREE.Group(), aimsRoot = new THREE.Group(), fenceRoot = new THREE.Group()
  const held = new THREE.Object3D()   // what the handles of the fence hang on
  let field = $state.raw<THREE.Object3D | null>(null)
  let ground = $state.raw<THREE.Group | null>(null), foul = $state.raw<THREE.Group | null>(null)
  let alive = true
  let dragging = false
  let corner = $state<number | null>(null)   // the corner being dragged

  /** One thing in the scene. Its models are children, and its outline is as large as they are. */
  class Holder {
    group = new THREE.Group()
    area: THREE.LineLoop | null = null
    outline: THREE.Box3Helper | null = null
    mixers: THREE.AnimationMixer[] = []
    key: string | null = null
  }
  const holders = new Map<string, Holder>()
  const loaded = new Map<string, Promise<GLTF>>()
  function glb(url: string) {
    let p = loaded.get(url)
    if (!p) loaded.set(url, p = modelLoader().loadAsync(url))
    return p
  }

  const maps = new Map<number, THREE.Texture>()
  /** A copy of a model, dressed, with its resting animation. */
  function stand(g: GLTF, into: THREE.Group, mixers: THREE.AnimationMixer[], section?: number, item?: SceneItem) {
    const copy = SkeletonUtils.clone(g.scene)
    dress(copy, 1e5, { lit, wire: false })   // drawn after the park it stands in
    if (section !== undefined) stadiumLook(copy, park, section)
    if (item?.face) {
      const { file, panel } = item.face
      stadiumLook(copy, park, undefined, panel, panelMap(maps, file, panel.texture))
    }
    into.add(copy)
    const clip = g.animations.find(a => IDLE.test(a.name)) ?? g.animations[0]
    if (clip) {
      const m = new THREE.AnimationMixer(copy)
      m.clipAction(clip).play()
      // Letters and backing plates share one pose. Lights and the sign loop.
      m.setTime((item?.frame ?? startFrame(park.id, section)) / 30)
      if (item?.frame === undefined) mixers.push(m)
    }
  }

  onMount(() => {
    renderer = new THREE.WebGLRenderer({ canvas, antialias: true })
    renderer.setPixelRatio(devicePixelRatio)
    scene.background = new THREE.Color(0x101216)
    camera = new THREE.PerspectiveCamera(45, 1, 0.1, 100000)
    canvas.addEventListener('pointerdown', grab)   // before the camera's, which it can hold back
    view = new ViewCamera(canvas, camera, () => RADIUS, () => [field, thingsRoot, sceneryRoot], z => (zoom = z))
    controls = view.controls
    controls.maxDistance = 1500
    // a soft ambient plus a headlight riding on the camera, for the lit materials
    scene.add(new THREE.AmbientLight(0xffffff, 1.6))
    const head = new THREE.DirectionalLight(0xffffff, 1.8); head.position.set(0.3, 0.6, 1); camera.add(head); scene.add(camera)
    scene.add(thingsRoot, sceneryRoot, pointsRoot, cornersRoot, aimsRoot, fenceRoot, held)
    gizmo = new TransformControls(camera, canvas)
    gizmo.setSize(0.9)
    scene.add(gizmo.getHelper())
    gizmo.addEventListener('dragging-changed', e => { dragging = !!e.value; controls.enabled = !dragging; taken = dragging && onFence(selected) ? held.position.clone() : null; first = true })
    gizmo.addEventListener('objectChange', moved)
    reset()
    ready = true
    const clock = new THREE.Clock()
    let w = 0, h = 0
    const tick = () => {
      if (!alive) return
      if (canvas.clientWidth !== w || canvas.clientHeight !== h) {
        w = canvas.clientWidth; h = canvas.clientHeight
        if (w && h) { renderer.setSize(w, h, false); camera.aspect = w / h; camera.updateProjectionMatrix() }
      }
      const dt = clock.getDelta()
      if (animate) {
        for (const x of holders.values()) for (const m of x.mixers) m.update(dt)
        for (const g of sceneryRoot.children) for (const m of (g.userData.mixers ?? []) as THREE.AnimationMixer[]) m.update(dt)
      }
      view.update(dt)
      renderer.render(scene, camera)
      requestAnimationFrame(tick)
    }
    tick()
    return () => {
      alive = false
      gizmo.detach()
      gizmo.dispose()
      disposeScene(scene, renderer)
    }
  })

  // the park itself, and what a ball hits
  let loads = 0
  /** Where the fence stands in what was loaded. */
  let stands = { field: null as Stand | null, ground: null as Stand | null }
  interface Stand { points: FenceMove[] }
  let read = { entry: -1, stamp: '' }
  const stamp = $derived(fence?.f.stamp ?? '')
  /** Where the file has the fence that is being read. */
  function standNow(picture: boolean): Stand | null {
    if (!fence) return null
    const points = fence.f.points.map(p => picture && !fence.f.picture ? { out: 0, lift: 0 } : { out: p.out, lift: p.lift })
    return { points }
  }
  $effect(() => {
    if (!ready) return
    const e = entry
    const at = untrack(() => [standNow(true), standNow(false)])
    // the fence was read after the park, which didn't change
    const only = read.entry === e && read.stamp === '' && stamp !== ''
    read = { entry: e, stamp }
    if (only) { [stands.field, stands.ground] = at; return }
    const my = ++loads
    if (!untrack(() => field)) msg = 'loading…'
    modelLoader().loadAsync(urls.scene(e)).then(g => {
      if (my !== loads || !alive) return
      if (field) scene.remove(field)
      dress(g.scene, 0, { lit, wire: false })
      stadiumLook(g.scene, park)
      scene.add(g.scene)
      stands.field = at[0] ?? standNow(true)
      field = g.scene
      msg = ''
    }, err => { if (my === loads) msg = 'could not load the park: ' + err })
    fetch(urls.collision(e)).then(r => r.json()).then((j: CollisionJson) => {
      if (my !== loads || !alive) return
      for (const g of [ground, foul]) if (g) scene.remove(g)
      // the high bit of a surface marks it as foul
      const only = (want: boolean) => {
        const at = j.tags.flatMap((t, i) => !!(t & 0x80) === want ? [i] : [])
        return collisionMesh({ triangles: at.map(i => j.triangles[i]), tags: at.map(i => j.tags[i]), names: j.names })
      }
      const [a, b] = [only(false), only(true)]
      scene.add(a.group, b.group)
      stands.ground = at[1] ?? standNow(false)
      ground = a.group; foul = b.group
      legend = [...a.legend, ...b.legend]
      names = j.names ?? {}
    }).catch(() => { legend = [] })
  })
  $effect(() => { const on = layers.field; if (field) field.visible = on })
  $effect(() => { const on = layers.ground; if (ground) ground.visible = on })
  $effect(() => { const on = layers.foul; if (foul) foul.visible = on })
  $effect(() => { sceneryRoot.visible = layers.scenery })
  $effect(() => { pointsRoot.visible = layers.points })
  $effect(() => {
    const on = lit
    scene.traverse(o => { const ms = o.userData?.mats; if (ms) (o as THREE.Mesh).material = on ? ms.lit : ms.unlit })
  })

  /** Bends everything of a part of the scene. */
  function shape(root: THREE.Object3D, to: Bend | null) {
    root.updateMatrixWorld(true)
    const done = new Set<THREE.BufferGeometry>()
    const p = new THREE.Vector3()
    root.traverse(o => {
      const g = (o as THREE.Mesh).geometry
      if (!g?.attributes.position || done.has(g) || isSky(o) || isGlare(o)) return
      done.add(g)
      const at = g.attributes.position
      if (!to && !g.userData.was) return
      const was: Float32Array = g.userData.was ??= Float32Array.from({ length: at.count * 3 }, (_, i) => at.getComponent(Math.floor(i / 3), i % 3))
      const back = o.matrixWorld.clone().invert()
      for (let i = 0; i < at.count; i++) {
        p.fromArray(was, i * 3)
        const n = to && (p.applyMatrix4(o.matrixWorld), to(p.x, p.y, p.z))
        if (n) p.fromArray(n).applyMatrix4(back)
        else p.fromArray(was, i * 3)
        at.setXYZ(i, p.x, p.y, p.z)
      }
      at.needsUpdate = true
      g.computeBoundingSphere()
      g.boundingBox = null
    })
  }
  // the park as the fence on the page makes it
  $effect(() => {
    const want = fence, zero = want?.f.points.map(() => ({ out: 0, lift: 0 }))
    if (field) shape(field, want && stands.field ? bend(want.f, stands.field.points, want.picture ? want.points : zero!) : null)
  })
  $effect(() => {
    const to = fence && stands.ground ? bend(fence.f, stands.ground.points, fence.points) : null
    for (const g of [ground, foul]) if (g) shape(g, to)
  })

  // the fence's own marks: a face over each stretch, a line along its top and a dot at each point
  const onFence = (id: string | null) => !!id?.startsWith('fence:')
  /** The points that a selection of the fence holds. */
  function holds(id: string | null): number[] {
    if (!fence || !id || !onFence(id)) return []
    const n = Number(id.slice(7))
    if (id[6] === 'p') return [n]
    if (id[6] === 's') return [fence.f.stretches[n].from, fence.f.stretches[n].to]
    return fence.f.points.flatMap((p, i) => p.free ? [i] : [])
  }
  const angleOf = (n: number) => { const [x, z] = fence!.f.points[n].at; return Math.atan2(x, -z) }
  /** Where the handle of a selection is: on top of the fence, in the middle of what is held. */
  function handleAt(id: string): THREE.Vector3 {
    const all = holds(id).map(angleOf), a = (Math.min(...all) + Math.max(...all)) / 2
    const { far, top } = fenceAt(fence!.f, fence!.points)(a)
    return new THREE.Vector3(Math.sin(a) * far, top, -Math.cos(a) * far)
  }
  const dots = new Map<string, THREE.Sprite>()
  function dot(colour: string, text = '') {
    const c = document.createElement('canvas'); c.width = c.height = 64
    const x = c.getContext('2d')!
    x.beginPath(); x.arc(32, 32, 24, 0, 7); x.fillStyle = colour; x.fill()
    x.lineWidth = 7; x.strokeStyle = '#101216'; x.stroke()
    x.fillStyle = '#101216'; x.font = '800 40px system-ui, sans-serif'; x.textAlign = 'center'; x.textBaseline = 'middle'; x.fillText(text, 32, 34)
    const map = new THREE.CanvasTexture(c); map.colorSpace = THREE.SRGBColorSpace
    const s = new THREE.Sprite(new THREE.SpriteMaterial({ map, depthTest: false, sizeAttenuation: false }))
    s.renderOrder = 5e5
    return s
  }
  $effect(() => {
    fenceRoot.traverse(o => { const m = o as THREE.Mesh; if (m.geometry && !(o as THREE.Sprite).isSprite) { m.geometry.dispose(); (m.material as THREE.Material).dispose() } else if ((o as THREE.Sprite).isSprite) { const k = (o as THREE.Sprite).material; k.map?.dispose(); k.dispose() } })
    fenceRoot.clear(); dots.clear()
    if (!fence?.shown) return
    const at = fenceAt(fence.f, fence.points), taken = holds(selected), whole = selected === 'fence:all'
    fence.f.stretches.forEach((s, n) => {
      const from = angleOf(s.from), wide = angleOf(s.to) - from, id = 'fence:s' + n, on = id === selected || whole
      // more than enough to pass every corner closely
      const steps = Math.max(2, Math.ceil(wide / 0.02))
      const rows = Array.from({ length: steps + 1 }, (_, i) => {
        const a = from + wide * i / steps, { far, top } = at(a), r = far - 0.15
        return [new THREE.Vector3(Math.sin(a) * r, 0.05, -Math.cos(a) * r), new THREE.Vector3(Math.sin(a) * r, top, -Math.cos(a) * r)]
      })
      const face = new THREE.Mesh(new THREE.BufferGeometry().setFromPoints(rows.slice(1).flatMap((b, i) => [rows[i][0], b[0], b[1], rows[i][0], b[1], rows[i][1]])),
        new THREE.MeshBasicMaterial({ color: 0x5aa9ff, transparent: true, opacity: on ? 0.3 : 0, depthTest: false, depthWrite: false, side: THREE.DoubleSide }))
      face.renderOrder = 3e5; face.userData.id = id
      const top = new THREE.Line(new THREE.BufferGeometry().setFromPoints(rows.map(r => r[1])), new THREE.LineBasicMaterial({ color: on ? 0x5aa9ff : 0xffffff, transparent: true, opacity: on ? 1 : 0.55, depthTest: false }))
      top.renderOrder = 3e5
      fenceRoot.add(face, top)
    })
    fence.f.points.forEach((p, n) => {
      if (!p.free) return
      const a = angleOf(n), { far, top } = at(a), on = taken.includes(n), d = dot(on ? '#5aa9ff' : '#ffffff')
      d.position.set(Math.sin(a) * far, top, -Math.cos(a) * far)
      d.scale.setScalar(on ? 0.026 : 0.019)
      dots.set('fence:p' + n, d); fenceRoot.add(d)
    })
    for (const [x, z] of fence.marks) {
      const d = dot('#ff9a4f', '!'); d.position.set(x, at(Math.atan2(x, -z)).top + 3, z); d.scale.setScalar(0.04); fenceRoot.add(d)
    }
  })
  function dotAt(e: PointerEvent): string | null {
    const r = canvas.getBoundingClientRect()
    for (const [id, d] of dots) {
      const p = d.position.clone().project(camera)
      if (p.z < 1 && Math.hypot(r.left + (p.x + 1) / 2 * r.width - e.clientX, r.top + (1 - p.y) / 2 * r.height - e.clientY) < 11) return id
    }
    return null
  }
  let taken: THREE.Vector3 | null = null, first = false

  // the props that stand where their file puts them
  $effect(() => {
    if (!ready) return
    const want = new Map(scenery.map(s => [s.url + '|' + park.night, s] as const))
    for (const g of [...sceneryRoot.children]) if (!want.has(g.name)) sceneryRoot.remove(g)
    for (const [key, { url, section }] of want) {
      if (sceneryRoot.children.some(g => g.name === key)) continue
      const g = new THREE.Group(); g.name = key; g.userData.mixers = []
      sceneryRoot.add(g)
      glb(url).then(m => { if (alive && g.parent) stand(m, g, g.userData.mixers, section) }, () => {})
    }
  })

  // the bases: a dot on the ground with its name
  function label(text: string, colour: string) {
    const c = document.createElement('canvas'); c.width = 256; c.height = 64
    const x = c.getContext('2d')!
    x.font = '600 30px system-ui, sans-serif'; x.textAlign = 'center'; x.textBaseline = 'middle'
    x.lineWidth = 6; x.strokeStyle = '#101216'; x.strokeText(text, 128, 32)
    x.fillStyle = colour; x.fillText(text, 128, 32)
    const map = new THREE.CanvasTexture(c); map.colorSpace = THREE.SRGBColorSpace
    const s = new THREE.Sprite(new THREE.SpriteMaterial({ map, depthTest: false, sizeAttenuation: false }))
    s.scale.set(0.16, 0.04, 1); s.center.set(0.5, -0.2); s.renderOrder = 3e5
    return s
  }
  $effect(() => {
    pointsRoot.clear()
    for (const p of points) {
      const dot = new THREE.Mesh(new THREE.CircleGeometry(0.7, 20).rotateX(-Math.PI / 2), new THREE.MeshBasicMaterial({ color: '#ffffff', depthTest: false, transparent: true }))
      dot.position.set(p.pos[0], 0.1, p.pos[1]); dot.renderOrder = 3e5
      const l = label(p.name, '#ffffff'); l.position.copy(dot.position)
      pointsRoot.add(dot, l)
    }
  })

  /** A plain figure, about as tall as a character. */
  function figure(into: THREE.Group) {
    const look = new THREE.MeshLambertMaterial({ color: 0x7ec8a0 })
    const body = new THREE.Mesh(new THREE.CapsuleGeometry(0.4, 0.7, 4, 12), look), head = new THREE.Mesh(new THREE.SphereGeometry(0.42, 16, 12), look)
    body.position.y = 0.75; head.position.y = 1.75
    into.add(body, head)
  }

  function build(h: Holder, it: SceneItem, key: string) {
    h.key = key
    Promise.all(it.urls.map(u => glb(u).catch(() => null))).then(all => {
      if (!alive || h.key !== key) return
      h.group.clear(); h.mixers = []
      const inner = new THREE.Group()
      for (const g of all) if (g) stand(g, inner, h.mixers, undefined, it)
      // parkPlant_resetTransform / parkPlant_resetScale. Keep the edit handle at the actual position.
      if (it.restingPlant) { inner.scale.setScalar(0.2); inner.position.y = -0.24 }
      if (it.person) figure(inner)
      // still something to click when there is nothing to draw
      if (!inner.children.length) inner.add(new THREE.Mesh(new THREE.OctahedronGeometry(1.2), new THREE.MeshBasicMaterial({ color: 0xe6b450 })))
      inner.updateMatrixWorld(true)
      h.outline = new THREE.Box3Helper(new THREE.Box3().setFromObject(inner).expandByScalar(0.1), 0x5aa9ff)
      // over everything, so that what lies in the ground is found too
      const line = h.outline.material as THREE.LineBasicMaterial
      line.depthTest = false; line.transparent = true
      h.outline.renderOrder = 4e5
      h.outline.visible = selected === it.id
      h.group.add(inner, h.outline)
      if (it.person) { const l = label(it.person, '#7ec8a0'); l.position.y = 2.3; h.group.add(l) }
    })
  }

  $effect(() => {
    if (!ready) return
    const want = new Set(items.map(i => i.id))
    for (const [id, h] of holders) if (!want.has(id)) {
      if (gizmo.object === h.group) gizmo.detach()
      h.key = null
      thingsRoot.remove(h.group)
      if (h.area) thingsRoot.remove(h.area)
      holders.delete(id)
    }
    for (const it of items) {
      let h = holders.get(it.id)
      if (!h) { h = new Holder(); h.group.userData.id = it.id; holders.set(it.id, h); thingsRoot.add(h.group) }
      const key = it.urls.join('|') + (it.restingPlant ? '|rest' : '') + '|' + (it.frame ?? '')
      if (h.key !== key) build(h, it, key)
      h.group.position.fromArray(it.pos)
      h.group.rotation.set(0, it.rot * DEG, 0)
      h.group.scale.fromArray(it.scale)
      if (h.area) { thingsRoot.remove(h.area); h.area.geometry.dispose(); h.area = null }
      if (it.area.length === 4) {
        const at = around(it.area).map(c => new THREE.Vector3(c[0], 0.3, c[1]))
        h.area = new THREE.LineLoop(new THREE.BufferGeometry().setFromPoints(at), new THREE.LineBasicMaterial({ color: it.areaBad ? 0xff5a4f : 0xe6b450, depthTest: false, transparent: true }))
        h.area.renderOrder = 3e5
        thingsRoot.add(h.area)
      }
    }
  })

  // the handles of what is selected
  $effect(() => {
    if (!ready) return
    void items
    for (const [id, h] of holders) if (h.outline) h.outline.visible = id === selected
    if (fence?.shown && mode && holds(selected).length) {
      const at = handleAt(selected!)
      held.position.copy(at)
      held.rotation.set(0, -Math.atan2(at.x, -at.z), 0)   // its z points to home
      gizmo.setMode('translate'); gizmo.setSpace('local')
      gizmo.showX = false; gizmo.showY = gizmo.showZ = true
      if (gizmo.object !== held) gizmo.attach(held)
      return
    }
    gizmo.setSpace('world')
    const h = selected ? holders.get(selected) : undefined
    if (!h || !mode || mode === 'area' || (mode === 'turn' && !turn)) { gizmo.detach(); return }
    gizmo.setMode(mode === 'turn' ? 'rotate' : 'translate')
    gizmo.showX = gizmo.showZ = mode === 'move'
    gizmo.showY = mode === 'turn' || height
    if (gizmo.object !== h.group) gizmo.attach(h.group)
  })

  // the corners of the selected thing's area
  function round(text: string) {
    const c = document.createElement('canvas'); c.width = c.height = 64
    const x = c.getContext('2d')!
    x.beginPath(); x.arc(32, 32, 27, 0, 7)
    x.fillStyle = '#e6b450'; x.fill()
    x.lineWidth = 6; x.strokeStyle = '#101216'; x.stroke()
    x.fillStyle = '#101216'; x.font = '700 32px system-ui, sans-serif'; x.textAlign = 'center'; x.textBaseline = 'middle'
    x.fillText(text, 32, 34)
    const map = new THREE.CanvasTexture(c); map.colorSpace = THREE.SRGBColorSpace
    const s = new THREE.Sprite(new THREE.SpriteMaterial({ map, depthTest: false, sizeAttenuation: false }))
    s.scale.set(0.04, 0.04, 1); s.renderOrder = 5e5
    return s
  }
  for (let n = 1; n <= 4; n++) cornersRoot.add(round(String(n)))
  $effect(() => {
    const it = mode === 'area' ? items.find(i => i.id === selected) : undefined
    cornersRoot.visible = it?.area.length === 4
    if (cornersRoot.visible) it!.area.forEach((c, n) => cornersRoot.children[n].position.set(c[0], 0.3, c[1]))
  })
  const flat = new THREE.Plane(new THREE.Vector3(0, 1, 0), -0.3)
  function cornerAt(e: PointerEvent): number {
    if (!cornersRoot.visible) return -1
    const r = canvas.getBoundingClientRect()
    return cornersRoot.children.findIndex(c => {
      const p = c.position.clone().project(camera)
      return p.z < 1 && Math.hypot(r.left + (p.x + 1) / 2 * r.width - e.clientX, r.top + (1 - p.y) / 2 * r.height - e.clientY) < 15
    })
  }
  function grab(e: PointerEvent) {
    const n = e.button === 0 ? cornerAt(e) : -1
    if (n < 0) return
    corner = n
    controls.enabled = false
    canvas.setPointerCapture(e.pointerId)
  }
  function drag(e: PointerEvent) {
    if (corner === null) { if (!e.buttons) canvas.style.cursor = cornerAt(e) < 0 ? '' : 'grab'; return }
    aimRay(e)
    const at = ray.ray.intersectPlane(flat, new THREE.Vector3())
    if (at && selected && Math.abs(at.x) < 500 && Math.abs(at.z) < 500) oncorner?.(selected, corner, [at.x, at.z].map(v => Math.round(v * 100) / 100))
  }
  function drop() {
    if (corner === null) return
    corner = null
    controls.enabled = true
  }

  // where the selected thing throws, as part of a circle on the ground
  $effect(() => {
    for (const o of aimsRoot.children) { const m = o as THREE.Mesh; m.geometry.dispose(); (m.material as THREE.Material).dispose() }
    aimsRoot.clear()
    const it = items.find(i => i.id === selected)
    for (const a of it?.aims ?? []) {
      const steps = Math.max(2, Math.ceil(a.spread / 5))
      const rim = Array.from({ length: steps + 1 }, (_, n) => {
        const t = (a.from + a.spread * n / steps) * DEG
        return new THREE.Vector3(Math.sin(t) * a.reach, 0, -Math.cos(t) * a.reach)
      })
      const fan = rim.slice(1).flatMap((p, n) => [new THREE.Vector3(), rim[n], p])
      const look = { color: a.colour, depthTest: false, transparent: true }
      const face = new THREE.Mesh(new THREE.BufferGeometry().setFromPoints(fan), new THREE.MeshBasicMaterial({ ...look, opacity: 0.28, side: THREE.DoubleSide }))
      const edge = new THREE.Line(new THREE.BufferGeometry().setFromPoints([new THREE.Vector3(), ...rim, new THREE.Vector3()]), new THREE.LineBasicMaterial(look))
      for (const o of [face, edge]) { o.position.set(it!.pos[0], 0.2, it!.pos[2]); o.renderOrder = 3e5; aimsRoot.add(o) }
    }
  })

  function moved() {
    if (gizmo.object === held) {
      if (!taken || !selected) return
      const by = held.position.clone().sub(taken), a = Math.atan2(taken.x, -taken.z)
      const round = (v: number) => Math.round(v * 10) / 10
      onfence?.(selected, round(by.x * Math.sin(a) - by.z * Math.cos(a)), round(by.y), first)
      first = false
      return
    }
    const o = gizmo.object
    const it = o && items.find(i => i.id === selected)
    if (!o || !it) return
    const round = (v: number) => Math.round(v * 1000) / 1000
    if (mode === 'move') { onmove(it.id, o.position.toArray().map(round), it.rot); return }
    // the shortest way from the turn it had, so that it doesn't jump by a whole turn
    const now = 2 * Math.atan2(o.quaternion.y, o.quaternion.w) / DEG
    const by = ((now - it.rot) % 360 + 540) % 360 - 180
    onmove(it.id, it.pos, Math.round((it.rot + by) * 10) / 10)
  }

  // a click, as opposed to the drag that turns the view
  let down: { x: number; y: number; gizmo: boolean } | null = null
  const ray = new THREE.Raycaster()
  function aimRay(e: PointerEvent) {
    const r = canvas.getBoundingClientRect()
    ray.setFromCamera(new THREE.Vector2((e.clientX - r.left) / r.width * 2 - 1, 1 - (e.clientY - r.top) / r.height * 2), camera)
  }
  const seen = (o: THREE.Object3D | null): boolean => !o || (o.visible && seen(o.parent))
  function pick(e: PointerEvent) {
    const d = down
    down = null
    if (!d || d.gizmo || e.button !== 0 || Math.hypot(e.clientX - d.x, e.clientY - d.y) > 4) return
    const point = dotAt(e)
    if (point) { onselect(point); return }
    aimRay(e)
    const first = (o: THREE.Object3D, ok: (x: THREE.Object3D) => boolean) =>
      ray.intersectObject(o, true).find(h => (h.object as THREE.Mesh).isMesh && seen(h.object) && ok(h.object))
    let hit = first(thingsRoot, () => true)
    const face = fence?.shown ? first(fenceRoot, () => true) : undefined
    if (face && !(hit && hit.distance < face.distance)) hit = face
    // not through a wall, but what is half in the ground is taken
    const wall = hit && field?.visible ? first(field, o => !isSky(o) && !isGlare(o)) : undefined
    if (!hit || (wall && wall.distance < hit.distance - 3)) { onselect(null); return }
    let o: THREE.Object3D | null = hit.object
    while (o && !o.userData.id) o = o.parent
    onselect(o?.userData.id ?? null)
  }

  /** Behind home plate, looking at the outfield. */
  export function reset() {
    view.place(new THREE.Vector3(0, 42, 48), new THREE.Vector3(0, 0, -42))
  }
  /** From above, with the outfield at the top. */
  export function above() {
    view.place(new THREE.Vector3(0, 190, -49.9), new THREE.Vector3(0, 0, -50))
  }
  function large(id: string): number {
    const o = holders.get(id)?.outline
    return o ? o.box.getSize(new THREE.Vector3()).length() : 0
  }
  /** Moves the view to one thing. */
  export function look(id: string) {
    const it = items.find(i => i.id === id)
    if (!it && !(fence && holds(id).length)) return
    const at = it ? new THREE.Vector3().fromArray(it.pos) : handleAt(id)
    const from = camera.position.clone().sub(controls.target).normalize()
    // from the field, because the stands hide what is at the edge
    const field = new THREE.Vector3(-at.x, 0, -42 - at.z)
    if (field.length() > 25) from.copy(field.normalize()).setY(0.6).normalize()
    from.multiplyScalar(it ? Math.max(22, large(id) * 2.5) : 40)
    view.place(from.add(at), at)
  }
  /** Whether a thing is on screen. */
  export function inView(id: string): boolean {
    const it = items.find(i => i.id === id)
    if (!it && !(fence && holds(id).length)) return false
    const p = (it ? new THREE.Vector3().fromArray(it.pos) : handleAt(id)).project(camera)
    return p.z < 1 && Math.abs(p.x) < 0.9 && Math.abs(p.y) < 0.9
  }
  /** The place on the ground in the middle of the view. */
  export function middle(): number[] {
    const d = camera.getWorldDirection(new THREE.Vector3())
    const n = d.y < -0.05 ? camera.position.y / -d.y : 40
    return camera.position.clone().addScaledVector(d, Math.min(n, 150)).toArray()
  }
</script>

<div class="view">
  <canvas bind:this={canvas} aria-label="The park in 3D"
    onpointerdown={e => (down = { x: e.clientX, y: e.clientY, gizmo: dragging || corner !== null || !!gizmo?.axis })}
    onpointermove={drag} onpointercancel={drop}
    onpointerup={e => { drop(); pick(e) }} onkeydown={onkey}></canvas>
  {#if zoom > 1.01}<button class="chip zoom" onclick={() => view.zoom(1)} title="Shift + scroll zooms">Zoom {zoom.toFixed(1)}× · back to 1×</button>{/if}
  {#if msg}<span class="msg dim small">{msg}</span>{/if}
</div>

<style>
  .view { position: relative; width: 100%; height: 100%; min-width: 0; }
  canvas { position: absolute; inset: 0; width: 100%; height: 100%; display: block; background: #101216; outline: none; }
  .zoom { position: absolute; right: 10px; bottom: 8px; }
  .msg { position: absolute; left: 10px; bottom: 8px; pointer-events: none; }
</style>
