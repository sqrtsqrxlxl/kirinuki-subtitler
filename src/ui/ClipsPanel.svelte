<script lang="ts">
  import { app } from "../lib/app.svelte";
  import { MIN_CLIP, updateClip } from "../lib/edit";
  import type { Session } from "../lib/session.svelte";
  import { formatShort, formatLength } from "../lib/time";
  import type { Clip } from "../lib/types";
  import Icon from "./Icon.svelte";
  import TimeField from "./TimeField.svelte";

  let { session }: { session: Session } = $props();
  const clips = $derived(session.doc.clips);
  const clip = $derived(clips.find((c) => c.id === session.clipId));
  const heard = $derived(session.media!.hasAudio);

  function setStart(c: Clip, start: number) {
    if (c.end - start < MIN_CLIP) return app.fail("A clip must end after it starts.");
    session.edit(updateClip(session.doc, c.id, { start }));
  }

  /** What has no subtitles yet comes first; after that, the selected clip once more. */
  const make = () => (session.unmade.length ? session.makeSubtitles(session.unmade) : session.remake(clip ? [clip] : clips.length ? clips : [session.whole]));
</script>

<section class="panel main">
  <header>
    <h2>Clips</h2>
    <span class="grow"></span>
    <button class="btn icon" onclick={() => session.addClipHere()} aria-label="Add clip" title="Add clip"><Icon name="plus" /></button>
    <button class="btn icon" disabled={!clip} onclick={() => session.removeClip()} aria-label="Remove clip" title="Remove clip (Delete)"><Icon name="trash" /></button>
    <button class="btn primary" disabled={!!app.job || !heard} title={heard ? undefined : "This video has no sound"} onclick={make}>Make subtitles</button>
  </header>
  <div class="columns head"><span>Name</span><span>Notes</span><span>Start</span><span>Length</span><span></span></div>
  <div class="list">
    {#each clips as c, i (c.id)}
      <!-- The fields inside select the row too, so the keyboard can do the same. -->
      <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
      <div class={["columns row", { selected: session.clipId === c.id }]} data-clip={c.id} onclick={() => (session.clipId = c.id)} onfocusin={() => (session.clipId = c.id)}>
        <input
          class="inline name" value={c.title} placeholder="Clip {i + 1}" aria-label="Clip name" spellcheck="false"
          oninput={(e) => session.edit(updateClip(session.doc, c.id, { title: e.currentTarget.value }), `title:${c.id}`)}
          onkeydown={(e) => e.key === "Enter" && e.currentTarget.blur()}
        />
        <input
          class="inline notes" value={c.notes ?? ""} aria-label="Notes" spellcheck="false"
          oninput={(e) => session.edit(updateClip(session.doc, c.id, { notes: e.currentTarget.value }), `notes:${c.id}`)}
          onkeydown={(e) => e.key === "Enter" && e.currentTarget.blur()}
        />
        {#if session.clipId === c.id}<TimeField fps={session.fps} label="Start" value={c.start} onset={(t) => setStart(c, t)} />
        {:else}<span class="dim">{formatShort(c.start, session.fps)}</span>{/if}
        <span class="dim">{formatLength(c.end - c.start)}</span>
        <button class="btn icon play" onclick={() => session.playRange(c)} aria-label="Play clip" title="Play clip"><Icon name="play" /></button>
      </div>
    {/each}
  </div>
</section>

<style>
  .panel { --columns: minmax(0, 1fr) minmax(0, 2fr) 70px 56px 28px; }
  .columns { column-gap: 16px; }
  .list { flex: 1; min-height: 0; overflow-y: auto; }
  .row { height: 46px; }
  .name { font-size: 14px; font-weight: 600; }
  .notes { color: var(--ink-2); }
  .play { width: 28px; height: 28px; }
</style>
