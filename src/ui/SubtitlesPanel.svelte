<script lang="ts">
  import { app } from "../lib/app.svelte";
  import { MAX_SPEAKERS, MIN_LINE, lineIn, linesAt, speakerIndex, speakerName, updateLine } from "../lib/edit";
  import type { Session } from "../lib/session.svelte";
  import type { Line } from "../lib/types";
  import Cell from "./Cell.svelte";
  import Chip from "./Chip.svelte";
  import Icon from "./Icon.svelte";
  import NamesButton from "./NamesButton.svelte";
  import TimeField from "./TimeField.svelte";

  let { session }: { session: Session } = $props();
  const lines = $derived(session.doc.lines);
  const missing = $derived(lines.filter((l) => !l.target.trim() && l.source.trim()).map((l) => l.id));
  const shown = $derived(new Set(linesAt(lines, session.time).map((l) => l.id)));

  // Only the rows in view exist, so long videos stay quick to edit.
  const ROW = 36;
  let list: HTMLDivElement | undefined = $state();
  let scroll = $state(0);
  let height = $state(600);
  const first = $derived(Math.max(0, Math.floor(scroll / ROW) - 3));
  const visible = $derived(lines.slice(first, Math.ceil((scroll + height) / ROW) + 3));

  function reveal(id: string | null | undefined) {
    const i = lines.findIndex((l) => l.id === id);
    if (i < 0 || !list) return;
    if (i * ROW < list.scrollTop) list.scrollTop = i * ROW;
    else if ((i + 1) * ROW > list.scrollTop + height) list.scrollTop = (i + 1) * ROW - height + ROW;
  }
  $effect(() => reveal(session.lineId));
  $effect(() => {
    if (session.playing && !list?.contains(document.activeElement)) reveal([...shown].at(-1));
  });

  /** The value being edited, as `id:field`. It ends when another line is selected. */
  let editing = $state<string | null>(null);
  // Of the list, with and without its scrollbar.
  let outer = $state(0), inner = $state(0);
  $effect(() => {
    if (editing && !editing.startsWith(`${session.lineId}:`)) editing = null;
  });
  function enter(e: KeyboardEvent) {
    if (e.key !== "Enter" || e.ctrlKey || e.target !== document.body || !session.line) return;
    e.preventDefault();
    editing = `${session.lineId}:target`;
  }
  const done = (key: string) => document.hasFocus() && editing === key && (editing = null);
  function focus(el: HTMLTextAreaElement) {
    el.focus();
    el.setSelectionRange(el.value.length, el.value.length);
  }
  function choose(el: HTMLSelectElement) {
    el.focus();
    try { el.showPicker(); } catch { /* then a click opens it */ }
  }

  function next(e: KeyboardEvent, l: Line, field: string) {
    if (e.key !== "Enter" || e.shiftKey || e.ctrlKey || e.isComposing || e.keyCode === 229) return;
    e.preventDefault();
    const following = lines[lines.findIndex((x) => x.id === l.id) + 1];
    session.seal();
    if (!following) return;
    session.selectLine(following);
    editing = `${following.id}:${field}`;
  }

  function setTime(l: Line, edge: "start" | "end", t: number) {
    const after = { ...l, [edge]: Math.min(t, session.duration) };
    if (after.end - after.start < MIN_LINE) return app.fail("A line must end after it starts.");
    session.edit(updateLine(session.doc, l.id, { [edge]: after[edge] }));
  }

  function setSpeaker(l: Line, select: HTMLSelectElement) {
    if (select.value === "new") session.assign(session.doc.speakers.length + 1);
    else session.giveLine(l.id, select.value || undefined);
    select.blur(); // so the number keys work again
  }

  /** Reading speed in characters a second; above 9 is hard to follow. */
  const speed = (l: Line) => [...l.target.replace(/\s/g, "")].length / (l.end - l.start);
  const remember = (e: Event) => (session.caret = (e.currentTarget as HTMLTextAreaElement).selectionStart);

  /** A click only selects; a double click edits what it is on. */
  function pick(l: Line) {
    if (session.lineId !== l.id) session.selectLine(l);
  }

  /** Listen again to the clip the selected line is in, or to everything. */
  function again() {
    const at = session.line;
    const clip = at && session.doc.clips.find((c) => lineIn(at, c));
    void session.remake(clip ? [clip] : session.doc.clips.length ? session.doc.clips : [session.whole]);
  }
  const busy = $derived(!!app.job);
</script>

<svelte:window onkeydown={enter} />

<section class="panel main">
  <header>
    <h2>Subtitles</h2>
    <span class="grow"></span>
    {#if lines.length}<button class="btn icon" disabled={busy || !session.media!.hasAudio} onclick={again} aria-label="Transcribe again" title="Transcribe again"><Icon name="wave" /></button>{/if}
    <button class="btn icon" onclick={() => session.addLine()} aria-label="New line" title="New line (N)"><Icon name="plus" /></button>
    <button class="btn icon" disabled={!session.line} onclick={() => session.deleteLine()} aria-label="Delete line" title="Delete line (Delete)"><Icon name="trash" /></button>
    <NamesButton {session} />
    {#if lines.length || !session.media!.hasAudio}
      <button class="btn primary" disabled={busy || !missing.length} onclick={() => session.translate(missing)}>Translate</button>
    {:else}
      <button class="btn primary" disabled={busy} onclick={() => session.makeSubtitles(session.unmade)}>Make subtitles</button>
    {/if}
  </header>
  <div class="columns head" style:--bar="{outer - inner}px"><span></span><span>Speaker</span><span>Japanese</span><span>Chinese</span><span>Start</span><span>End</span><span></span></div>
  <div class="list" bind:offsetWidth={outer} bind:clientWidth={inner} bind:this={list} bind:clientHeight={height} onscroll={(e) => (scroll = e.currentTarget.scrollTop)}>
    <div style:height="{lines.length * ROW}px" style:position="relative">
      {#each visible as l, i (l.id)}
        {const selected = $derived(session.lineId === l.id)}
        {const who = $derived(speakerIndex(session.doc, l))}
        <!-- Clicking anywhere on a row selects it; the keyboard uses the arrow keys and Enter. -->
        <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
        <div
          class={["columns row", { selected, shown: shown.has(l.id) }]} data-line={l.id}
          style:top="{(first + i) * ROW}px" style:height="{ROW}px" onclick={() => pick(l)}
        >
          <span class="dim number">{first + i + 1}</span>
          <span class="who" ondblclick={() => (editing = `${l.id}:speaker`)}>
            <Chip doc={session.doc} index={who} /><span class="cut">{speakerName(session.doc, who)}</span>
            {#if editing === `${l.id}:speaker`}
              <select value={l.speaker ?? ""} onchange={(e) => setSpeaker(l, e.currentTarget)} onblur={() => done(`${l.id}:speaker`)} aria-label="Speaker" {@attach choose}>
                <option value="">{speakerName(session.doc, -1)}</option>
                {#each session.doc.speakers as s, n (s.id)}<option value={s.id}>{n + 1} {speakerName(session.doc, n)}</option>{/each}
                {#if session.doc.speakers.length < MAX_SPEAKERS}<option value="new">New speaker</option>{/if}
              </select>
            {/if}
          </span>
          <Cell
            id={l.id} field="source" label="Japanese" look="source" lang="ja" bind:editing value={l.source}
            oninput={(e) => session.edit(updateLine(session.doc, l.id, { source: e.currentTarget.value }), `source:${l.id}`)}
            onkeydown={(e) => next(e, l, "source")}
          />
          {#if editing === `${l.id}:target`}
            <div class="editor">
              <textarea
                data-field="target" lang="zh-CN" rows={l.target.split("\n").length} value={l.target} aria-label="Chinese" spellcheck="false"
                oninput={(e) => { remember(e); session.edit(updateLine(session.doc, l.id, { target: e.currentTarget.value }), `target:${l.id}`); }}
                onkeyup={remember} onclick={remember} onkeydown={(e) => next(e, l, "target")} onblur={() => done(`${l.id}:target`)} {@attach focus}
              ></textarea>
            </div>
          {:else}
            <span class="target cut" data-text="target" lang="zh-CN" ondblclick={() => (editing = `${l.id}:target`)}>{l.target || "\u00a0"}</span>
          {/if}
          <TimeField id={l.id} field="start" label="Start" bind:editing fps={session.fps} value={l.start} onset={(t) => setTime(l, "start", t)} />
          <TimeField id={l.id} field="end" label="End" bind:editing fps={session.fps} value={l.end} onset={(t) => setTime(l, "end", t)} />
          {#if speed(l) > 9}<span class="fast" title="Characters a second"><Icon name="warning" size={14} />{Math.round(speed(l))}/s</span>{/if}
        </div>
      {/each}
    </div>
  </div>
</section>

<style>
  .panel { --columns: 24px 96px minmax(0, 1fr) minmax(0, 1fr) 66px 66px 50px; }
  .row { position: absolute; left: 0; right: 0; }
  .row.selected { z-index: 1; }
  /* On screen right now. */
  .row.shown > .number { color: var(--now); font-weight: 700; }
  .who { position: relative; display: flex; align-items: center; gap: 6px; min-width: 0; font-weight: 600; }
  .who select { position: absolute; inset: -6px 0; opacity: 0; width: 100%; }
  .who:focus-within { outline: 2px solid var(--violet); outline-offset: 2px; border-radius: var(--radius-small); }
  .target { font-size: 14px; }
  .row > .cut { line-height: 34px; white-space: nowrap; }
  /* Grows over the rows below when there is more text than fits. */
  .editor { position: relative; height: 28px; margin-left: -9px; }
  textarea {
    position: absolute; inset: 0 0 auto; width: 100%; min-height: 28px; padding: 3px 8px; resize: none; field-sizing: content; overflow: hidden; display: block;
    font-size: 14px; line-height: 20px; background: var(--well); border: 1px solid var(--violet); border-radius: var(--radius-small); box-shadow: var(--inset), var(--halo); user-select: text;
  }
  textarea:focus { outline: 0; }
  .fast { justify-self: end; display: flex; align-items: center; gap: 6px; color: var(--warning); font-size: 12px; font-weight: 600; }
</style>
