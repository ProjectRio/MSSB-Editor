// Where the user is, kept in the address (#/characters/3) so Back and Forward work.
import { mayGo, type Question } from './unsaved.svelte'
export type PageId = 'characters' | 'stadiums' | 'objects' | 'pictures' | 'music' | 'sounds' | 'text'
  | 'movies' | 'values' | 'files' | 'file' | 'changes' | 'settings'
export const PAGES: PageId[] = ['characters', 'stadiums', 'objects', 'pictures', 'music', 'sounds', 'text',
  'movies', 'values', 'files', 'file', 'changes', 'settings']

function parse(): { page: PageId; id: string; tab: string } {
  const [path, tab = ''] = location.hash.replace(/^#\/?/, '').split('?')
  const cut = path.indexOf('/')
  const page = (cut < 0 ? path : path.slice(0, cut)) as PageId
  let id = cut < 0 ? '' : path.slice(cut + 1)
  try { id = decodeURIComponent(id) } catch { /* a stray % typed by hand: use it as it is */ }
  return PAGES.includes(page) ? { page, id, tab } : { page: 'files', id: '', tab: '' }
}

class Router {
  page = $state<PageId>('files')
  id = $state('')    // what is open on the page: a character's number, a file's id, a table's key, a folder
  tab = $state('')   // the part of the page that is open
  // Which step of the history the page shows. Each step carries its number, so a change that
  // is held can be taken back by going as many steps the other way.
  private at = 0
  private undoing = false
  private seen = new Map<number, number>()   // how far down each step was, for Back and Forward
  constructor() {
    this.at = history.state?.step ?? 0
    history.replaceState({ step: this.at }, '')
    this.read()
    window.addEventListener('hashchange', () => this.moved())
  }
  /** The address changed: a link, Back, Forward or a typed address. Unsaved edits ask first. */
  private async moved() {
    if (this.undoing) { this.undoing = false; return }
    // a step without a number is a new one
    const fresh = history.state?.step === undefined
    const step: number = history.state?.step ?? this.at + 1
    history.replaceState({ step }, '')
    if (step === this.at) return
    const main = document.querySelector('main')
    if (await mayGo()) {
      this.seen.set(this.at, main?.scrollTop ?? 0)
      // the address can have changed again while the question was open
      this.at = history.state?.step ?? step
      this.read()
      if (main) scrollTo(main, fresh ? 0 : this.seen.get(this.at) ?? 0)
    } else if (history.state?.step === step) {
      this.undoing = true
      history.go(this.at - step)
    }
  }
  private read() { const r = parse(); this.page = r.page; this.id = r.id; this.tab = r.tab }
}

let looking = 0
/** Puts a page where it was. It can take a moment until it is long enough, and a person who scrolls comes first. */
function scrollTo(main: Element, top: number) {
  const mine = ++looking, until = performance.now() + 3000
  const stop = () => { looking++ }
  main.scrollTop = 0
  if (!top) return
  for (const e of ['wheel', 'pointerdown', 'keydown']) window.addEventListener(e, stop, { once: true, passive: true })
  const step = () => {
    if (mine !== looking) return
    main.scrollTop = top
    if (Math.abs(main.scrollTop - top) > 2 && performance.now() < until) requestAnimationFrame(step)
  }
  requestAnimationFrame(step)
}
export const router = new Router()

/** The address of a page, for a plain <a href>. */
export const to = (page: PageId, id: string | number = '', tab = '') =>
  '#/' + page + (id === '' ? '' : '/' + String(id).split('/').map(encodeURIComponent).join('/')) + (tab ? '?' + tab : '')
export const go = (page: PageId, id: string | number = '', tab = '') => { location.hash = to(page, id, tab) }
/** Changes the open part without adding a step to Back. False when the user stays, because edits would be lost. */
export async function setTab(tab: string): Promise<boolean> {
  if (tab !== router.tab && !(await mayGo(LEAVE_TAB))) return false
  history.replaceState(history.state, '', to(router.page, router.id, tab))
  router.tab = tab
  return true
}
const LEAVE_TAB: Question = { title: 'Leave this part?', save: 'Save', other: 'Throw away', discard: true }
