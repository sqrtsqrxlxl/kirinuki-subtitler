<script lang="ts">
  import { ask } from "@tauri-apps/plugin-dialog";
  import { app } from "../lib/app.svelte";
  import { MIN_CLIP, lineIn, linesIn, removeClip, updateClip } from "../lib/edit";
  import type { Session } from "../lib/session.svelte";
  import { formatFrames, formatTime } from "../lib/time";
  import type { Clip } from "../lib/types";
  import TimeField from "./TimeField.svelte";

  let { session }: { session: Session } = $props();
  const clips = $derived(session.doc.clips);
  const counts = $derived(new Map(clips.map((c) => [c.id, session.doc.lines.filter((l) => lineIn(l, c)).length])));
  const fresh = $derived(clips.filter((c) => !counts.get(c.id)));
  const whole = $derived({ start: 0, end: session.duration });

  async function redo(ranges: readonly { start: number; end: number }[]) {
    const n = linesIn(session.doc, ranges).length;
    if (n && !(await ask(`This replaces the ${n} subtitle lines already there. You can undo it.`, { title: "Make subtitles again", okLabel: "Replace them", cancelLabel: "Keep them" }))) return;
    await session.makeSubtitles(ranges);
  }

  function setTime(c: Clip, edge: "start" | "end", t: number) {
    const next = { ...c, [edge]: Math.min(t, session.duration) };
    if (next.end - next.start < MIN_CLIP) return app.fail("A clip must end after it starts.");
    session.edit(updateClip(session.doc, c.id, { [edge]: next[edge] }));
  }
</script>

<div class="panel">
  <div class="panel-body">
    <div class="marks">
      <button class="btn" onclick={() => session.markClip("in")}>Clip starts here <kbd>I</kbd></button>
      <button class="btn" disabled={session.markIn === null} onclick={() => session.markClip("out")}>Clip ends here <kbd>O</kbd></button>
      {#if session.markIn !== null}
        <span class="mono">from {formatFrames(session.markIn, session.fps)}</span>
        <button class="btn bare" onclick={() => (session.markIn = null)}>Clear</button>
      {/if}
    </div>

    {#each clips as c, i (c.id)}
      <div class={["clip", { selected: session.clipId === c.id }]} onfocusin={() => (session.clipId = c.id)}>
        <input
          class="field title" value={c.title} placeholder="Clip {i + 1}" aria-label="Clip name"
          oninput={(e) => session.edit(updateClip(session.doc, c.id, { title: e.currentTarget.value }), `title:${c.id}`)}
        />
        <textarea
          class="field notes" value={c.notes ?? ""} placeholder="Notes" aria-label="Notes" rows="2"
          oninput={(e) => session.edit(updateClip(session.doc, c.id, { notes: e.currentTarget.value }), `notes:${c.id}`)}
        ></textarea>
        <div class="row">
          <TimeField fps={session.fps} label="Start" value={c.start} onset={(t) => setTime(c, "start", t)} />
          <TimeField fps={session.fps} label="End" value={c.end} onset={(t) => setTime(c, "end", t)} />
          <span class="mono quiet">{formatTime(c.end - c.start)} long</span>
        </div>
        <div class="row">
          <button class="btn" onclick={() => session.playRange(c)}>Play</button>
          <button class="btn" disabled={!!app.job || !session.media!.hasAudio} onclick={() => redo([c])}>{counts.get(c.id) ? "Make subtitles again" : "Make subtitles"}</button>
          <span class="quiet">{counts.get(c.id) ? `${counts.get(c.id)} lines` : "No subtitles yet"}</span>
          <span class="grow"></span>
          <button class="btn bare" onclick={() => session.edit(removeClip(session.doc, c.id))}>Remove</button>
        </div>
      </div>
    {/each}
  </div>

  <div class="panel-foot">
    {#if !session.media!.hasAudio}
      <p class="quiet">This video has no sound, so subtitles can't be made automatically. You can still write them yourself in Subtitles.</p>
    {:else if clips.length === 0}
      <button class="btn primary" disabled={!!app.job} onclick={() => redo([whole])}>Make subtitles for the whole video</button>
    {:else if fresh.length}
      <button class="btn primary" disabled={!!app.job} onclick={() => session.makeSubtitles(fresh)}>
        Make subtitles for {fresh.length === 1 ? "1 clip" : `${fresh.length} clips`}
      </button>
    {:else}
      <button class="btn primary" onclick={() => (session.tab = "subtitles")}>Check the subtitles</button>
    {/if}
    {#if session.media!.hasAudio && !app.settings!.speechReady}
      <p class="quiet">The first time, this also downloads the speech model (656 MB).</p>
    {/if}
  </div>
</div>

<style>
  .marks, .row { display: flex; align-items: center; gap: 8px; flex-wrap: wrap; }
  .clip { display: grid; gap: 10px; padding: 12px; border: 1px solid var(--hair); }
  .clip.selected { border-color: var(--aqua-ink); background: var(--aqua-soft); }
  .title { font-weight: 600; }
  .notes { resize: vertical; min-height: 32px; }
</style>
