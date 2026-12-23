<script lang="ts">
  import { tick } from "svelte";
  import { app } from "../lib/app.svelte";
  import { MAX_SPEAKERS, MIN_LINE, linesAt, speakerIndex, speakerName, updateLine } from "../lib/edit";
  import type { Session } from "../lib/session.svelte";
  import type { Line } from "../lib/types";
  import TimeField from "./TimeField.svelte";

  let { session }: { session: Session } = $props();
  const lines = $derived(session.doc.lines);
  const missing = $derived(lines.filter((l) => !l.target.trim() && l.source.trim()).map((l) => l.id));
  const shown = $derived(new Set(linesAt(lines, session.time).map((l) => l.id)));

  // Only the rows in view exist, so long videos stay quick to edit.
  const ROW = 92;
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

  async function next(e: KeyboardEvent, l: Line) {
    if (e.key !== "Enter" || e.shiftKey || e.ctrlKey || e.isComposing || e.keyCode === 229) return;
    e.preventDefault();
    const field = (e.target as HTMLElement).dataset.field;
    const following = lines[lines.findIndex((x) => x.id === l.id) + 1];
    session.seal();
    if (!following) return;
    session.selectLine(following);
    await tick();
    list?.querySelector<HTMLElement>(`[data-line="${following.id}"] [data-field="${field}"]`)?.focus();
  }

  function setTime(l: Line, edge: "start" | "end", t: number) {
    const after = { ...l, [edge]: Math.min(t, session.duration) };
    if (after.end - after.start < MIN_LINE) return app.fail("A line must end after it starts.");
    session.edit(updateLine(session.doc, l.id, { [edge]: after[edge] }));
  }

  function setSpeaker(l: Line, select: HTMLSelectElement) {
    if (session.lineId !== l.id) session.selectLine(l);
    if (select.value === "new") session.assign(session.doc.speakers.length + 1);
    else session.giveLine(l.id, select.value || undefined);
    select.blur(); // so the number keys work again
  }

  /** Reading speed in characters a second; above this is hard to follow. */
  const tooFast = (l: Line) => [...l.target.replace(/\s/g, "")].length / (l.end - l.start) > 9;
  const remember = (e: Event) => (session.caret = (e.currentTarget as HTMLTextAreaElement).selectionStart);
</script>

<div class="panel">
  <div class="tools">
    <button class="btn" onclick={() => session.addLine()} title="N">New line</button>
    <button class="btn" disabled={!session.line} onclick={() => session.splitLine()} title="Ctrl+Enter">Split</button>
    <button class="btn" disabled={!session.line} onclick={() => session.mergeLine()} title="M">Merge with next</button>
    <button class="btn" disabled={!session.line} onclick={() => session.deleteLine()} title="Delete">Delete</button>
  </div>
  {#if missing.length}
    <div class="missing">
      <span>{missing.length} {missing.length === 1 ? "line has" : "lines have"} no translation</span>
      <span class="grow"></span>
      <button class="btn" disabled={!!app.job} onclick={() => session.translate(missing)}>Translate missing</button>
    </div>
  {/if}

  {#if lines.length}
    <div class="list" bind:this={list} bind:clientHeight={height} onscroll={(e) => (scroll = e.currentTarget.scrollTop)}>
      <div style:height="{lines.length * ROW}px" style:position="relative">
        {#each visible as l, i (l.id)}
          <!-- Clicking anywhere on a row selects it; the keyboard uses the arrow keys and the fields inside. -->
          <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
          <div
            class={["line", { selected: session.lineId === l.id, shown: shown.has(l.id) }]} data-line={l.id}
            style:top="{(first + i) * ROW}px" style:height="{ROW}px"
            onclick={() => session.lineId !== l.id && session.selectLine(l)}
          >
            <div class="when">
              <TimeField fps={session.fps} label="Start" value={l.start} onset={(t) => setTime(l, "start", t)} />
              <TimeField fps={session.fps} label="End" value={l.end} onset={(t) => setTime(l, "end", t)} />
              <span class="who" style:--speaker={session.doc.speakers[speakerIndex(session.doc, l)]?.color ?? "transparent"}>
                <select value={l.speaker ?? ""} onchange={(e) => setSpeaker(l, e.currentTarget)} aria-label="Speaker">
                  <option value="">No speaker</option>
                  {#each session.doc.speakers as s, n (s.id)}<option value={s.id}>{n + 1} {speakerName(session.doc, n)}</option>{/each}
                  {#if session.doc.speakers.length < MAX_SPEAKERS}<option value="new">New speaker</option>{/if}
                </select>
              </span>
              {#if tooFast(l)}<span class="fast" title="Too much text for the time it is on screen">Fast</span>{/if}
            </div>
            <div class="texts">
              <textarea
                class="target" data-field="target" lang="zh-CN" rows="2" value={l.target} aria-label="Translation" placeholder="Translation" spellcheck="false"
                onfocus={() => session.lineId !== l.id && session.selectLine(l)}
                oninput={(e) => { remember(e); session.edit(updateLine(session.doc, l.id, { target: e.currentTarget.value }), `target:${l.id}`); }}
                onkeyup={remember} onclick={remember} onkeydown={(e) => next(e, l)}
              ></textarea>
              <input
                class="source" data-field="source" lang="ja" value={l.source} aria-label="Original" placeholder="Original" spellcheck="false"
                onfocus={() => session.lineId !== l.id && session.selectLine(l)}
                oninput={(e) => session.edit(updateLine(session.doc, l.id, { source: e.currentTarget.value }), `source:${l.id}`)}
                onkeydown={(e) => next(e, l)}
              />
            </div>
          </div>
        {/each}
      </div>
    </div>
  {:else}
    <div class="panel-body">
      <p>No subtitles yet.</p>
      <div><button class="btn" onclick={() => (session.tab = "clips")}>Go to Clips</button></div>
    </div>
  {/if}
</div>

<style>
  .tools, .missing { display: flex; align-items: center; gap: 6px; padding: 8px 12px; border-bottom: 1px solid var(--hair); }
  .missing { background: var(--lilac-soft); }
  .list { flex: 1; min-height: 0; overflow-y: auto; }
  .line { position: absolute; left: 0; right: 0; display: flex; gap: 6px; padding: 6px 10px 6px 6px; border-bottom: 1px solid var(--hair); border-left: 4px solid transparent; }
  .line.shown { border-left-color: var(--orange); }
  .line.selected { background: var(--aqua-soft); }
  .when { display: grid; grid-template-columns: auto auto; align-content: start; justify-items: start; column-gap: 6px; }
  .who { grid-column: 1; border-left: 6px solid var(--speaker); margin-left: 6px; }
  .who select { width: 104px; height: 24px; font-size: 12px; border: 1px solid transparent; background: transparent; text-overflow: ellipsis; }
  .who select:hover { border-color: var(--hair); }
  .who option { background: var(--surface); }
  .fast { grid-column: 2; align-self: center; font-size: 11px; font-weight: 700; color: var(--orange-ink); padding-left: 6px; }
  .texts { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 2px; }
  textarea, .source { width: 100%; background: transparent; border: 1px solid transparent; padding: 2px 6px; user-select: text; }
  textarea { resize: none; height: 48px; font-size: 15px; line-height: 21px; }
  .source { font-size: 12.5px; color: var(--ink-2); height: 26px; text-overflow: ellipsis; }
  textarea:hover, .source:hover { border-color: var(--hair); }
  textarea:focus, .source:focus { background: var(--surface); outline: 2px solid var(--orange); outline-offset: -1px; }
</style>
