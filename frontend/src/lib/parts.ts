import type { Can } from './api'
export interface Action { id: string; label: string; can: Can; run: () => void; danger?: boolean; title?: string }
export interface ListItem { id: string; name: string; note?: string; mark?: 'new' | 'edited' }
export interface ListGroup { id: string; name: string; items: ListItem[]; count?: string; shown?: boolean; changed?: boolean }   // count e.g. "6 of 10"; shown: undefined = no eye button
export type Row =
  | { kind: 'number'; id: string; label: string; value: number; unit?: string; step?: number; min?: number; max?: number; can: Can; set: (v: number) => void }
  | { kind: 'choice'; id: string; label: string; value: number; options: [number, string][]; can: Can; set: (v: number) => void }
  | { kind: 'text'; id: string; label: string; value: string }
  | { kind: 'head'; id: string; label: string; colour?: string; note?: string; warn?: string; code?: string }   // starts a group; code: what of it only a code mod changes
