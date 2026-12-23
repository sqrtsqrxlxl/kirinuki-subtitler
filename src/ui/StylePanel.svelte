<script lang="ts">
  import { onMount } from "svelte";
  import { api } from "../lib/api";
  import type { Session } from "../lib/session.svelte";
  import type { Style } from "../lib/types";

  let { session }: { session: Session } = $props();
  const style = $derived(session.doc.style);
  let fonts = $state.raw<string[]>([]);
  onMount(() => void api.listFonts().then((f) => (fonts = f)));

  const set = (change: Partial<Style>) =>
    session.edit({ ...session.doc, style: { ...style, ...change } }, `style:${Object.keys(change)[0]}`);
</script>

{#snippet slider(label: string, key: "size" | "outlineWidth" | "margin", min: number, max: number, step: number)}
  <label class="stack">
    <span class="eyebrow">{label} <span class="mono">{style[key]}</span></span>
    <input type="range" {min} {max} {step} value={style[key]} oninput={(e) => set({ [key]: Number(e.currentTarget.value) })} />
  </label>
{/snippet}

<div class="panel">
  <div class="panel-body">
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
      <label class="check"><input type="radio" name="pos" checked={!style.top} onchange={() => set({ top: false })} />Bottom</label>
      <label class="check"><input type="radio" name="pos" checked={style.top} onchange={() => set({ top: true })} />Top</label>
    </fieldset>
    {@render slider("Distance from edge", "margin", 0, 500, 4)}
    <label class="check"><input type="checkbox" checked={style.bilingual} onchange={(e) => set({ bilingual: e.currentTarget.checked })} />Show the original under the translation</label>
  </div>
</div>

<style>
  .row, fieldset { display: flex; gap: 24px; }
  fieldset { border: 0; padding: 0; margin: 0; }
  legend { padding: 0; margin-bottom: 8px; }
  input[type="color"] { width: 96px; height: 32px; padding: 2px; border: 1px solid var(--hair); background: var(--paper); }
  input[type="range"] { width: 100%; accent-color: var(--violet); }
</style>
