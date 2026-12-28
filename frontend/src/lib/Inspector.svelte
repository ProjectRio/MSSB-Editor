<script lang="ts">
  // The settings of the selected part: a label on the left, the control on the right.
  import type { Snippet } from 'svelte'
  import type { Row } from './parts'

  type NumRow = Extract<Row, { kind: 'number' }>

  let { title, help, rows, lead, children }: {
    title: string
    help?: string
    rows: Row[]
    lead?: Snippet       // above the rows
    children?: Snippet
  } = $props()

  // Text typed in a number box, by row. The key holds the title, so text from
  // another selection can't reach this one.
  let drafts = $state<Record<string, string>>({})
  let bad = $state<Record<string, boolean>>({})
  $effect(() => {
    void title
    drafts = {}
    bad = {}
  })

  const key = (r: NumRow) => `${title}\n${r.id}`
  // rounded to 3 decimals, no trailing zeros
  const fmt = (v: number) => (Number.isFinite(v) ? String(Math.round(v * 1000) / 1000) : '')
  const hexOf = (v: number) => '#' + v.toString(16).padStart(6, '0')
  const clamp = (r: NumRow, v: number) => Math.min(r.max ?? Infinity, Math.max(r.min ?? -Infinity, v))

  function typed(r: NumRow, text: string) {
    drafts[key(r)] = text
    bad[key(r)] = false
  }

  // Enter and Tab-away both come here. Blur also reverts a bad value.
  function commit(r: NumRow, leaving: boolean) {
    const k = key(r)
    if (!(k in drafts)) return
    const t = drafts[k].trim()
    const n = t === '' ? NaN : Number(t)
    const inRange = Number.isFinite(n) && n >= (r.min ?? -Infinity) && n <= (r.max ?? Infinity)
    if (inRange) {
      delete drafts[k]
      delete bad[k]
      if (n !== r.value) r.set(n)
    } else if (leaving) {
      delete drafts[k]
      delete bad[k]
    } else {
      bad[k] = true
    }
  }

  function arrows(e: KeyboardEvent, r: NumRow) {
    if (e.key !== 'ArrowUp' && e.key !== 'ArrowDown') return
    e.preventDefault()
    // Shift is x10, Alt is x0.1; the rounding keeps 0.1 steps exact
    const mult = e.shiftKey ? 10 : e.altKey ? 0.1 : 1
    const dir = e.key === 'ArrowUp' ? 1 : -1
    const next = clamp(r, Number((r.value + dir * (r.step ?? 1) * mult).toPrecision(12)))
    delete drafts[key(r)]
    delete bad[key(r)]
    if (next !== r.value) r.set(next)
  }
</script>

<div class="insp">
  <div class="top">
    <b>{title}</b>
    {#if help}<p class="help dim small">{help}</p>{/if}
  </div>

  {#if lead}{@render lead()}{/if}
  <div class="rows">
  {#each rows as r (`${title}\n${r.id}`)}
    {#if r.kind === 'head'}
      <div class="head">
        <b>{#if r.colour}<i style="background:{r.colour}"></i>{/if}{r.label}</b>
        {#if r.note}<p class="help dim small">{r.note}</p>{/if}
        {#if r.warn}<p class="help warn small" role="status">{r.warn}</p>{/if}
        {#if r.code}<p class="help dim small"><span class="badge">Code mod</span> {r.code}</p>{/if}
      </div>
    {:else}
    <div class="field">
      <span class="lab" class:dim={r.kind === 'text'}>{r.label}</span>

      {#if r.kind === 'number'}
        <span class="ctl">
          <input
            type="text"
            inputmode="decimal"
            class="num"
            class:bad={bad[key(r)]}
            aria-label={r.label}
            aria-invalid={bad[key(r)] ? 'true' : undefined}
            disabled={!r.can.ok}
            title={r.can.ok ? (r.min !== undefined && r.max !== undefined ? `${r.min} to ${r.max}` : undefined) : (r.can.why ?? undefined)}
            value={key(r) in drafts ? drafts[key(r)] : fmt(r.value)}
            oninput={(e) => typed(r, e.currentTarget.value)}
            onkeydown={(e) => {
              // on Tab too: the change can bring up Save, which is where Tab then goes
              if (e.key === 'Enter' || e.key === 'Tab') { commit(r, false); return }
              arrows(e, r)
            }}
            onchange={() => commit(r, false)}
            onblur={() => commit(r, true)}
          />
          {#if r.unit}<span class="dim unit">{r.unit}</span>{/if}
        </span>
      {:else if r.kind === 'choice'}
        <select
          class="sel"
          aria-label={r.label}
          disabled={!r.can.ok}
          title={r.can.ok ? undefined : (r.can.why ?? undefined)}
          value={String(r.value)}
          onchange={(e) => r.set(Number(e.currentTarget.value))}
        >
          {#each r.options as [v, name] (v)}
            <option value={String(v)}>{name}</option>
          {/each}
        </select>
      {:else if r.kind === 'colour'}
        <input
          type="color"
          class="col"
          aria-label={r.label}
          disabled={!r.can.ok}
          title={r.can.ok ? hexOf(r.value) : (r.can.why ?? undefined)}
          value={hexOf(r.value)}
          onchange={(e) => r.set(parseInt(e.currentTarget.value.slice(1), 16))}
        >
      {:else}
        <span class="txt">{r.value}</span>
      {/if}
    </div>
    {/if}
  {/each}
  </div>

  {#if children}{@render children()}{/if}
</div>

<style>
  .insp { display: flex; flex-direction: column; gap: 6px; font-size: 13px; min-width: 0; }
  .top { margin-bottom: 4px; }
  .top b { font-size: 14px; overflow-wrap: anywhere; }
  .help { margin: 2px 0 0; }
  /* one column at the side, more when it lies below the park */
  .rows { display: grid; grid-template-columns: repeat(auto-fill, minmax(205px, 1fr)); gap: 6px 24px; }
  .head { grid-column: 1 / -1; margin-top: 6px; padding-top: 8px; border-top: 1px solid var(--line); }
  .head i { display: inline-block; width: 10px; height: 10px; border-radius: 2px; margin-right: 6px; }
  .field { display: flex; align-items: center; justify-content: space-between; gap: 8px; min-height: 26px; min-width: 0; }
  .lab { flex: 1; min-width: 0; overflow-wrap: anywhere; line-height: 1.25; }
  .ctl { display: flex; align-items: center; gap: 4px; flex-shrink: 0; }
  .num { width: 70px; padding: 3px 6px; font-size: 13px; text-align: right; }
  .num.bad { border-color: var(--warn); }
  .unit { font-size: 12px; }
  .sel { max-width: 120px; padding: 3px 6px; font-size: 13px; flex-shrink: 0; }
  .col { width: 70px; height: 26px; padding: 2px; flex-shrink: 0; }
  .txt { max-width: 55%; text-align: right; overflow-wrap: anywhere; flex-shrink: 0; }
  .num:disabled, .sel:disabled, .col:disabled { opacity: .5; }
</style>
