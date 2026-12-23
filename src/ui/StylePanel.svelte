<script lang="ts">
  import { onMount } from "svelte";
  import { api } from "../lib/api";
  import { MAX_SPEAKERS, recolorSpeaker, removeSpeaker, sourceOf, speakerName, updateLine, updateSpeaker, updateStyle } from "../lib/edit";
  import type { Session } from "../lib/session.svelte";
  import { nearestWeight, weightName } from "../lib/fonts";
  import type { Align, Font, Row, Style, TextStyle } from "../lib/types";

  let { session }: { session: Session } = $props();
  const index = $derived(session.doc.speakers.findIndex((s) => s.id === session.styleFor));
  const speaker = $derived(session.doc.speakers[index]);
  const style = $derived(speaker?.style ?? session.doc.style);
  const moved = $derived(session.doc.lines.filter((l) => l.pos && l.speaker === speaker?.id));
  let fonts = $state.raw<Font[]>([]);
  onMount(() => void api.listFonts().then((f) => (fonts = f)));

  const weightsOf = (t: TextStyle) => [...new Set([...(fonts.find((f) => f.name === t.font)?.weights ?? [400, 700]), t.weight])].sort((a, b) => a - b);
  const ALIGN: [Align, string][] = [["left", "Left"], ["center", "Centre"], ["right", "Right"]];
  const ROWS: [Row, string][] = [["top", "Top"], ["middle", "Middle"], ["bottom", "Bottom"]];
  let width = 4; // of the outline, when it is turned on again

  const set = (change: Partial<Style>) =>
    session.edit(updateStyle(session.doc, speaker?.id, change), `style:${speaker?.id}:${Object.keys(change)[0]}`);

  type Language = "target" | "source";
  const setText = (language: Language, change: Partial<TextStyle>) => {
    if (language === "target") return set(change);
    session.edit(updateStyle(session.doc, speaker?.id, { source: { ...sourceOf(style), ...change } }), `style:${speaker?.id}:source:${Object.keys(change)[0]}`);
  };

  /** Everything but the colours and the place, which tell speakers apart. */
  function copyToAll() {
    const looks = ({ font, size, weight, outlineWidth }: TextStyle) => ({ font, size, weight, outlineWidth });
    const same = (to: Style): Style => ({
      ...to, ...looks(style), align: style.align, bilingual: style.bilingual,
      source: style.source || to.source ? { ...sourceOf(to), ...looks(sourceOf(style)) } : undefined,
    });
    const { doc } = session;
    session.edit({ ...doc, style: same(doc.style), speakers: doc.speakers.map((s) => ({ ...s, style: same(s.style) })) });
  }

  function putBackLines() {
    session.edit(moved.reduce((doc, l) => updateLine(doc, l.id, { pos: undefined }), session.doc));
  }
</script>

{#snippet slider(label: string, value: number, min: number, max: number, step: number, onset: (v: number) => void)}
  <label class="stack">
    <span class="eyebrow">{label} <span class="mono">{value}</span></span>
    <input type="range" {min} {max} {step} {value} oninput={(e) => onset(Number(e.currentTarget.value))} />
  </label>
{/snippet}

{#snippet look(language: Language, t: TextStyle)}
  <div class="row">
    <label class="stack name">
      <span class="eyebrow">Font</span>
      <select class="field" value={t.font} onchange={(e) => {
        const font = e.currentTarget.value;
        setText(language, { font, weight: nearestWeight(fonts.find((f) => f.name === font)?.weights ?? [], t.weight) });
      }}>
        {#if !fonts.some((f) => f.name === t.font)}<option value={t.font}>{t.font}{fonts.length ? " (not installed)" : ""}</option>{/if}
        {#each fonts as f (f.name)}<option value={f.name}>{f.name}</option>{/each}
      </select>
    </label>
    <label class="stack weight">
      <span class="eyebrow">Weight</span>
      <select class="field" aria-label="Weight" value={t.weight} onchange={(e) => setText(language, { weight: Number(e.currentTarget.value) })}>
        {#each weightsOf(t) as n (n)}<option value={n}>{weightName(n)}</option>{/each}
      </select>
    </label>
  </div>
  <div class="row">
    <input type="color" aria-label="Text colour" title="Text colour" value={t.color} oninput={(e) => setText(language, { color: e.currentTarget.value })} />
    <div class="name">{@render slider("Size", t.size, 20, 160, 1, (size) => setText(language, { size }))}</div>
  </div>
  <label class="check"><input type="checkbox" checked={t.outlineWidth > 0} onchange={(e) => {
    if (!e.currentTarget.checked) width = t.outlineWidth;
    setText(language, { outlineWidth: e.currentTarget.checked ? width : 0 });
  }} />Outline</label>
  {#if t.outlineWidth > 0}
    <div class="row">
      <input type="color" aria-label="Outline colour" title="Outline colour" value={t.outlineColor} oninput={(e) => setText(language, { outlineColor: e.currentTarget.value })} />
      <div class="name">{@render slider("Width", t.outlineWidth, 0.5, 14, 0.5, (outlineWidth) => setText(language, { outlineWidth }))}</div>
    </div>
  {/if}
{/snippet}

<div class="panel">
  <div class="who" role="tablist" aria-label="Whose style">
    <button role="tab" aria-selected={!speaker} onclick={() => (session.styleFor = undefined)}>No speaker</button>
    {#each session.doc.speakers as s, i (s.id)}
      <button role="tab" aria-selected={s === speaker} style:--speaker={s.color} onclick={() => (session.styleFor = s.id)}>{i + 1} {speakerName(session.doc, i)}</button>
    {/each}
    {#if session.doc.speakers.length < MAX_SPEAKERS}
      <button class="add" onclick={() => (session.styleFor = session.addSpeaker())}>Add speaker</button>
    {/if}
  </div>
  <div class="panel-body">
    {#if speaker}
      <div class="row">
        <label class="stack name">
          <span class="eyebrow">Name</span>
          <input class="field" value={speaker.name} placeholder={speakerName(session.doc, index)} oninput={(e) => session.edit(updateSpeaker(session.doc, speaker.id, { name: e.currentTarget.value }), `name:${speaker.id}`)} />
        </label>
        <label class="stack"><span class="eyebrow">Track colour</span><input type="color" value={speaker.color} oninput={(e) => session.edit(recolorSpeaker(session.doc, speaker.id, e.currentTarget.value), `color:${speaker.id}`)} /></label>
      </div>
    {/if}
    <div class="languages">
      <section data-language="target">
        <h3>Chinese</h3>
        {@render look("target", style)}
      </section>
      <section data-language="source">
        <label class="check"><h3>Japanese</h3><input type="checkbox" aria-label="Show the Japanese" title="Show" checked={style.bilingual} onchange={(e) => set({ bilingual: e.currentTarget.checked })} /></label>
        {@render look("source", sourceOf(style))}
      </section>
    </div>
    <section>
      <h3>Position</h3>
      <div class="row">
        <div class="places" role="radiogroup" aria-label="Position">
          {#each ROWS as [row, rowName] (row)}
            {#each ALIGN as [align, name] (align)}
              <button
                role="radio" aria-checked={!style.pos && style.row === row && style.align === align} aria-label="{rowName} {name.toLowerCase()}" title="{rowName} {name.toLowerCase()}"
                onclick={() => set({ row, align, pos: undefined })}
              ></button>
            {/each}
          {/each}
        </div>
        <div class="align" role="radiogroup" aria-label="Alignment">
          {#each ALIGN as [id, name] (id)}
            <button class="btn" role="radio" aria-checked={style.align === id} aria-label={name} title={name} onclick={() => set({ align: id })}>
              <svg viewBox="0 0 16 12" width="16" height="12" aria-hidden="true">
                {#each [14, 8, 12] as length, i (i)}<rect y={i * 5} width={length} height="2" x={{ left: 1, center: (16 - length) / 2, right: 15 - length }[id]} />{/each}
              </svg>
            </button>
          {/each}
        </div>
        {#if !style.pos && style.row !== "middle"}
          <div class="name">{@render slider("Distance from edge", style.margin, 0, 500, 4, (margin) => set({ margin }))}</div>
        {/if}
      </div>
    </section>
    {#if moved.length}
      <div class="row"><span class="quiet">{moved.length} {moved.length === 1 ? "line has" : "lines have"} a place of {moved.length === 1 ? "its" : "their"} own.</span><button class="btn" onclick={putBackLines}>Put back</button></div>
    {/if}
    {#if session.doc.speakers.length}
      <div class="row">
        <button class="btn" onclick={copyToAll}>Use this font and size for everyone</button>
        {#if speaker}<button class="btn" onclick={() => session.edit(removeSpeaker(session.doc, speaker.id))}>Remove speaker</button>{/if}
      </div>
    {/if}
  </div>
</div>

<style>
  .who { display: flex; flex-wrap: wrap; border-bottom: 1px solid var(--hair); }
  .who button { padding: 8px 12px; border: 0; border-top: 4px solid var(--speaker, var(--hair)); background: none; font-size: 12px; font-weight: 600; max-width: 160px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .who button:hover { background: var(--lilac-soft); }
  .who button[aria-selected="true"] { background: var(--aqua-soft); }
  .who .add { border-top-color: transparent; color: var(--ink-2); }
  .row { display: flex; gap: 24px; align-items: center; }
  .name { flex: 1; min-width: 0; }
  .weight { width: 110px; }
  section { display: grid; gap: 14px; padding-top: 14px; border-top: 1px solid var(--hair); }
  h3 { margin: 0; font-size: 14px; }
  .align { display: flex; }
  .align .btn { border-radius: 0; margin-right: -1px; }
  .align .btn[aria-checked="true"] { background: var(--lilac); }
  svg { fill: currentColor; }
  section { align-content: start; min-width: 0; }
  .languages { display: grid; grid-template-columns: repeat(auto-fit, minmax(320px, 1fr)); gap: 16px 32px; }
  .places { display: grid; grid-template-columns: repeat(3, 28px); grid-auto-rows: 18px; border: 1px solid var(--ink-2); flex: none; }
  .places button { display: grid; place-items: center; padding: 0; border: 0; background: none; }
  .places button::before { content: ""; width: 6px; height: 6px; background: var(--ink-2); }
  .places button:hover { background: var(--lilac-soft); }
  .places button[aria-checked="true"] { background: var(--lilac); }
  .places button[aria-checked="true"]::before { width: 14px; background: var(--ink); }
  input[type="color"] { flex: none; width: 48px; height: 32px; padding: 2px; border: 1px solid var(--hair); background: var(--paper); }
  input[type="range"] { width: 100%; accent-color: var(--violet); }
</style>
