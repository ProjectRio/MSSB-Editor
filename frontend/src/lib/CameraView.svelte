<script lang="ts">
  // The camera moves of the game's scenes, drawn in a park: where the camera goes, and where it looks.
  import { onMount, untrack } from 'svelte'
  import * as THREE from 'three'
  import { api, urls, type CameraKey, type CameraMove } from './api'
  import { app } from './state.svelte'
  import { modelLoader } from './layers'
  import { disposeScene, dress, ViewCamera, VIEW_HELP } from './scene3d'

  let { entry }: { entry: number } = $props()
  const FPS = 60, RADIUS = 200
  let data = $state<{ moves: CameraMove[]; scenes: { name: string; moves: number[] }[] } | null>(null)
  let note = $state('')
  let n = $state(0)
  let through = $state(false)
  let playing = $state(true)
  let frame = $state(0)
  let msg = $state('loading the park…')
  let park = $state(0)
  let canvas: HTMLCanvasElement
  let scene: THREE.Scene, camera: THREE.PerspectiveCamera, view: ViewCamera
  let ready = $state(false)
  let field: THREE.Object3D | null = null
  const drawn = new THREE.Group(), film = new THREE.PerspectiveCamera(45, 1.35, 0.5, 14)
  let helper: THREE.CameraHelper
  let alive = true

  $effect(() => {
    const cur = entry
    data = null; note = ''; n = 0; frame = 0
    api.cameraMoves(cur).then(d => {
      if (cur !== entry) return
      data = d
      // start with a move that can be seen in the game
      n = d.scenes.find(s => !/^unused\d+$/.test(s.name))?.moves[0] ?? 0
    }).catch(e => { if (cur === entry) note = e.message })
  })
  const move = $derived(data?.moves[n])

  const word = (s: string) => s.replace(/([a-z])([A-Z0-9])/g, '$1 $2').toLowerCase()
  const NEVER = 'a scene that never plays'
  const sceneName = (s: string) => /^unused\d+$/.test(s) ? NEVER : word(s)
  const usedBy = $derived((data?.moves ?? []).map((_, i) => [...new Set(data!.scenes.filter(s => s.moves.includes(i)).map(s => sceneName(s.name)))].sort((a, b) => +(a === NEVER) - +(b === NEVER))))

  /** The value between the two keys around a frame. */
  function at(keys: CameraKey[], f: number): CameraKey {
    let i = keys.length - 1
    while (i > 0 && keys[i].frame > f) i--
    const a = keys[i], b = keys[i + 1]
    if (!b) return a
    const t = Math.min(1, Math.max(0, (f - a.frame) / Math.max(1, b.frame - a.frame)))
    const mix = (x: number, y: number) => x + (y - x) * t
    return { frame: f, pos: a.pos.map((v, k) => mix(v, b.pos[k])) as CameraKey['pos'], fov: a.fov === undefined ? undefined : mix(a.fov, b.fov ?? a.fov),
      angles: a.angles && b.angles ? [mix(a.angles[0], b.angles[0]), mix(a.angles[1], b.angles[1])] : a.angles }
  }

  function place(c: THREE.PerspectiveCamera, m: CameraMove, f: number) {
    const e = at(m.eye, f)
    c.position.fromArray(e.pos)
    if (m.target.length) c.lookAt(new THREE.Vector3(...at(m.target, f).pos))
    else if (e.angles) {
      const [yaw, pitch] = e.angles   // as in camera_aimFromRadianAngles in the decomp
      c.lookAt(e.pos[0] + Math.cos(yaw) * Math.cos(pitch), e.pos[1] + Math.sin(pitch), e.pos[2] + Math.sin(yaw) * Math.cos(pitch))
    }
    if (e.fov) { c.fov = e.fov * 180 / Math.PI; c.updateProjectionMatrix() }
  }

  onMount(() => {
    const renderer = new THREE.WebGLRenderer({ canvas, antialias: true })
    renderer.setPixelRatio(devicePixelRatio)
    scene = new THREE.Scene()
    scene.background = new THREE.Color(0x101216)
    camera = new THREE.PerspectiveCamera(45, 1, 0.1, 100000)
    view = new ViewCamera(canvas, camera, () => RADIUS, () => [field], () => {})
    view.controls.maxDistance = 1500
    scene.add(new THREE.AmbientLight(0xffffff, 1.6))
    const head = new THREE.DirectionalLight(0xffffff, 1.8); head.position.set(0.3, 0.6, 1); camera.add(head); scene.add(camera)
    helper = new THREE.CameraHelper(film)
    scene.add(drawn, film, helper)
    ready = true
    const clock = new THREE.Clock()
    let w = 0, h = 0
    const tick = () => {
      if (!alive) return
      if (canvas.clientWidth !== w || canvas.clientHeight !== h) {
        w = canvas.clientWidth; h = canvas.clientHeight
        if (w && h) { renderer.setSize(w, h, false); camera.aspect = w / h; camera.updateProjectionMatrix() }
      }
      const dt = clock.getDelta(), m = move
      if (m) {
        if (playing) frame = (frame + dt * FPS) % Math.max(1, m.frames)
        place(film, m, frame)
        helper.update()
      }
      if (through && m) {
        camera.near = 0.1; camera.zoom = 1
        place(camera, m, frame)
        camera.updateProjectionMatrix()
      } else view.update(dt)
      helper.visible = drawn.visible = !through
      renderer.render(scene, camera); requestAnimationFrame(tick)
    }
    tick()
    return () => { alive = false; disposeScene(scene, renderer) }
  })

  // the park it is drawn in
  $effect(() => {
    if (!ready) return
    const file = app.stadiums.find(s => s.id === park)?.files[0]?.entry
    if (file === undefined) return
    msg = 'loading the park…'
    modelLoader().loadAsync(urls.scene(file)).then(g => {
      if (!alive || file !== app.stadiums.find(s => s.id === park)?.files[0]?.entry) return
      if (field) scene.remove(field)
      dress(g.scene, 0, { lit: true, wire: false })
      // the game doesn't draw walls from behind, and some of its cameras stand behind one
      g.scene.traverse(o => { for (const m of Object.values(o.userData?.mats ?? {}) as THREE.Material[]) m.side = THREE.FrontSide })
      field = g.scene
      scene.add(field)
      msg = ''
    }, e => { msg = 'could not load the park: ' + e })
  })

  // the two paths, and a view of the whole move
  $effect(() => {
    const m = move
    if (!ready || !m) return
    frame = 0
    drawn.clear()
    const box = new THREE.Box3()
    for (const [keys, colour] of [[m.eye, 0x6cb0ff], [m.target, 0xffb84a]] as const) {
      if (!keys.length) continue
      const pts = Array.from({ length: 61 }, (_, i) => new THREE.Vector3(...at(keys, m.frames * i / 60).pos))
      for (const p of pts) box.expandByPoint(p)
      const line = new THREE.Line(new THREE.BufferGeometry().setFromPoints(pts), new THREE.LineBasicMaterial({ color: colour, depthTest: false }))
      const dots = new THREE.Points(new THREE.BufferGeometry().setFromPoints(keys.map(k => new THREE.Vector3(...k.pos))), new THREE.PointsMaterial({ color: colour, size: 7, sizeAttenuation: false, depthTest: false }))
      line.renderOrder = dots.renderOrder = 1e6
      drawn.add(line, dots)
    }
    around = box
    untrack(whole)
  })
  let around = new THREE.Box3()
  function whole() {
    if (through) return
    const mid = around.getCenter(new THREE.Vector3()), r = Math.max(12, around.getSize(new THREE.Vector3()).length())
    camera.fov = 45; camera.up.set(0, 1, 0)
    view.place(new THREE.Vector3(mid.x + r * 0.7, mid.y + r * 0.7, mid.z + r * 0.9), mid)
  }
  $effect(() => { if (ready && !through) untrack(whole) })
  const seek = (f: number) => { playing = false; frame = f }
</script>

{#if note}<p class="warn">{note}</p>{/if}
<div class="tools">
  <label>Move
    <select bind:value={n}>
      {#each data?.moves ?? [] as m, i}<option value={i}>{i + 1}: {usedBy[i][0] ?? 'no scene uses it'}{usedBy[i].length > 1 ? ` and ${usedBy[i].length - 1} more` : ''} ({m.frames} frames)</option>{/each}
    </select></label>
  <button onclick={() => (playing = !playing)}>{playing ? '⏸ pause' : '▶ play'}</button>
  <input type="range" min="0" max={move?.frames ?? 1} value={frame} oninput={e => seek(+(e.target as HTMLInputElement).value)} aria-label="Frame" style="flex:1;min-width:120px">
  <span class="dim small">frame {Math.round(frame)} / {move?.frames ?? 0}</span>
  <label><input type="checkbox" bind:checked={through}> look through the camera</label>
  <label>Park <select bind:value={park}>{#each app.stadiums as s}<option value={s.id}>{s.name}</option>{/each}</select></label>
</div>
{#if move}
  <p class="small">{#if usedBy[n].length}Used in: {usedBy[n].join(', ')}.{:else}No scene uses this move.{/if} <span class="dim">Blue is where the camera goes, orange is what it looks at. The park is there for scale. In some scenes the game keeps the camera at this distance from a player, wherever that player stands.</span></p>
{/if}
<div class="view"><canvas bind:this={canvas}></canvas>{#if msg}<span class="dim small msg">{msg}</span>{/if}</div>
<p class="dim small">{VIEW_HELP}</p>

<style>
  .tools { display: flex; gap: 8px; align-items: center; flex-wrap: wrap; margin-bottom: 8px; }
  .tools select { max-width: 340px; }
  .view { position: relative; height: 60vh; min-height: 320px; }
  .msg { position: absolute; left: 10px; bottom: 8px; }
  canvas { position: absolute; inset: 0; width: 100%; height: 100%; display: block; outline: none; border: 1px solid var(--line); border-radius: 6px; background: #101216; }
</style>
