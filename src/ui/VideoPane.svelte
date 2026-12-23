<script lang="ts">
  import { app } from "../lib/app.svelte";
  import { linesAt, styleOf, updateLine, updateStyle } from "../lib/edit";
  import { emShare } from "../lib/fonts";
  import { chain, place } from "../lib/layout";
  import type { Session } from "../lib/session.svelte";
  import { formatFrames } from "../lib/time";
  import type { Align, Line, Media, Pos, Style } from "../lib/types";

  let { session, media }: { session: Session; media: Media } = $props();
  let video: HTMLVideoElement;
  let boxW = $state(0);
  let boxH = $state(0);
  let volume = $state(1);

  const src = $derived(`${app.settings!.mediaUrl}/${session.id}/preview?v=${session.previewVersion}`);
  // The picture's size inside the available space.
  const fit = $derived(Math.min(boxW / media.width, boxH / media.height));
  const w = $derived(media.width * fit);
  const h = $derived(media.height * fit);

  // Same layout units as the exported file: the short side is 1080.
  const unit = $derived(Math.min(w, h) / 1080);

  // ---- subtitles

  function texts(l: Line, style: Style): [string, string] {
    const target = l.target.trim(), source = style.bilingual ? l.source.trim() : "";
    return target ? [target, source] : [source, ""];
  }
  const shown = $derived(linesAt(session.doc.lines, session.time));
  // Lines that already left the screen can still decide where the shown ones are. They are
  // laid out too, but not visible.
  const boxes = $derived(
    chain(session.doc.lines, shown).flatMap((line) => {
      const style = styleOf(session.doc, line);
      const [main, second] = texts(line, style);
      return main ? [{ line, style, main, second, pos: line.pos ?? style.pos, visible: shown.includes(line) }] : [];
    }),
  );
  /** Which part of a text's width its place refers to. */
  const ANCHOR: Record<Align, number> = { left: 0, center: 0.5, right: 1 };
  const anchorX = (style: Style, pos: Pos | undefined) => (pos ? pos.x : 0.05 + 0.9 * ANCHOR[style.align]) * w;

  const elements: Record<string, HTMLElement | null> = $state({});
  let tops = $state.raw(new Map<string, number>());
  $effect(() => {
    void w;
    tops = place(
      boxes.flatMap(({ line, style, pos }) => {
        const el = elements[line.id];
        return el ? [{ line, left: anchorX(style, pos) - ANCHOR[style.align] * el.offsetWidth, width: el.offsetWidth, height: el.offsetHeight, top: style.top, margin: style.margin * unit, free: !!pos }] : [];
      }),
      h,
    );
  });

  const css = (style: Style, size: number) =>
    `font-size:${size * unit * emShare(style.font, style.weight)}px;line-height:${size * unit}px;-webkit-text-stroke:${style.outlineWidth * 2 * unit}px ${style.outlineColor}`;

  // Dragging a subtitle moves everything its speaker says; with Shift, only this line.
  let drag: { line: Line; x: number; y: number; from: Pos; centre: boolean; moved: boolean } | null = null;
  let centred = $state(false);

  function grab(e: PointerEvent, line: Line, align: Align) {
    if (e.button !== 0) return;
    const el = e.currentTarget as HTMLElement;
    el.setPointerCapture(e.pointerId);
    const box = el.getBoundingClientRect(), picture = el.parentElement!.getBoundingClientRect();
    session.selectLine(line, false);
    session.seal();
    const from = { x: (box.left + box.width * ANCHOR[align] - picture.left) / w, y: (box.top + box.height / 2 - picture.top) / h };
    drag = { line, x: e.clientX, y: e.clientY, from, centre: align === "center", moved: false };
  }
  function move(e: PointerEvent) {
    if (!drag) return;
    const [dx, dy] = [e.clientX - drag.x, e.clientY - drag.y];
    if (!drag.moved && Math.hypot(dx, dy) < 4) return;
    drag.moved = true;
    const share = (v: number) => Math.round(Math.min(1, Math.max(0, v)) * 1000) / 1000;
    const pos = { x: share(drag.from.x + dx / w), y: share(drag.from.y + dy / h) };
    centred = drag.centre && Math.abs(pos.x - 0.5) * w < 6;
    if (centred) pos.x = 0.5;
    const { line } = drag;
    const doc = line.pos || e.shiftKey ? updateLine(session.doc, line.id, { pos }) : updateStyle(session.doc, line.speaker, { pos });
    session.edit(doc, `place:${line.id}`);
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

<section class="pane">
  <div class="stage" bind:clientWidth={boxW} bind:clientHeight={boxH}>
    <div class="picture" style:width="{w}px" style:height="{h}px">
      <!-- svelte-ignore a11y_media_has_caption -->
      <video
        bind:this={video}
        {src}
        bind:volume
        preload="auto"
        onclick={() => session.togglePause()}
        onplay={() => (session.playing = true)}
        onpause={() => session.paused()}
        onloadedmetadata={() => (video.currentTime = session.time)}
        onerror={unplayable}
      ></video>
      {#each boxes as { line, style, main, second, pos, visible } (line.id)}
        <!-- The same can be done with the sliders in the Style step. -->
        <!-- svelte-ignore a11y_no_static_element_interactions -->
        <div
          bind:this={elements[line.id]}
          class={["subtitle", { selected: line.id === session.lineId && !session.playing }]}
          data-subtitle={visible ? line.id : undefined}
          style:visibility={visible ? "visible" : "hidden"}
          style:color={style.color}
          style:font-family={JSON.stringify(style.font)}
          style:font-weight={style.weight}
          style:text-align={style.align}
          style:max-width="{w * 0.9}px"
          style:left="{anchorX(style, pos)}px"
          style:transform="translate({-100 * ANCHOR[style.align]}%, {pos ? -50 : 0}%)"
          style:top="{pos ? pos.y * h : (tops.get(line.id) ?? 0)}px"
          onpointerdown={(e) => grab(e, line, style.align)} onpointermove={move} onpointerup={drop} onpointercancel={drop}
        >
          <div style={css(style, style.size)}>{main}</div>
          {#if second}<div style={css(style, Math.round(style.size * 0.6))}>{second}</div>{/if}
        </div>
      {/each}
      {#if centred}<div class="guide"></div>{/if}
    </div>
  </div>
  <input
    class="scrub" type="range" min="0" max={media.duration} step="any" value={session.time} aria-label="Playback position" tabindex="-1"
    style:--done="{(session.time / media.duration) * 100}%"
    oninput={(e) => session.scrub(Number(e.currentTarget.value))} onchange={(e) => e.currentTarget.blur()}
  />
  <div class="controls">
    <button class="btn play" onclick={() => session.toggle()} title="Space">{session.playing ? "Stop" : "Play"}</button>
    <button class="btn" disabled={!session.playing} onclick={() => session.togglePause()} title="Shift+Space">Pause</button>
    <span class="mono">{formatFrames(session.time, session.fps)}</span>
    <span class="grow"></span>
    <label class="check quiet">Volume <input type="range" min="0" max="1" step="0.05" bind:value={volume} /></label>
  </div>
</section>

<style>
  .pane { display: flex; flex-direction: column; min-height: 0; min-width: 0; }
  .stage { flex: 1; min-height: 0; background: var(--well); display: grid; place-items: center; overflow: hidden; }
  .picture { position: relative; overflow: hidden; }
  video { width: 100%; height: 100%; display: block; object-fit: fill; }
  .subtitle {
    position: absolute; width: max-content; text-wrap: balance; cursor: move; touch-action: none;
    paint-order: stroke fill; -webkit-text-stroke-linejoin: round; stroke-linejoin: round;
  }
  .subtitle:hover { outline: 1px dashed var(--aqua); }
  .subtitle.selected { outline: 1px solid var(--aqua); }
  .subtitle div { white-space: pre-wrap; }
  .guide { position: absolute; left: 50%; top: 0; bottom: 0; width: 1px; background: var(--aqua); pointer-events: none; }
  .controls { display: flex; align-items: center; gap: 10px; padding: 8px 12px; background: var(--surface); border-top: 1px solid var(--hair); }
  .scrub { appearance: none; width: 100%; height: 14px; margin: 0; background: linear-gradient(var(--orange), var(--orange)) 0 50% / var(--done) 4px no-repeat, linear-gradient(var(--hair), var(--hair)) 0 50% / 100% 4px no-repeat, var(--surface); }
  .scrub::-webkit-slider-thumb { appearance: none; width: 4px; height: 14px; background: var(--orange); }
  .play { width: 64px; }
  .check { min-width: 0; }
  .check input { width: 72px; min-width: 0; accent-color: var(--violet); }
</style>
