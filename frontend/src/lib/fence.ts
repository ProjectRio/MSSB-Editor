// Where a fence goes when it is moved or raised, for the preview in the park. The game's files are
// changed by the same function on the Rust side (bend.rs, whose comments say why it is like this).
// Here z points from center field to home, and y up.
import type { Fence, FenceMove } from './api'

export type Bend = (x: number, y: number, z: number) => [number, number, number] | null

const FRONT = 0.7, KEEP = 3, BEHIND = 60, LIFTED = 3, LIFT_FRONT = 3, LIFT_BEHIND = 8, FOOT = 0.9
const TURN = Math.PI * 2
const whole = (v: number, over: number) => ((v % over) + over) % over
const share = (v: number) => Math.min(1, Math.max(0, v))

/** The direction of a place from home: 0 is center field, and right field is positive. */
export const direction = (x: number, z: number) => Math.atan2(x, -z)

/** How far the line between two corners is from home in a direction. */
function line(a: number, ra: number, b: number, rb: number, angle: number): number {
  const below = ra * Math.sin(angle - a) + rb * Math.sin(b - angle)
  return Math.abs(below) < 1e-9 ? ra : ra * rb * Math.sin(b - a) / below
}

/** How each corner moves with the points on its two sides. */
const spread = (f: Fence, by: FenceMove[]): FenceMove[] => f.corners.map(({ mix: [a, b, t] }) =>
  ({ out: by[a].out + (by[b].out - by[a].out) * t, lift: by[a].lift + (by[b].lift - by[a].lift) * t }))

function between(f: Fence, angle: number): [number, number, number] {
  const n = f.corners.length
  let after = f.corners.findIndex(c => c.angle > angle)
  if (after < 0) after = n
  const i = (after + n - 1) % n, j = after % n
  const wide = whole(f.corners[j].angle - f.corners[i].angle, TURN)
  return [i, j, wide > 1e-9 ? whole(angle - f.corners[i].angle, TURN) / wide : 0]
}

/** How far from home the fence is in a direction, and how high, when its points moved so. */
export function fenceAt(f: Fence, by: FenceMove[]): (angle: number) => { far: number; top: number } {
  const m = spread(f, by), c = f.corners
  return angle => {
    const [i, j, t] = between(f, angle)
    const top = (k: number) => c[k].top + m[k].lift
    return { far: line(c[i].angle, c[i].far + m[i].out, c[j].angle, c[j].far + m[j].out, angle), top: top(i) + (top(j) - top(i)) * t }
  }
}

/** How far from home the fence is that the game has in this place, when another one is there. */
export function slotFence(f: Fence): ((angle: number) => number) | null {
  const c = f.slot
  if (!c?.length) return null
  return angle => {
    const after = c.findIndex(k => k[0] > angle), j = after < 0 ? 0 : after, i = (j + c.length - 1) % c.length
    return line(c[i][0], c[i][1], c[j][0], c[j][1], angle)
  }
}

/** Where the points of a park go whose fence stands at `from` and is to stand at `to`. Nowhere
 *  when the park is still the one with another fence, just before its copy or original is read. */
export function bend(f: Fence, from: FenceMove[], to: FenceMove[]): Bend | null {
  if (from.length !== to.length || from.every((m, i) => m.out === to[i].out && m.lift === to[i].lift)) return null
  const a = spread(f, from), b = spread(f, to)
  const c = f.corners.map((k, i) => ({ angle: k.angle, far: k.far + a[i].out, top: k.top + a[i].lift, out: b[i].out - a[i].out, lift: b[i].lift - a[i].lift }))
  return (x, y, z) => {
    const far = Math.hypot(x, z), angle = direction(x, z)
    const [i, j, t] = between(f, angle), p = c[i], q = c[j]
    if (far < 1e-6 || !(p.out || p.lift || q.out || q.lift)) return null
    const was = line(p.angle, p.far, q.angle, q.far, angle)
    const now = line(p.angle, p.far + p.out, q.angle, q.far + q.out, angle)
    const out = now - was, past = far - was
    const start = Math.min(FRONT * was, 0.8 * now)
    const along = past <= 0 ? share((far - start) / (was - start)) : share(1 - (past - KEEP) / Math.max(BEHIND, 2 * Math.abs(out)))
    const top = p.top + (q.top - p.top) * t - 0.05, foot = Math.min(FOOT, top / 2)
    const raised = share(1 - (Math.abs(past) - LIFTED) / (past <= 0 ? LIFT_FRONT : LIFT_BEHIND))
    const up = (p.lift + (q.lift - p.lift) * t) * share((y - foot) / (top - foot)) * raised
    const k = (far + along * out) / far
    return [x * k, y + up, z * k]
  }
}
