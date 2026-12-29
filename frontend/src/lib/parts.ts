import type { Can, StadiumFile } from './api'

const MODES = ['match', 'minigame', 'practice']   // the order of a park's three places in the game's table
/** "match", or "match and practice" for a file that the game loads for both. */
export function modesOf(files: StadiumFile[]): string {
  const all = MODES.filter((_, i) => files.some(f => f.slots?.some(s => s % 3 === i)))
  return all.length > 1 ? `${all.slice(0, -1).join(', ')} and ${all.at(-1)}` : all[0] ?? ''
}
/** What a park's file is called on its page. */
export function fileName(f: StadiumFile, all: StadiumFile[]): string {
  const name = modesOf([f])
  return all.length === 1 ? 'All modes' : name ? name[0].toUpperCase() + name.slice(1) : `File ${all.indexOf(f) + 1}`
}

export interface Action { id: string; label: string; can: Can; run: () => void; danger?: boolean; title?: string }
export interface ListItem { id: string; name: string; note?: string; tag?: string; mark?: 'new' | 'edited'; changed?: boolean }   // tag: at the end of the line; changed: not as on the disc
export interface ListGroup { closed?: boolean /* until it is opened, or something in it is selected */; id: string; name: string; items: ListItem[]; count?: string; shown?: boolean; changed?: boolean }   // count e.g. "6 of 10"; shown: undefined = no eye button
export type Row =
  | { kind: 'number'; id: string; label: string; value: number; unit?: string; step?: number; min?: number; max?: number; can: Can; set: (v: number) => void }
  | { kind: 'choice'; id: string; label: string; value: number; options: [number, string][]; can: Can; set: (v: number) => void }
  | { kind: 'colour'; id: string; label: string; value: number; can: Can; set: (v: number) => void }   // red, green and blue in one number
  | { kind: 'text'; id: string; label: string; value: string }
  | { kind: 'head'; id: string; label: string; colour?: string; note?: string; warn?: string; code?: string }   // starts a group; code: what of it only a code mod changes

// A picture of the menus, as PictureGrid shows it.
export interface GridPicture { entry: number; n: number; label: string; width: number; height: number; changed: boolean; help?: string }
