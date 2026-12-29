// Shows a pose track on a model: the shapes of its hands, its glove or its face.
import * as THREE from 'three'
import type { PoseTrack } from './api'

export type PoseOf = 'face' | 'hands'

const isPart = (m: THREE.Object3D) => /^[LR]_(hand|glove|bat)/.test(m.name) || /^[LR]_(hand|glove|bat)/.test(m.parent?.name ?? '')

/** The two shapes at a frame and how much of each, as the game mixes them. */
export function shapesAt(t: PoseTrack, frame: number): { a: number; b: number; from: number; to: number; grip: boolean } {
  const at = t.frames ? frame % t.frames : 0   // a track repeats at its own length
  let i = t.keys.length - 1
  while (i > 0 && t.keys[i].frame > at) i--
  const k = t.keys[i], n = t.keys[i + 1]
  const own = k.weight === undefined ? 1 : k.weight / 100
  if (!n || n.hold || n.frame <= k.frame) return { a: k.shape, b: k.shape, from: own, to: 0, grip: !!k.grip }
  const part = Math.min(1, Math.max(0, (at - k.frame) / (n.frame - k.frame)))
  return { a: k.shape, b: n.shape, from: own * (1 - part), to: (n.weight === undefined ? 1 : n.weight / 100) * part, grip: !!k.grip }
}

export function pose(root: THREE.Object3D, track: PoseTrack | null, frame: number, of: PoseOf, grips: boolean) {
  const s = track ? shapesAt(track, frame) : { a: 0, b: 0, from: 1, to: 0, grip: true }
  root.traverse(o => {
    const m = o as THREE.Mesh
    if (!m.isMesh || isPart(m) !== (of === 'hands')) return
    if (grips) m.visible = s.grip
    // shape 0 is the model as it is, which has no target of its own
    if (m.morphTargetInfluences && m.morphTargetDictionary) {
      m.morphTargetInfluences.fill(0)
      for (const [shape, much] of [[s.a, s.from], [s.b, s.to]] as const) {
        const n = m.morphTargetDictionary[`shape ${shape}`]
        if (n !== undefined) m.morphTargetInfluences[n] += much
      }
    }
    // where the eyes and the mouth are on the picture, by shape
    const own = m.geometry.getAttribute('uv') as THREE.BufferAttribute | undefined
    const shape = (n: number) => m.geometry.getAttribute(`_uv_shape${n}`) as THREE.BufferAttribute | undefined
    const [a, b] = [shape(s.a), shape(s.b)]
    if (!own || !a) return
    const sudden = !!(m.userData.uvSudden ?? m.geometry.userData.uvSudden)
    const key = `${s.a} ${s.b} ${s.from.toFixed(3)} ${s.to.toFixed(3)}`
    if (m.userData.posed === key) return
    m.userData.posed = key
    const to = b && !sudden ? s.to : 0, all = s.from + to || 1
    for (let i = 0; i < own.count; i++) {
      own.setXY(i, (a.getX(i) * s.from + (b?.getX(i) ?? 0) * to) / all, (a.getY(i) * s.from + (b?.getY(i) ?? 0) * to) / all)
    }
    own.needsUpdate = true
  })
}
