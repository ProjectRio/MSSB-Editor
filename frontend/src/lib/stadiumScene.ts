import * as THREE from 'three'
import { urls, type PropSpot } from './api'

export interface ParkView { id: number; night: boolean }

type Surface = THREE.MeshLambertMaterial | THREE.MeshBasicMaterial

function additive(mat: Surface) {
  mat.blending = THREE.AdditiveBlending
  mat.transparent = true
  mat.depthWrite = false
  mat.forceSinglePass = true
}

// Keep the overlay and environment stages installed by dress().
function sample(mat: Surface, key: string, code: string) {
  const previous = mat.onBeforeCompile
  mat.defines = { ...mat.defines, [key]: 1 }
  mat.onBeforeCompile = (shader, renderer) => {
    previous.call(mat, shader, renderer)
    shader.fragmentShader = shader.fragmentShader.replace('#include <map_fragment>', code)
  }
}

/** Actor effects for assembled stadiums only. A missing section means the field itself.
 * Water tints and glow strengths approximate colour registers absent from the model. */
export function stadiumLook(root: THREE.Object3D, park: ParkView, section?: number, panel?: PropSpot['panel'], map?: THREE.Texture) {
  root.traverse(o => {
    if (!(o instanceof THREE.Mesh) || !o.userData.mats) return
    const tex = Number(/^tex(\d+)/.exec(o.material.name)?.[1])
    if (panel && tex === 3 && o.material.transparent) o.visible = false // marker appears only after a hit
    for (const mat of Object.values(o.userData.mats) as Surface[]) {
      if (mat.map) mat.map.anisotropy = 2
      if (panel && tex === 4) {
        mat.color.setHex(panel.color)
        if (map) mat.map = map
      }
      switch (park.id) {
        case 0: // Mario Stadium
          if (section === 16) {
            if (!park.night) o.visible = false
            else mat.opacity *= 0.16
          }
          if (section === 2) {
            additive(mat)
            mat.opacity *= park.night ? 0.32 : 0.56
          }
          if (section === undefined && tex === (park.night ? 91 : 118)) additive(mat)
          break
        case 3: // Filter the fine corrugation on the cardboard edges.
          if (section === undefined && (tex === 36 || tex === 37) && mat.map) {
            mat.map.anisotropy = 1
            sample(mat, 'PAPER_EDGE', 'diffuseColor *= texture2D(map,vMapUv,1.65);')
          }
          break
        case 4: // The fountain stores intensity in the red channel.
          if (section === 15 && mat.map) sample(mat, 'FOUNTAIN', 'diffuseColor.rgb *= vec3(.05,.34,.54) * (.55 + 20. * texture2D(map,vMapUv).r);')
          break
        case 5:
          if (section !== 15 && section !== 17) break
          if (tex === 1) {
            mat.color.set('#81c9e2')
            additive(mat)
            mat.opacity = 0.42
            o.renderOrder = 100002
          } else if (o.name.includes('river')) {
            mat.color.set('#40aaca')
            o.renderOrder = 100001
          }
          break
        case 6:
          if (mat.blending === THREE.AdditiveBlending) mat.opacity *= 0.25
          break
      }
    }
  })
}

/** One texture per face type, shared between the two mystery panels. */
export function panelMap(maps: Map<number, THREE.Texture>, file: number, index?: number | null) {
  if (index == null) return
  const cached = maps.get(index)
  if (cached) return cached
  const map = new THREE.TextureLoader().load(urls.tex(file, index))
  map.flipY = false
  map.colorSpace = THREE.SRGBColorSpace
  map.anisotropy = 2
  maps.set(index, map)
  return map
}

// At rest the bases are empty. The seven wall indicators turn on with the letters.
export function showLamp(id: number | null, section: number, wallFrame: number) {
  return id !== 6 || (section !== 64 && (section !== 62 || wallFrame !== 0))
}

// Start the sign facing the field and the searchlights partway through their sweep.
export function startFrame(id?: number, section?: number) {
  if (id !== 6) return 0
  return section === 69 ? 248 : section === 66 ? 20 : 0
}
