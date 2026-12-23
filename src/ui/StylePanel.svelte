<script lang="ts">
  import { onMount } from "svelte";
  import { api } from "../lib/api";
  import { app } from "../lib/app.svelte";
  import { middleOf, recolorSpeaker, removeSpeaker, sourceOf, speakerName, updateLine, updateSource, updateSpeaker, updateStyle } from "../lib/edit";
  import { nearestWeight, weightName } from "../lib/fonts";
  import type { Session } from "../lib/session.svelte";
  import { shades } from "../lib/speaker-colors";
  import type { Align, Font, Place, Row, SourceStyle, Style, TextStyle } from "../lib/types";
  import Icon from "./Icon.svelte";

  let { session }: { session: Session } = $props();
  const index = $derived(session.doc.speakers.findIndex((s) => s.id === session.styleFor));
  const speaker = $derived(session.doc.speakers[index]);
  const style = $derived(speaker?.style ?? session.doc.style);
  const source = $derived(sourceOf(style));
  const chip = $derived(shades(speaker?.color, app.dark));
  /** Lines that were moved on their own. */
  const moved = $derived(session.doc.lines.filter((l) => l.pos && l.speaker === speaker?.id));
  let fonts = $state.raw<Font[]>([]);
  onMount(() => void api.listFonts().then((f) => (fonts = f)));

  const weightsOf = (t: TextStyle) => [...new Set([...(fonts.find((f) => f.name === t.font)?.weights ?? [400, 700]), t.weight])].sort((a, b) => a - b);
  const ALIGN: [Align, string][] = [["left", "Left"], ["center", "Centre"], ["right", "Right"]];
  const ROWS: [Row, string][] = [["top", "Top"], ["middle", "Middle"], ["bottom", "Bottom"]];
  const SHADOW = 4;

  // The size of the picture in the units subtitles are measured in: its short side is 1080.
  const unit = $derived(Math.min(session.media!.width, session.media!.height) / 1080);
  const [wide, high] = $derived([session.media!.width / unit, session.media!.height / unit]);

  type Language = "target" | "source";
  const setText = (language: Language, change: Partial<Style> & Partial<SourceStyle>) => {
    const next = language === "target" ? updateStyle(session.doc, speaker?.id, change) : updateSource(session.doc, speaker?.id, change);
    session.edit(next, `style:${speaker?.id}:${language}:${Object.keys(change)[0]}`);
  };

  /** Until it is moved, the original goes along under the translation. */
  const under = $derived.by((): Place => {
    const main = middleOf(style, style.size, high);
    return { align: style.align, row: style.row, margin: style.margin, pos: { x: main.x, y: Math.min(1, main.y + (style.size + source.size) / 2 / high) } };
  });
  const placeOf = (language: Language): Place => (language === "target" ? style : (source.place ?? under));
  function setPlace(language: Language, change: Partial<Place>) {
    if (language === "target") return setText("target", change);
    const { align, row, margin, pos } = placeOf("source");
    setText("source", { place: { align, row, margin, pos, ...change } });
  }
  function setPos(language: Language, change: { x?: number; y?: number }) {
    const to = placeOf(language);
    setPlace(language, { pos: { ...middleOf(to, language === "target" ? style.size : source.size, high), ...change } });
  }
  const isAt = (to: Place, row: Row, align: Align) => !to.pos && to.row === row && to.align === align;
  /** The chosen place once more puts the original back under the translation. */
  function snapTo(language: Language, row: Row, align: Align) {
    if (language === "source" && isAt(placeOf("source"), row, align)) return setText("source", { place: undefined });
    setPlace(language, { row, align, pos: undefined });
  }

  /** Everything but the colours and the places, which tell speakers apart. */
  function copyToAll() {
    const looks = ({ font, size, weight, outlineWidth, shadow }: TextStyle) => ({ font, size, weight, outlineWidth, shadow });
    const same = (to: Style): Style => ({
      ...to, ...looks(style), bilingual: style.bilingual,
      source: style.source || to.source ? { ...sourceOf(to), ...looks(source) } : undefined,
    });
    const { doc } = session;
    session.edit({ ...doc, style: same(doc.style), speakers: doc.speakers.map((s) => ({ ...s, style: same(s.style) })) });
  }
</script>

{#snippet slider(name: string, value: number, min: number, max: number, step: number, onset: (v: number) => void)}
  <label class="row">
    <span>{name}</span>
    <span class="slider"><input type="range" aria-label={name} {min} {max} {step} {value} style:--done="{((value - min) / (max - min)) * 100}%" oninput={(e) => onset(Number(e.currentTarget.value))} /><b>{value}</b></span>
  </label>
{/snippet}

{#snippet number(name: string, value: number, max: number, onset: (share: number) => void)}
  <label class="field number"><span>{name}</span><input inputmode="numeric" aria-label={name} value={Math.round(value * max)} onchange={(e) => {
    const n = Number(e.currentTarget.value);
    if (e.currentTarget.value.trim() && n >= 0 && n <= max) onset(n / max);
    else e.currentTarget.value = String(Math.round(value * max));
  }} onkeydown={(e) => e.key === "Enter" && e.currentTarget.blur()} /></label>
{/snippet}

{#snippet half(language: Language, name: string, t: TextStyle)}
  {const to = $derived(placeOf(language))}
  {const at = $derived(middleOf(to, t.size, high))}
  <section data-language={language} class={{ off: language === "source" && !style.bilingual }}>
    <h3>{name}{#if language === "source"}<input type="checkbox" class="switch" aria-label="Show the Japanese" title="Show" checked={style.bilingual} onchange={(e) => setText("target", { bilingual: e.currentTarget.checked })} />{/if}</h3>
    <div class="parts">
      <div class="part">
        <h4>Text</h4>
        <label class="row"><span>Font</span>
          <select class="field" value={t.font} onchange={(e) => {
            const font = e.currentTarget.value;
            setText(language, { font, weight: nearestWeight(fonts.find((f) => f.name === font)?.weights ?? [], t.weight) });
          }}>
            {#if !fonts.some((f) => f.name === t.font)}<option value={t.font}>{t.font}{fonts.length ? " (not installed)" : ""}</option>{/if}
            {#each fonts as f (f.name)}<option value={f.name}>{f.name}</option>{/each}
          </select>
        </label>
        <label class="row"><span>Weight</span>
          <select class="field" aria-label="Weight" value={t.weight} onchange={(e) => setText(language, { weight: Number(e.currentTarget.value) })}>
            {#each weightsOf(t) as n (n)}<option value={n}>{weightName(n)}</option>{/each}
          </select>
        </label>
        {@render slider("Size", t.size, 20, 160, 1, (size) => setText(language, { size }))}
        <label class="row"><span>Colour</span><input type="color" aria-label="Text colour" value={t.color} oninput={(e) => setText(language, { color: e.currentTarget.value })} /></label>
        <div class="row"><span>Align</span>
          <div class="segments" role="radiogroup" aria-label="Align">
            {#each ALIGN as [id, alignName] (id)}
              <button role="radio" aria-checked={to.align === id} aria-label={alignName} title={alignName} onclick={() => setPlace(language, { align: id })}><Icon name={id} /></button>
            {/each}
          </div>
        </div>
      </div>
      <div class="part">
        <h4>Outline</h4>
        <label class="row"><span>Colour</span><input type="color" aria-label="Outline colour" value={t.outlineColor} oninput={(e) => setText(language, { outlineColor: e.currentTarget.value })} /></label>
        {@render slider("Width", t.outlineWidth, 0, 14, 0.5, (outlineWidth) => setText(language, { outlineWidth }))}
        <label class="row"><span>Shadow</span><input type="checkbox" class="switch" checked={t.shadow > 0} onchange={(e) => setText(language, { shadow: e.currentTarget.checked ? SHADOW : 0 })} /></label>
        <h4 class="second">Position</h4>
        <div class="row"><span>Place</span>
          <div class="numbers">
            {@render number("X", at.x, wide, (x) => setPos(language, { x }))}
            {@render number("Y", at.y, high, (y) => setPos(language, { y }))}
          </div>
        </div>
        <div class="row"><span>Snap</span>
          <div class="places" role="radiogroup" aria-label="Snap">
            {#each ROWS as [row, rowName] (row)}
              {#each ALIGN as [align, alignName] (align)}
                <button role="radio" aria-checked={isAt(to, row, align)} aria-label="{rowName} {alignName.toLowerCase()}" title="{rowName} {alignName.toLowerCase()}" onclick={() => snapTo(language, row, align)}></button>
              {/each}
            {/each}
          </div>
        </div>
      </div>
    </div>
  </section>
{/snippet}

<section class="panel main">
  <header>
    <h2>Style
      {#if speaker}
        <label class="chip" title="Colour" style:--fill={chip.fill} style:--edge-color={chip.edge}>{index + 1}<input type="color" aria-label="Speaker colour" value={speaker.color} oninput={(e) => session.edit(recolorSpeaker(session.doc, speaker.id, e.currentTarget.value), `color:${speaker.id}`)} /></label>
        <input class="inline" aria-label="Speaker name" value={speaker.name} placeholder={speakerName(session.doc, index)} spellcheck="false" onkeydown={(e) => e.key === "Enter" && e.currentTarget.blur()} oninput={(e) => session.edit(updateSpeaker(session.doc, speaker.id, { name: e.currentTarget.value }), `name:${speaker.id}`)} />
      {/if}
    </h2>
    <span class="grow"></span>
    {#if moved.length}<button class="btn" onclick={() => session.edit(moved.reduce((doc, l) => updateLine(doc, l.id, { pos: undefined }), session.doc))}>Put back {moved.length} moved {moved.length === 1 ? "line" : "lines"}</button>{/if}
    {#if speaker}<button class="btn icon" onclick={() => { session.edit(removeSpeaker(session.doc, speaker.id)); session.styleFor = undefined; }} aria-label="Remove speaker" title="Remove speaker"><Icon name="trash" /></button>{/if}
    {#if session.doc.speakers.length}<button class="btn" onclick={copyToAll}>Copy to all speakers</button>{/if}
  </header>
  <div class="halves">
    {@render half("target", "Chinese", style)}
    {@render half("source", "Japanese", source)}
  </div>
</section>

<style>
  header h2 { padding-right: 2px; }
  h2 .inline { width: 130px; margin-left: -5px; font-weight: 500; color: var(--ink-2); }
  .chip input { position: absolute; inset: 0; width: 100%; height: 100%; opacity: 0; }
  .halves { flex: 1; min-height: 0; overflow-y: auto; display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); container-type: inline-size; }
  section > h3 { display: flex; align-items: center; gap: 10px; height: 20px; margin-bottom: 14px; font-size: 15px; font-weight: 700; }
  .halves section { padding: 14px 18px; }
  .halves section + section { border-left: 1px solid var(--line); }
  .off .parts { opacity: 0.4; }
  .parts { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 16px 22px; }
  .part { display: grid; gap: 8px; align-content: start; min-width: 0; }
  h4 { font-size: 12px; font-weight: 600; color: var(--ink-3); }
  .second { margin-top: 8px; }
  .row { display: grid; grid-template-columns: 52px minmax(0, 1fr); align-items: center; column-gap: 10px; min-height: 34px; }
  .row > span:first-child { font-weight: 500; color: var(--ink-2); }
  .slider { display: flex; align-items: center; gap: 12px; }
  .slider input { flex: 1; }
  .slider b { width: 28px; text-align: right; font-weight: 600; }
  .numbers { display: flex; gap: 6px; }
  .number { display: flex; align-items: center; gap: 6px; max-width: 76px; padding: 0 8px; }
  .number:focus-within { border-color: var(--violet); box-shadow: var(--inset), var(--halo); }
  .number span { color: var(--ink-3); }
  .number input { width: 100%; min-width: 0; padding: 0; border: 0; background: none; outline: 0; user-select: text; }
  .places { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 3px; width: 96px; }
  .places button { height: 24px; padding: 0; border: 1px solid var(--line); border-radius: 3px; background: var(--well); }
  .places button:hover { border-color: var(--violet); }
  .places [aria-checked="true"] { background: var(--violet); border-color: var(--violet); }
  @container (max-width: 900px) {
    section { padding: 14px 12px; }
    .parts { gap: 16px 14px; }
    .row { grid-template-columns: 46px minmax(0, 1fr); column-gap: 6px; }
  }
  @container (max-width: 760px) { .parts { grid-template-columns: minmax(0, 1fr); } }
</style>
