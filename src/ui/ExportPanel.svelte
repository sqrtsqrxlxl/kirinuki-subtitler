<script lang="ts">
  import { open as pickFolder } from "@tauri-apps/plugin-dialog";
  import { revealItemInDir } from "@tauri-apps/plugin-opener";
  import { api } from "../lib/api";
  import { app } from "../lib/app.svelte";
  import { linesIn } from "../lib/edit";
  import type { Session } from "../lib/session.svelte";
  import { formatTime } from "../lib/time";
  import type { Format, Piece } from "../lib/types";

  let { session }: { session: Session } = $props();
  const clips = $derived(session.doc.clips);
  let whole = $state(false);
  let skipped = $state.raw<ReadonlySet<string>>(new Set());
  let format = $state<Format>("mp4");
  let folder = $state(app.settings!.exportDir);
  let files = $state.raw<string[]>([]);

  const everything = $derived(whole || clips.length === 0);
  const chosen = $derived(clips.filter((c) => !skipped.has(c.id)));
  const pieces = $derived<Piece[]>(
    everything
      ? [{ name: session.name, range: null }]
      : chosen.map((c) => ({ name: c.title.trim() || `${session.name} clip ${clips.indexOf(c) + 1}`, range: { start: c.start, end: c.end } })),
  );
  const lines = $derived(everything ? session.doc.lines : linesIn(session.doc, chosen));
  const blank = $derived(lines.filter((l) => !l.target.trim()).length);

  const formats: [Format, string, string][] = [
    ["mp4", "Video with subtitles", "An MP4 with the subtitles drawn into the picture"],
    ["srt", "SRT file", "Subtitles only, works in most players and editors"],
    ["ass", "ASS file", "Subtitles only, keeps your font and colours"],
  ];

  async function chooseFolder(): Promise<boolean> {
    const dir = await pickFolder({ directory: true, title: "Save to", defaultPath: folder || undefined });
    if (dir) folder = dir;
    return !!dir;
  }

  async function run() {
    if (!folder && !(await chooseFolder())) return;
    const made = await app.run("export", "Exporting", (job) => api.exportProject(job, session.id, session.doc, format, pieces, folder));
    if (made) {
      files = made;
      void app.reloadSettings();
    }
  }

  function toggle(id: string) {
    const next = new Set(skipped);
    if (!next.delete(id)) next.add(id);
    skipped = next;
  }
  const baseName = (p: string) => p.split(/[\\/]/).pop();
</script>

<div class="panel">
  <div class="panel-body">
    {#if clips.length}
      <fieldset>
        <legend class="eyebrow">What to export</legend>
        <label class="check"><input type="radio" bind:group={whole} value={false} />Clips</label>
        {#if !whole}
          <div class="clips">
            {#each clips as c, i (c.id)}
              <label class="check">
                <input type="checkbox" checked={!skipped.has(c.id)} onchange={() => toggle(c.id)} />
                <span class="grow">{c.title || `Clip ${i + 1}`}</span><span class="mono quiet">{formatTime(c.end - c.start, 0)}</span>
              </label>
            {/each}
          </div>
        {/if}
        <label class="check"><input type="radio" bind:group={whole} value={true} />The whole video</label>
      </fieldset>
    {/if}
    <fieldset>
      <legend class="eyebrow">File type</legend>
      {#each formats as [id, name, what] (id)}
        <label class="check top"><input type="radio" bind:group={format} value={id} /><span>{name}<br /><span class="quiet">{what}</span></span></label>
      {/each}
    </fieldset>
    <div class="stack-div">
      <span class="eyebrow">Save to</span>
      <div class="row"><span class="folder" title={folder}>{folder || "No folder chosen yet"}</span><button class="btn" onclick={chooseFolder}>Choose</button></div>
    </div>
    {#if files.length}
      <div class="done">
        <strong>Exported</strong>
        {#each files as f (f)}
          <div class="row"><span class="folder" title={f}>{baseName(f)}</span><button class="btn" onclick={() => revealItemInDir(f).catch((e) => app.fail(e))}>Show in folder</button></div>
        {/each}
      </div>
    {/if}
  </div>
  <div class="panel-foot">
    {#if lines.length === 0}<p class="warn">There are no subtitles in this part of the video.</p>
    {:else if blank}<p class="warn">{blank} {blank === 1 ? "line has" : "lines have"} no translation{session.doc.style.bilingual ? "" : " and won't be shown"}.</p>{/if}
    <button class="btn primary" disabled={!!app.job || pieces.length === 0} onclick={run}>
      Export {everything ? "the whole video" : pieces.length === 1 ? "1 clip" : `${pieces.length} clips`}
    </button>
  </div>
</div>

<style>
  fieldset { border: 0; padding: 0; margin: 0; display: grid; gap: 8px; }
  legend { padding: 0; margin-bottom: 8px; }
  .clips { display: grid; gap: 6px; padding-left: 25px; }
  .check.top { align-items: start; }
  .stack-div, .done { display: grid; gap: 8px; }
  .done { border: 1px solid var(--aqua-ink); background: var(--aqua-soft); padding: 12px; }
  .row { display: flex; align-items: center; gap: 8px; }
  .folder { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; user-select: text; }
  .warn { color: var(--orange-ink); }
</style>
