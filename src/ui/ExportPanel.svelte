<script lang="ts">
  import { open as pickFolder } from "@tauri-apps/plugin-dialog";
  import { revealItemInDir } from "@tauri-apps/plugin-opener";
  import { api } from "../lib/api";
  import { app } from "../lib/app.svelte";
  import { linesIn } from "../lib/edit";
  import type { Session } from "../lib/session.svelte";
  import { formatLength } from "../lib/time";
  import type { Format, Piece } from "../lib/types";
  import Icon from "./Icon.svelte";

  let { session }: { session: Session } = $props();
  const clips = $derived(session.doc.clips);
  const everything = $derived(session.exportWhole || clips.length === 0);
  const chosen = $derived(clips.filter((c) => !session.exportSkipped.has(c.id)));
  const pieces = $derived<Piece[]>(
    everything
      ? [{ name: session.name, range: null }]
      : chosen.map((c) => ({ name: c.title.trim() || `${session.name} clip ${clips.indexOf(c) + 1}`, range: { start: c.start, end: c.end } })),
  );
  const lines = $derived(everything ? session.doc.lines : linesIn(session.doc, chosen));
  const blank = $derived(lines.filter((l) => !l.target.trim()).length);

  const formats: [Format, string][] = [["mp4", "Video with subtitles"], ["srt", "Subtitles only"], ["ass", "Subtitles with styles"]];

  async function run() {
    if (!session.exportFolder) {
      const dir = await pickFolder({ directory: true, title: "Save to" });
      if (!dir) return;
      session.exportFolder = dir;
    }
    const made = await app.run("export", "Exporting", (job) => api.exportProject(job, session.id, session.doc, session.exportFormat, pieces, session.exportFolder));
    if (!made) return;
    app.tell(`Exported ${made.length === 1 ? made[0]!.split(/[\\/]/).pop() : `${made.length} files`}`, { name: "Show in folder", run: () => void revealItemInDir(made[0]!).catch((e) => app.fail(e)) });
    void app.reloadSettings();
  }

  function toggle(id: string) {
    const next = new Set(session.exportSkipped);
    if (!next.delete(id)) next.add(id);
    session.exportSkipped = next;
  }
</script>

{#snippet card(group: string, chosen: boolean, name: string, fact: string, onpick: () => void)}
  <label class={["card", { chosen }]}><input type="radio" name={group} checked={chosen} onchange={onpick} /><span class="grow">{name}</span><span class="fact">{fact}</span></label>
{/snippet}

<section class="panel main">
  <header><h2>Export</h2></header>
  <div class="halves">
    <div role="radiogroup" aria-labelledby="what">
      <h3 id="what">Export</h3>
      {@render card("what", everything, "Whole video", formatLength(session.duration), () => (session.exportWhole = true))}
      {#if clips.length}
        {@render card("what", !everything, "Clips", `${chosen.length} of ${clips.length}`, () => (session.exportWhole = false))}
        {#each clips as c, i (c.id)}
          <label class="clip">
            <input type="checkbox" disabled={everything} checked={!session.exportSkipped.has(c.id)} onchange={() => toggle(c.id)} />
            <span class="grow cut">{c.title || `Clip ${i + 1}`}</span><span class="quiet">{formatLength(c.end - c.start)}</span>
          </label>
        {/each}
      {/if}
    </div>
    <div class="format">
      <div class="scroll" role="radiogroup" aria-labelledby="format">
        <h3 id="format">Format</h3>
        {#each formats as [id, name] (id)}{@render card("format", session.exportFormat === id, name, id.toUpperCase(), () => (session.exportFormat = id))}{/each}
      </div>
      <div class="go">
        {#if !lines.length || blank}<span class="warn"><Icon name="warning" size={14} />{lines.length ? `${blank} not translated` : "No subtitles"}</span>{/if}
        <button class="btn primary" disabled={!!app.job || pieces.length === 0} onclick={run}>
          Export {everything ? "video" : pieces.length === 1 ? "1 clip" : `${pieces.length} clips`}
        </button>
      </div>
    </div>
  </div>
</section>

<style>
  .halves { flex: 1; min-height: 0; display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); }
  .halves > div { min-height: 0; overflow-y: auto; padding: 16px 20px; }
  .halves > :first-child { border-right: 1px solid var(--line-2); }
  h3 { margin-bottom: 14px; font-size: 14px; font-weight: 700; }
  .card { display: flex; align-items: center; gap: 12px; height: 52px; margin-bottom: 8px; padding: 0 14px; border-radius: 5px; background: var(--well); border: 1px solid var(--line); font-size: 14px; font-weight: 600; }
  .card:hover { border-color: var(--btn-line); }
  .card.chosen { background: var(--selected); border-color: var(--violet); }
  .fact { padding: 2px 8px; border: 1px solid var(--line); border-radius: 3px; font-size: 12px; color: var(--ink-2); }
  .clip { display: flex; align-items: center; gap: 12px; height: 40px; padding: 0 14px 0 42px; font-size: 14px; font-weight: 500; }
  .clip:has(:disabled) { opacity: 0.45; }
  .clip .quiet { font-size: 13px; }
  .halves > .format { display: flex; flex-direction: column; gap: 8px; overflow: hidden; padding: 0; }
  .scroll { flex: 1; min-height: 0; overflow-y: auto; padding: 16px 20px 0; }
  .go { display: flex; align-items: center; justify-content: end; gap: 16px; padding: 0 20px 16px; }
  .go .btn { height: 44px; padding: 0 28px; font-size: 15px; }
  .warn { display: flex; align-items: center; gap: 6px; font-weight: 600; color: var(--warning); }
</style>
