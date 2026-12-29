<script lang="ts" generics="T extends GridPicture">
  // Pictures of the menus, each with PNG, Replace… and Restore.
  import { urls } from './api'
  import { app } from './state.svelte'
  import type { GridPicture } from './parts'

  let { pictures, who, busy, onreplace, onrestore }: {
    pictures: T[]
    who: string                          // for the names of the files
    busy: boolean
    onreplace: (p: T, file: File) => void
    onrestore: (p: T) => void
  } = $props()

  function chosen(p: T, e: Event) {
    const el = e.target as HTMLInputElement
    const file = el.files?.[0]
    el.value = ''
    if (file) onreplace(p, file)
  }
</script>

<div class="pics">
  {#each pictures as p (p.entry + ':' + p.n)}
    <figure>
      <div class="checker"><img src={urls.tex(p.entry, p.n) + '&v=' + app.version} alt={p.label} width={p.width} height={p.height}></div>
      <figcaption>
        <span class="nm">{p.label} <span class="dim small">{p.width}×{p.height}</span>{#if p.changed}{' '}<span class="ok small">replaced</span>{/if}</span>
        <a class="small" href={urls.tex(p.entry, p.n)} download={`${who} - ${p.label}.png`}>PNG</a>
        {#if app.canEdit}
          <label class="btn">Replace… <input type="file" accept="image/png,.png" hidden disabled={busy} onchange={e => chosen(p, e)}></label>
          {#if p.changed}<button class="danger" disabled={busy} onclick={() => onrestore(p)}>Restore</button>{/if}
        {/if}
        {#if p.help}<span class="help dim small">{p.help}</span>{/if}
      </figcaption>
    </figure>
  {/each}
</div>

<style>
  .pics { display: grid; grid-template-columns: repeat(auto-fill, minmax(250px, 1fr)); gap: 14px; }
  figure { margin: 0; min-width: 0; display: flex; flex-direction: column; justify-content: space-between; gap: 6px; }
  img { display: block; max-width: 100%; height: auto; }
  .checker { align-self: flex-start; max-width: 100%; }
  figcaption { display: flex; align-items: center; gap: 4px 8px; flex-wrap: wrap; font-size: 13px; }
  .nm { flex: 1; min-width: 110px; }
  .help { flex-basis: 100%; }
</style>
