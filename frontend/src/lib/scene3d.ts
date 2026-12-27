import * as THREE from 'three'
import type { OrbitControls } from 'three/examples/jsm/controls/OrbitControls.js'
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

// scratch vectors for the fly camera, reused every frame
const FWD = new THREE.Vector3(), RIGHT = new THREE.Vector3(), MOVE = new THREE.Vector3()
const AIM = new THREE.Spherical()
const LOOK: Record<string, string> = { arrowleft: 'left', arrowright: 'right', arrowup: 'up', arrowdown: 'down' }

/** Keyboard fly camera. Call update(dt) once a frame. */
export class FlyCamera {
  /** keys down: w a s d q e, shift, and left right up down (the arrow keys) */
  readonly held = new Set<string>()
  private camera: THREE.PerspectiveCamera
  private controls: OrbitControls
  private radius: () => number

  constructor(canvas: HTMLCanvasElement, camera: THREE.PerspectiveCamera, controls: OrbitControls, radius: () => number) {
    this.camera = camera
    this.controls = controls
    this.radius = radius
    // WASD flies the camera and its pivot together, so you can go past the point
    // orbiting alone can reach - inside the stands, under the roof, up to a sign
    canvas.tabIndex = 0
    canvas.addEventListener('pointerdown', () => canvas.focus())
    canvas.addEventListener('keydown', e => this.key(e, true))
    canvas.addEventListener('keyup', e => this.key(e, false))
    canvas.addEventListener('blur', () => this.held.clear())
  }

  /** Moves the camera and its pivot by the keys held this frame. */
  update(dt: number) {
    if (!this.held.size) return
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
    // speed follows how close in you already are, so it suits a hand and a park
    // alike, capped at the scene's own size so flying past it does not run away
    const gap = this.camera.position.distanceTo(this.controls.target)
    const r = this.radius()
    const reach = Math.min(Math.max(gap, r * 0.002), r)
    MOVE.normalize().multiplyScalar(reach * dt * 0.8 * (this.held.has('shift') ? 4 : 1))
    this.camera.position.add(MOVE)
    this.controls.target.add(MOVE)
  }

  private key(e: KeyboardEvent, down: boolean) {
    const k = e.key.toLowerCase()
    if (!'wasdqe'.includes(k) && k !== 'shift' && !(k in LOOK)) return
    if (down) this.held.add(k in LOOK ? LOOK[k] : k); else this.held.delete(k in LOOK ? LOOK[k] : k)
    e.preventDefault()
  }

  // The arrow keys turn the camera on the spot: dragging orbits around the pivot,
  // which is unusable once you are inside the scene and the pivot is behind you.
  private look(dt: number) {
    const yaw = (this.held.has('left') ? 1 : 0) - (this.held.has('right') ? 1 : 0)
    const pitch = (this.held.has('up') ? 1 : 0) - (this.held.has('down') ? 1 : 0)
    if (!yaw && !pitch) return
    const step = dt * 1.6 * (this.held.has('shift') ? 2 : 1)
    // keep the pivot the same distance ahead, and swing it around the camera
    AIM.setFromVector3(MOVE.copy(this.controls.target).sub(this.camera.position))
    AIM.theta += yaw * step
    AIM.phi = Math.min(Math.PI - 0.01, Math.max(0.01, AIM.phi - pitch * step))
    this.controls.target.copy(this.camera.position).add(MOVE.setFromSpherical(AIM))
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
export function nearPlane(camera: THREE.PerspectiveCamera, controls: OrbitControls, radius: number) {
  const near = Math.max(camera.position.distanceTo(controls.target) / 250, radius * 1e-6)
  if (Math.abs(near - camera.near) > camera.near * 0.2) { camera.near = near; camera.updateProjectionMatrix() }
}
