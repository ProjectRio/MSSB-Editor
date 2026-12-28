import * as THREE from 'three'
import { OrbitControls } from 'three/examples/jsm/controls/OrbitControls.js'
import { freeMaterial, inFileOrder, layOver } from './layers'

/** The /collision JSON: each triangle as three xyz corners, a surface tag per triangle, and the tag names. */
export interface CollisionJson { triangles: number[][][]; tags: number[]; names: Record<string, string> }
/** How many triangles carry one surface tag, and its colour as CSS. */
export interface TagLegend { tag: number; n: number; css: string }

/** Material fixes the game's scenes need; returns the triangle count. */
export function dress(root: THREE.Object3D, order = 0, { lit, wire }: { lit: boolean; wire: boolean }): number {
  let tris = 0
  root.traverse(o => {
    const m = o as THREE.Mesh
    if (!m.isMesh) return
    tris += m.geometry.index ? m.geometry.index.count / 3 : 0
    // two materials per mesh: unlit shows the game's own shading (textures and
    // vertex colours) as is; lit adds a soft ambient and a headlight on the
    // camera so surface detail reads without any side going chalky
    const std = m.material as THREE.MeshStandardMaterial
    const common = { map: std.map, color: std.color, vertexColors: std.vertexColors, transparent: std.transparent,
                     opacity: std.opacity, alphaTest: std.alphaTest, alphaMap: std.alphaMap, name: std.name }
    const mats = { lit: new THREE.MeshLambertMaterial(common), unlit: new THREE.MeshBasicMaterial(common) }
    m.userData.mats = mats
    m.material = lit ? mats.lit : mats.unlit
    if (isGlare(m)) m.visible = false   // the sun-glare billboard is a screen effect, not scenery
    m.frustumCulled = false
    for (const mat of [mats.lit, mats.unlit]) {
      mat.userData = std.userData
      layOver(mat)
      mat.side = isSky(m) ? THREE.FrontSide : THREE.DoubleSide
      mat.wireframe = wire
      if (std.userData?.blend === 'add') {
        // paint on a black ground: the console added it to what was underneath
        mat.blending = THREE.AdditiveBlending
        mat.transparent = true
        mat.depthWrite = false
        if (std.userData?.dim) mat.opacity = std.userData.dim as number
      }
    }
    inFileOrder(m, [mats.lit, mats.unlit], ++order)
  })
  return tris
}

// a stadium's sky dome faces inward: draw only that side, so the orbit camera looks through it
export const isSky = (m: THREE.Object3D) => /sky|cloud|enkei/i.test(m.name) || /sky|cloud/i.test(m.parent?.name ?? '')
export const isGlare = (m: THREE.Object3D) => /glare/.test(m.name) || /glare/.test(m.parent?.name ?? '')

// fixed colours for the game's surface types (BALL_COLLISION_TYPE); foul territory is the paler shade
export const SURFACE_HUES: Record<number, number> = { 1: 120, 2: 30, 3: 0, 4: 60, 5: 15, 6: 40, 7: 280, 8: 260, 9: 90, 10: 200, 11: 320 }

// one colour per surface tag: the low 7 bits pick a hue, the high bit lightens it
export function tagColour(t: number): THREE.Color {
  const hue = SURFACE_HUES[t & 0x7f] ?? ((t & 0x7f) * 47) % 360
  return new THREE.Color().setHSL(hue / 360, 0.8, t & 0x80 ? 0.75 : 0.45)
}

/** The collision mesh (translucent panels coloured by surface tag, with their edges) and its legend. */
export function collisionMesh(j: CollisionJson): { group: THREE.Group; legend: TagLegend[] } {
  const g = new THREE.Group(); g.name = 'collision'
  const flat = new Float32Array(j.triangles.length * 9)
  const cols = new Float32Array(j.triangles.length * 9)
  const seen = new Map<number, number>()
  j.triangles.forEach((t, i) => t.forEach((p, k) => {
    flat.set(p, i * 9 + k * 3)
    const c = tagColour(j.tags[i]); cols.set([c.r, c.g, c.b], i * 9 + k * 3)
    seen.set(j.tags[i], (seen.get(j.tags[i]) ?? 0) + 1)
  }))
  const geo = new THREE.BufferGeometry(); geo.setAttribute('position', new THREE.BufferAttribute(flat, 3)); geo.setAttribute('color', new THREE.BufferAttribute(cols, 3))
  g.add(new THREE.Mesh(geo, new THREE.MeshBasicMaterial({ vertexColors: true, transparent: true, opacity: 0.35, side: THREE.DoubleSide, depthWrite: false })))
  g.add(new THREE.LineSegments(new THREE.WireframeGeometry(geo), new THREE.LineBasicMaterial({ color: 0xffffff, transparent: true, opacity: 0.25 })))
  for (const o of g.children) o.renderOrder = 2e5   // over the stadium and its props
  const legend = [...seen.entries()].sort((a, b) => a[0] - b[0]).map(([t, n]) => ({ tag: t, n, css: '#' + tagColour(t).getHexString() }))
  return { group: g, legend }
}

// scratch values for the camera, reused every frame
const FWD = new THREE.Vector3(), RIGHT = new THREE.Vector3(), MOVE = new THREE.Vector3(), ALONG = new THREE.Vector3()
const AIM = new THREE.Spherical()
const POINT = new THREE.Vector2(), MIDDLE = new THREE.Vector2()
const RAY = new THREE.Raycaster()
const LOOK: Record<string, string> = { arrowleft: 'left', arrowright: 'right', arrowup: 'up', arrowdown: 'down' }
const clamp = (v: number, least: number, most: number) => Math.min(most, Math.max(least, v))
const inSight = (o: THREE.Object3D | null): boolean => !o || (o.visible && inSight(o.parent))

/** What the mouse and the keys do in a view, for the line under it. */
export const VIEW_HELP = 'Drag to turn, scroll to move towards the pointer, hold the wheel or the right button to shift the view, Shift + scroll to zoom. Keys: W, A, S, D, and Q and E for down and up.'

/** What a wheel event asks for, in notches of a mouse wheel: under 0 is forward. A trackpad sends
 *  small parts of one. With Shift, some systems send the wheel as sideways. */
export function notches(e: WheelEvent): number {
  const d = e.shiftKey && Math.abs(e.deltaX) > Math.abs(e.deltaY) ? e.deltaX : e.deltaY
  // a pinch comes as a wheel with Ctrl, in much smaller numbers
  const n = d * (e.deltaMode === 1 ? 33 : e.deltaMode === 2 ? 300 : 1) / (e.ctrlKey && Math.abs(d) < 50 ? 12 : 100)
  return clamp(n, -4, 4)
}

/** The camera of every 3D view: dragging turns it around its pivot, the wheel moves it, and the
 *  keys fly it. Call update(dt) once a frame. */
export class ViewCamera {
  readonly controls: OrbitControls
  /** keys down: w a s d q e, shift, and left right up down (the arrow keys) */
  private held = new Set<string>()
  private canvas: HTMLCanvasElement
  private camera: THREE.PerspectiveCamera
  private radius: () => number
  private solid: () => (THREE.Object3D | null)[]
  private onzoom: (zoom: number) => void
  private gap = 0          // how far ahead the pivot was before the view was shifted
  private ahead = { at: -1, far: 0 }

  /** `radius` is the size of the scene, `solid` what the camera can come close to, and `onzoom`
   *  hears how much the lens enlarges. */
  constructor(canvas: HTMLCanvasElement, camera: THREE.PerspectiveCamera, radius: () => number, solid: () => (THREE.Object3D | null)[], onzoom: (zoom: number) => void) {
    this.canvas = canvas
    this.camera = camera
    this.radius = radius
    this.solid = solid
    this.onzoom = onzoom
    canvas.tabIndex = 0
    // ahead of the orbit controls, which would move to the pivot and stop there
    canvas.addEventListener('wheel', e => this.wheel(e), { capture: true, passive: false })
    canvas.addEventListener('pointerdown', e => this.press(e), { capture: true })
    canvas.addEventListener('mousedown', e => { if (e.button === 1) e.preventDefault() })   // no scrolling by the wheel button
    for (const end of ['pointerup', 'pointercancel']) canvas.addEventListener(end, () => this.release())
    canvas.addEventListener('keydown', e => this.key(e, true))
    canvas.addEventListener('keyup', e => this.key(e, false))
    canvas.addEventListener('blur', () => this.held.clear())
    this.controls = new OrbitControls(camera, canvas)
    this.controls.mouseButtons.MIDDLE = THREE.MOUSE.PAN
  }

  /** Puts the camera somewhere, without enlargement. */
  place(at: THREE.Vector3, target: THREE.Vector3) {
    this.camera.position.copy(at)
    this.controls.target.copy(target)
    this.zoom(1)
    this.controls.update()
  }

  /** Enlarges the picture without moving, like a lens. */
  zoom(to: number) {
    this.camera.zoom = clamp(to, 1, 12)
    this.camera.updateProjectionMatrix()
    this.controls.rotateSpeed = this.controls.panSpeed = 1 / this.camera.zoom
    this.onzoom(this.camera.zoom)
  }

  /** Moves the camera and its pivot by the keys held this frame. */
  update(dt: number) {
    if (this.held.size) this.fly(dt)
    nearPlane(this.camera, this.controls, this.radius())
    this.controls.update()
  }

  private wheel(e: WheelEvent) {
    e.preventDefault()
    e.stopImmediatePropagation()
    const n = notches(e)
    if (!n || !this.controls.enabled) return
    if (e.shiftKey || e.ctrlKey) { this.zoom(this.camera.zoom * 0.85 ** n); return }
    const r = this.radius()
    const reach = this.far(this.pointer(e)) ?? this.pivot()
    ALONG.copy(RAY.ray.direction)
    // a part of the way to what is under the pointer, and never so little that a wall stops it
    const step = clamp(reach, 0, r) * (1 - 0.85 ** -n)
    this.go(ALONG.multiplyScalar(n < 0 ? Math.max(step, -n * r * 0.004) : Math.min(step, -n * r * 0.004)))
  }

  /** Moves the camera. The pivot stays where it is until the camera comes to it, and is then kept
   *  a little ahead: near things turn around themselves, and among them the camera turns on the spot. */
  private go(by: THREE.Vector3) {
    this.camera.getWorldDirection(FWD)
    const gap = this.pivot() - by.dot(FWD)
    if (gap > this.controls.maxDistance) return
    this.camera.position.add(by)
    this.setPivot(Math.max(gap, this.radius() * 0.02))
  }

  private pivot = () => this.camera.position.distanceTo(this.controls.target)
  private setPivot(gap: number) {
    this.camera.getWorldDirection(FWD)
    this.controls.target.copy(this.camera.position).addScaledVector(FWD, gap)
  }

  private press(e: PointerEvent) {
    this.canvas.focus()
    if (e.pointerType !== 'mouse' || !this.controls.enabled) return
    this.release()
    if (e.button === 0 && !e.shiftKey && !e.ctrlKey && !e.metaKey) {
      // around what is in the middle of the view, when that is nearer than the pivot
      const near = this.far(MIDDLE)
      if (near !== null && near < Math.max(this.pivot(), this.radius() * 0.05)) this.setPivot(Math.max(near, this.radius() * 0.002))
    } else {
      // so that what is under the pointer stays under it
      const far = this.far(this.pointer(e))
      if (far !== null) { this.gap = this.pivot(); this.setPivot(far * RAY.ray.direction.dot(this.camera.getWorldDirection(FWD))) }
    }
  }
  private release() {
    if (this.gap) this.setPivot(this.gap)
    this.gap = 0
  }

  private pointer(e: MouseEvent) {
    const r = this.canvas.getBoundingClientRect()
    return POINT.set((e.clientX - r.left) / r.width * 2 - 1, 1 - (e.clientY - r.top) / r.height * 2)
  }
  /** How far away the thing at a point of the view is, or null for the sky. Leaves RAY aimed at it. */
  private far(at: THREE.Vector2): number | null {
    this.camera.updateMatrixWorld()
    RAY.setFromCamera(at, this.camera)
    const roots = this.solid().filter(o => o !== null)
    const hit = RAY.intersectObjects(roots, true).find(h => (h.object as THREE.Mesh).isMesh && !isSky(h.object) && !isGlare(h.object) && inSight(h.object))
    return hit?.distance ?? null
  }

  private fly(dt: number) {
    this.look(dt)
    MOVE.set(0, 0, 0)
    this.camera.getWorldDirection(FWD)
    RIGHT.crossVectors(FWD, this.camera.up).normalize()
    if (this.held.has('w')) MOVE.add(FWD)
    if (this.held.has('s')) MOVE.sub(FWD)
    if (this.held.has('d')) MOVE.add(RIGHT)
    if (this.held.has('a')) MOVE.sub(RIGHT)
    if (this.held.has('e')) MOVE.y += 1
    if (this.held.has('q')) MOVE.y -= 1
    if (!MOVE.lengthSq()) return
    // speed follows how close things are, so it suits a hand and a park alike
    const r = this.radius(), now = performance.now()
    if (now - this.ahead.at > 150) this.ahead = { at: now, far: this.far(MIDDLE) ?? this.pivot() }
    MOVE.normalize().multiplyScalar(clamp(this.ahead.far, r * 0.02, r) * dt * 0.8 * (this.held.has('shift') ? 4 : 1))
    this.camera.position.add(MOVE)
    this.controls.target.add(MOVE)
  }

  private key(e: KeyboardEvent, down: boolean) {
    const k = e.key.toLowerCase()
    if (e.ctrlKey || e.metaKey) { this.held.clear(); return }
    if (!'wasdqe'.includes(k) && k !== 'shift' && !(k in LOOK)) return
    if (down) this.held.add(k in LOOK ? LOOK[k] : k); else this.held.delete(k in LOOK ? LOOK[k] : k)
    e.preventDefault()
  }

  // the arrow keys turn the camera on the spot
  private look(dt: number) {
    const yaw = (this.held.has('left') ? 1 : 0) - (this.held.has('right') ? 1 : 0)
    const pitch = (this.held.has('up') ? 1 : 0) - (this.held.has('down') ? 1 : 0)
    if (!yaw && !pitch) return
    const step = dt * 1.6 * (this.held.has('shift') ? 2 : 1) / this.camera.zoom
    // keep the pivot the same distance ahead, and swing it around the camera
    AIM.setFromVector3(MOVE.copy(this.controls.target).sub(this.camera.position))
    AIM.theta += yaw * step
    AIM.phi = clamp(AIM.phi - pitch * step, 0.01, Math.PI - 0.01)
    this.controls.target.copy(this.camera.position).add(MOVE.setFromSpherical(AIM))
    this.camera.lookAt(this.controls.target)
  }
}

/** Frees a scene's geometry and materials, then its renderer and the GL context. */
export function disposeScene(scene: THREE.Scene, renderer: THREE.WebGLRenderer) {
  scene.traverse(o => {
    const m = o as THREE.Mesh
    m.geometry?.dispose()
    for (const mat of Object.values(m.userData?.mats ?? {}) as THREE.Material[]) freeMaterial(mat)
  })
  renderer.dispose()
  renderer.forceContextLoss()   // a webview keeps only so many of these open
}

// a stadium spans thousands of units, so a fixed near plane leaves the depth
// buffer too coarse to keep the field's painted layers apart: tie it to how
// far away the camera actually is
function nearPlane(camera: THREE.PerspectiveCamera, controls: OrbitControls, radius: number) {
  const near = Math.max(camera.position.distanceTo(controls.target) / 250, radius * 1e-6)
  if (Math.abs(near - camera.near) > camera.near * 0.2) { camera.near = near; camera.updateProjectionMatrix() }
}
