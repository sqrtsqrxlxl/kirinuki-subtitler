<script lang="ts">
  import { onMount } from "svelte";
  import { api } from "../lib/api";
  import { MAX_SPEAKERS, recolorSpeaker, removeSpeaker, speakerName, updateLine, updateSpeaker, updateStyle } from "../lib/edit";
  import type { Session } from "../lib/session.svelte";
  import type { Style } from "../lib/types";

  let { session }: { session: Session } = $props();
  const index = $derived(session.doc.speakers.findIndex((s) => s.id === session.styleFor));
  const speaker = $derived(session.doc.speakers[index]);
  const style = $derived(speaker?.style ?? session.doc.style);
  const moved = $derived(session.doc.lines.filter((l) => l.pos && l.speaker === speaker?.id));
  let fonts = $state.raw<string[]>([]);
  onMount(() => void api.listFonts().then((f) => (fonts = f)));

  const set = (change: Partial<Style>) =>
    session.edit(updateStyle(session.doc, speaker?.id, change), `style:${speaker?.id}:${Object.keys(change)[0]}`);

  /** Everything but the colours and the place, which tell speakers apart. */
  function copyToAll() {
    const { font, size, bold, outlineWidth, bilingual } = style;
    const same = { font, size, bold, outlineWidth, bilingual };
    const { doc } = session;
    session.edit({ ...doc, style: { ...doc.style, ...same }, speakers: doc.speakers.map((s) => ({ ...s, style: { ...s.style, ...same } })) });
  }

  function putBackLines() {
    session.edit(moved.reduce((doc, l) => updateLine(doc, l.id, { pos: undefined }), session.doc));
  }
</script>

{#snippet slider(label: string, key: "size" | "outlineWidth" | "margin", min: number, max: number, step: number)}
  <label class="stack">
    <span class="eyebrow">{label} <span class="mono">{style[key]}</span></span>
    <input type="range" {min} {max} {step} value={style[key]} oninput={(e) => set({ [key]: Number(e.currentTarget.value) })} />
  </label>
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
    <label class="stack">
      <span class="eyebrow">Font</span>
      <select class="field" value={style.font} onchange={(e) => set({ font: e.currentTarget.value })}>
        {#if !fonts.includes(style.font)}<option value={style.font}>{style.font}{fonts.length ? " (not installed)" : ""}</option>{/if}
        {#each fonts as f (f)}<option value={f}>{f}</option>{/each}
      </select>
    </label>
    {@render slider("Size", "size", 28, 160, 2)}
    <label class="check"><input type="checkbox" checked={style.bold} onchange={(e) => set({ bold: e.currentTarget.checked })} />Bold</label>
    <div class="row">
      <label class="stack"><span class="eyebrow">Text colour</span><input type="color" value={style.color} oninput={(e) => set({ color: e.currentTarget.value })} /></label>
      <label class="stack"><span class="eyebrow">Outline colour</span><input type="color" value={style.outlineColor} oninput={(e) => set({ outlineColor: e.currentTarget.value })} /></label>
    </div>
    {@render slider("Outline width", "outlineWidth", 0, 14, 0.5)}
    <fieldset>
      <legend class="eyebrow">Position</legend>
      <label class="check"><input type="radio" name="pos" checked={!style.pos && !style.top} onchange={() => set({ top: false, pos: undefined })} />Bottom</label>
      <label class="check"><input type="radio" name="pos" checked={!style.pos && style.top} onchange={() => set({ top: true, pos: undefined })} />Top</label>
      <label class="check"><input type="radio" name="pos" checked={!!style.pos} onchange={() => set({ pos: { x: 0.5, y: 0.5 } })} />Anywhere</label>
    </fieldset>
    {#if !style.pos}{@render slider("Distance from edge", "margin", 0, 500, 4)}{/if}
    {#if moved.length}
      <div class="row"><span class="quiet">{moved.length} {moved.length === 1 ? "line has" : "lines have"} a place of {moved.length === 1 ? "its" : "their"} own.</span><button class="btn" onclick={putBackLines}>Put back</button></div>
    {/if}
    <label class="check"><input type="checkbox" checked={style.bilingual} onchange={(e) => set({ bilingual: e.currentTarget.checked })} />Show the original under the translation</label>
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
  .row, fieldset { display: flex; gap: 24px; align-items: center; }
  .name { flex: 1; }
  fieldset { border: 0; padding: 0; margin: 0; }
  legend { padding: 0; margin-bottom: 8px; }
  input[type="color"] { width: 96px; height: 32px; padding: 2px; border: 1px solid var(--hair); background: var(--paper); }
  input[type="range"] { width: 100%; accent-color: var(--violet); }
</style>
