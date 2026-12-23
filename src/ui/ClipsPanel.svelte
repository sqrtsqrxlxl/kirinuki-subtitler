<script lang="ts">
  import { app } from "../lib/app.svelte";
  import { MIN_CLIP, updateClip } from "../lib/edit";
  import type { Session } from "../lib/session.svelte";
  import { formatLength } from "../lib/time";
  import type { Clip } from "../lib/types";
  import Cell from "./Cell.svelte";
  import Icon from "./Icon.svelte";
  import NamesButton from "./NamesButton.svelte";
  import TimeField from "./TimeField.svelte";

  let { session }: { session: Session } = $props();
  const clips = $derived(session.doc.clips);
  const clip = $derived(clips.find((c) => c.id === session.clipId));
  const heard = $derived(session.media!.hasAudio);

  /** The value being edited, as `id:field`. */
  let editing = $state<string | null>(null);
  // Of the list, with and without its scrollbar.
  let outer = $state(0), inner = $state(0);
  const leave = (e: KeyboardEvent & { currentTarget: HTMLInputElement }) => e.key === "Enter" && !e.isComposing && e.currentTarget.blur();
  function enter(e: KeyboardEvent) {
    if (e.key !== "Enter" || e.target !== document.body || !clip) return;
    e.preventDefault();
    editing = `${clip.id}:name`;
  }

  function setStart(c: Clip, start: number) {
    if (c.end - start < MIN_CLIP) return app.fail("A clip must end after it starts.");
    session.edit(updateClip(session.doc, c.id, { start }));
  }

  /** What has no subtitles yet comes first; after that, the selected clip once more. */
  const make = () => (session.unmade.length ? session.makeSubtitles(session.unmade) : session.remake(clip ? [clip] : clips.length ? clips : [session.whole]));
</script>

<svelte:window onkeydown={enter} />

<section class="panel main">
  <header>
    <h2>Clips</h2>
    <span class="grow"></span>
    <button class="btn icon" onclick={() => session.addClipHere()} aria-label="Add clip" title="Add clip"><Icon name="plus" /></button>
    <button class="btn icon" disabled={!clip} onclick={() => session.removeClip()} aria-label="Remove clip" title="Remove clip (Delete)"><Icon name="trash" /></button>
    <NamesButton {session} />
    <button class="btn primary" disabled={!!app.job || !heard} title={heard ? undefined : "This video has no sound"} onclick={make}>Make subtitles</button>
  </header>
  <div class="columns head" style:--bar="{outer - inner}px"><span>Name</span><span>Notes</span><span>Start</span><span>Length</span><span></span></div>
  <div class="list" bind:offsetWidth={outer} bind:clientWidth={inner}>
    {#each clips as c, i (c.id)}
      <!-- The keyboard edits with Enter. -->
      <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
      <div class={["columns row", { selected: session.clipId === c.id }]} data-clip={c.id} onclick={() => (session.clipId = c.id)}>
        <Cell
          id={c.id} field="name" label="Clip name" look="name" bind:editing value={c.title} placeholder="Clip {i + 1}" onkeydown={leave}
          oninput={(e) => session.edit(updateClip(session.doc, c.id, { title: e.currentTarget.value }), `title:${c.id}`)}
        />
        <Cell
          id={c.id} field="notes" label="Notes" look="notes" bind:editing value={c.notes ?? ""} onkeydown={leave}
          oninput={(e) => session.edit(updateClip(session.doc, c.id, { notes: e.currentTarget.value }), `notes:${c.id}`)}
        />
        <TimeField id={c.id} field="start" label="Start" bind:editing fps={session.fps} value={c.start} onset={(t) => setStart(c, t)} />
        <span class="dim">{formatLength(c.end - c.start)}</span>
        <button class="btn icon small" onclick={() => session.playRange(c)} aria-label="Play clip" title="Play clip"><Icon name="play" /></button>
      </div>
    {/each}
  </div>
</section>

<style>
  .panel { --columns: minmax(0, 1fr) minmax(0, 2fr) 70px 56px 26px; }
</style>
