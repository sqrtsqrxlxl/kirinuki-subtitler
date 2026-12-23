<script lang="ts">
  import { app } from "../lib/app.svelte";
  import { ANCHOR, anchorOf, linesAt, sourceOf, styleOf, updateLine, updateSource, updateStyle } from "../lib/edit";
  import { emShare } from "../lib/fonts";
  import { chain, place } from "../lib/layout";
  import type { Session } from "../lib/session.svelte";
  import { formatShort } from "../lib/time";
  import type { Doc, Line, Media, Place, Pos, TextStyle } from "../lib/types";
  import Icon from "./Icon.svelte";

  let { session, media }: { session: Session; media: Media } = $props();
  let video: HTMLVideoElement;
  let boxW = $state(0);
  let boxH = $state(0);
  let volume = $state(1);
  let muted = $state(false);

  const src = $derived(`${app.settings!.mediaUrl}/${session.id}/preview?v=${session.previewVersion}`);
  // The picture's size inside the available space.
  const fit = $derived(Math.min(boxW / media.width, boxH / media.height));
  const w = $derived(media.width * fit);
  const h = $derived(media.height * fit);

  // Same layout units as the exported file: the short side is 1080.
  const unit = $derived(Math.min(w, h) / 1080);

  // ---- subtitles

  /** One block of text on the picture. The original is a block of its own only when it has its own place. */
  interface Block { key: string; line: Line; part: "target" | "source"; to: Place; texts: [TextStyle, string][]; visible: boolean }

  const shown = $derived(linesAt(session.doc.lines, session.time));
  // Lines that already left the screen can still decide where the shown ones are. They are
  // laid out too, but not visible.
  const blocks = $derived(
    chain(session.doc.lines, shown).flatMap((line): Block[] => {
      const style = styleOf(session.doc, line), source = sourceOf(style);
      const visible = shown.includes(line) && !session.hidden.has(line.speaker ?? "");
      const target = line.target.trim(), original = style.bilingual ? line.source.trim() : "";
      const main: [TextStyle, string][] = target ? [[style, target]] : [];
      const apart: [TextStyle, string][] = original ? [[source, original]] : [];
      const block = (part: "target" | "source", to: Place, texts: [TextStyle, string][]): Block[] =>
        texts.length ? [{ key: part === "target" ? line.id : `${line.id}:source`, line, part, to, texts, visible }] : [];
      const at = { ...style, pos: line.pos ?? style.pos };
      return source.place ? [...block("target", at, main), ...block("source", source.place, apart)] : block("target", at, [...main, ...apart]);
    }),
  );
  const anchorX = (to: Place) => anchorOf(to) * w;

  const elements: Record<string, HTMLElement | null> = $state({});
  let tops = $state.raw(new Map<string, number>());
  $effect(() => {
    void w;
    tops = place(
      blocks.flatMap(({ key, line, to }) => {
        const el = elements[key];
        return el ? [{ key, line, left: anchorX(to) - ANCHOR[to.align] * el.offsetWidth, width: el.offsetWidth, height: el.offsetHeight, row: to.row, margin: to.margin * unit, free: !!to.pos }] : [];
      }),
      h,
    );
  });

  const css = (t: TextStyle) =>
    `color:${t.color};font-family:${JSON.stringify(t.font)};font-weight:${t.weight};font-size:${t.size * unit * emShare(t.font, t.weight)}px;line-height:${t.size * unit}px;-webkit-text-stroke:${t.outlineWidth * 2 * unit}px ${t.outlineColor}` +
    (t.shadow ? `;filter:drop-shadow(${t.shadow * unit}px ${t.shadow * unit}px 0 #000)` : "");

  // Dragging a subtitle moves everything its speaker says; with Shift, only this line.
  // Dragging a corner makes the text bigger or smaller.
  interface Drag { block: Block; x: number; y: number; from: Pos; moved: boolean; corner?: { x: number; y: number; reach: number; doc: Doc } }
  let drag: Drag | null = null;
  let centred = $state(false);

  function grab(e: PointerEvent, block: Block) {
    if (e.button !== 0) return;
    const el = e.currentTarget as HTMLElement;
    el.setPointerCapture(e.pointerId);
    const box = el.getBoundingClientRect(), picture = el.parentElement!.getBoundingClientRect();
    const corner = (e.target as HTMLElement).classList.contains("corner");
    session.selectLine(block.line, false);
    session.seal();
    const from = { x: (box.left + box.width * ANCHOR[block.to.align] - picture.left) / w, y: (box.top + box.height / 2 - picture.top) / h };
    const middle = { x: box.left + box.width / 2, y: box.top + box.height / 2 };
    drag = {
      block, x: e.clientX, y: e.clientY, from, moved: false,
      corner: corner ? { ...middle, reach: Math.hypot(e.clientX - middle.x, e.clientY - middle.y), doc: session.doc } : undefined,
    };
  }
  function move(e: PointerEvent) {
    if (!drag) return;
    const [dx, dy] = [e.clientX - drag.x, e.clientY - drag.y];
    if (!drag.moved && Math.hypot(dx, dy) < 4) return;
    drag.moved = true;
    const { line, part, to } = drag.block;
    if (drag.corner) {
      const { x, y, reach, doc } = drag.corner;
      const style = styleOf(doc, line), source = sourceOf(style);
      const sized = (size: number) => Math.round(Math.min(160, Math.max(20, (size * Math.hypot(e.clientX - x, e.clientY - y)) / reach)));
      const next = part === "source"
        ? updateSource(doc, line.speaker, { size: sized(source.size) })
        : updateStyle(doc, line.speaker, { size: sized(style.size), ...(style.source && !source.place && { source: { ...source, size: sized(source.size) } }) });
      return session.edit(next, `resize:${line.id}`);
    }
    const share = (v: number) => Math.round(Math.min(1, Math.max(0, v)) * 1000) / 1000;
    const pos = { x: share(drag.from.x + dx / w), y: share(drag.from.y + dy / h) };
    centred = to.align === "center" && Math.abs(pos.x - 0.5) * w < 6;
    if (centred) pos.x = 0.5;
    const doc = part === "source" ? updateSource(session.doc, line.speaker, { place: { ...to, pos } })
      : line.pos || e.shiftKey ? updateLine(session.doc, line.id, { pos })
      : updateStyle(session.doc, line.speaker, { pos });
    session.edit(doc, `place:${drag.block.key}`);
  }
  function drop() {
    if (drag?.moved) session.seal();
    drag = null;
    centred = false;
  }

  // ---- playing

  $effect(() => {
    session.video = video;
    return () => (session.video = null);
  });

  // Follow playback frame by frame; the browser's own event fires only 4 times a second.
  $effect(() => {
    if (!session.playing) return;
    let frame = requestAnimationFrame(function next() {
      session.tick();
      frame = requestAnimationFrame(next);
    });
    return () => cancelAnimationFrame(frame);
  });

  let converted = false;
  async function unplayable() {
    if (converted || !video.error) return;
    converted = true;
    session.playing = false;
    // The player can't show this file after all: make a copy that it can.
    await session.prepare(true);
  }
</script>

<section class="panel" aria-label="Video">
  <div class="stage" bind:clientWidth={boxW} bind:clientHeight={boxH}>
    <div class="picture" style:width="{w}px" style:height="{h}px">
      <!-- svelte-ignore a11y_media_has_caption -->
      <video
        bind:this={video}
        {src}
        bind:volume bind:muted
        preload="auto"
        onclick={() => session.togglePause()}
        onplay={() => (session.playing = true)}
        onpause={() => session.paused()}
        onloadedmetadata={() => (video.currentTime = session.time)}
        onerror={unplayable}
      ></video>
      {#each blocks as block (block.key)}
        {const { key, line, to, texts, visible } = $derived(block)}
        {const selected = $derived(line.id === session.lineId && !session.playing)}
        <!-- The same can be done with the fields on the Style screen. -->
        <!-- svelte-ignore a11y_no_static_element_interactions -->
        <div
          bind:this={elements[key]}
          class={["subtitle", { selected }]}
          data-subtitle={visible ? key : undefined}
          style:visibility={visible ? "visible" : "hidden"}
          style:text-align={to.align}
          style:max-width="{w * 0.9}px"
          style:left="{anchorX(to)}px"
          style:transform="translate({-100 * ANCHOR[to.align]}%, {to.pos ? -50 : 0}%)"
          style:top="{to.pos ? to.pos.y * h : (tops.get(key) ?? 0)}px"
          onpointerdown={(e) => grab(e, block)} onpointermove={move} onpointerup={drop} onpointercancel={drop}
        >
          {#each texts as [look, text], i (i)}<div class="text" style={css(look)}>{text}</div>{/each}
          {#if selected && session.tab === "style"}<i class="corner"></i><i class="corner"></i><i class="corner"></i><i class="corner"></i>{/if}
        </div>
      {/each}
      {#if centred}<div class="guide"></div>{/if}
    </div>
  </div>
  <div class="track">
    {#each session.doc.clips as c (c.id)}<i style:left="{(c.start / media.duration) * 100}%" style:width="{((c.end - c.start) / media.duration) * 100}%"></i>{/each}
    <div class="done" style:width="{(session.time / media.duration) * 100}%"></div>
    <input
      class="scrub" type="range" min="0" max={media.duration} step="any" value={session.time} aria-label="Playback position" tabindex="-1"
      oninput={(e) => session.scrub(Number(e.currentTarget.value))} onchange={(e) => e.currentTarget.blur()}
    />
  </div>
  <div class="controls">
    <span class="now">{formatShort(session.time, session.fps)}</span>
    <div class="buttons">
      <button class="btn icon" onclick={() => session.seek(session.time - 5)} aria-label="Back 5 seconds" title="Back 5 seconds (←)"><Icon name="previous" /></button>
      <button class="btn icon" onclick={() => session.replay()} aria-label="Play again" title="Play again"><Icon name="replay" /></button>
      <button class={["btn icon primary play", { playing: session.playing }]} onclick={() => session.togglePause()} aria-label={session.playing ? "Pause" : "Play"} title={session.playing ? "Pause (K)" : "Play (Space)"}><Icon name={session.playing ? "pause" : "play"} /></button>
      <button class="btn icon" onclick={() => session.seek(session.time + 5)} aria-label="Forward 5 seconds" title="Forward 5 seconds (→)"><Icon name="next" /></button>
    </div>
    <span class="end">
      <span class="volume">
        <input type="range" min="0" max="1" step="0.05" bind:value={volume} oninput={() => (muted = false)} aria-label="Volume" style:--done="{(muted ? 0 : volume) * 100}%" />
        <button onclick={() => (muted = !muted)} aria-label={muted ? "Sound on" : "Sound off"} title={muted ? "Sound on" : "Sound off"}><Icon name={muted || !volume ? "muted" : "sound"} /></button>
      </span>
      {formatShort(media.duration, session.fps)}
    </span>
  </div>
</section>

<style>
  .stage { position: relative; flex: 1; min-height: 0; background: var(--stage); display: grid; place-items: center; overflow: hidden; }
  .picture { position: relative; overflow: hidden; }
  video { width: 100%; height: 100%; display: block; object-fit: fill; }
  .subtitle { position: absolute; width: max-content; text-wrap: balance; cursor: move; touch-action: none; }
  .text { white-space: pre-wrap; paint-order: stroke fill; -webkit-text-stroke-linejoin: round; stroke-linejoin: round; }
  .subtitle:hover { outline: 1px dashed rgb(255 255 255 / 0.7); }
  .subtitle.selected { outline: 1px solid #fff; box-shadow: 0 0 0 2px rgb(0 0 0 / 0.5); }
  .corner { position: absolute; width: 9px; height: 9px; background: #fff; border: 1px solid #000; }
  .corner:nth-last-child(1) { left: -5px; top: -5px; cursor: nwse-resize; }
  .corner:nth-last-child(2) { right: -5px; top: -5px; cursor: nesw-resize; }
  .corner:nth-last-child(3) { left: -5px; bottom: -5px; cursor: nesw-resize; }
  .corner:nth-last-child(4) { right: -5px; bottom: -5px; cursor: nwse-resize; }
  .guide { position: absolute; left: 50%; top: 0; bottom: 0; width: 1px; background: var(--aqua); pointer-events: none; }

  /* The bar with the clips on it. The real slider lies over it, and only its handle shows. */
  .track { position: relative; flex: none; height: 14px; background: linear-gradient(var(--line), var(--line)) 0 0 / 100% 4px no-repeat; }
  .track i, .done { position: absolute; top: 0; height: 4px; }
  .track i { min-width: 2px; background: var(--aqua); opacity: 0.6; }
  .done { background: var(--orange); box-shadow: 0 0 calc(6px * var(--glow)) var(--orange); }
  .scrub { position: absolute; left: -6px; top: -6px; width: calc(100% + 12px); background: none; }
  .scrub::-webkit-slider-thumb { width: 12px; height: 12px; background: var(--orange); border: 2px solid var(--panel); }

  .controls { position: relative; flex: none; display: flex; align-items: center; justify-content: space-between; height: 41px; padding: 0 12px 5px; }
  .now { font-size: 16px; font-weight: 600; }
  .buttons { position: absolute; left: 50%; transform: translateX(-50%); display: flex; align-items: center; gap: 8px; }
  .play { width: 34px; height: 34px; border-radius: 50%; padding-left: 2px; }
  .play.playing { padding-left: 0; }
  .end { display: flex; align-items: center; gap: 8px; color: var(--ink-3); font-weight: 500; }
  .volume { position: relative; display: flex; }
  .volume button { display: grid; place-items: center; width: 24px; height: 24px; padding: 0; border: 0; border-radius: 3px; background: none; color: var(--ink-3); }
  .volume button:hover { color: var(--ink); }
  /* Comes up over the button. */
  .volume input { position: absolute; left: 4px; bottom: 28px; width: 84px; transform: rotate(-90deg); transform-origin: 8px 8px; opacity: 0; pointer-events: none; transition: opacity 0.1s; }
  .volume:hover input, .volume:focus-within input { opacity: 1; pointer-events: auto; }
  .volume::before { content: ""; position: absolute; left: -2px; bottom: 24px; width: 28px; height: 100px; background: var(--panel); border: 1px solid var(--line); border-radius: var(--radius); box-shadow: var(--panel-shadow); opacity: 0; pointer-events: none; transition: opacity 0.1s; }
  .volume:hover::before, .volume:focus-within::before { opacity: 1; pointer-events: auto; }
</style>
