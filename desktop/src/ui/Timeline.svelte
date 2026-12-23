<script lang="ts">
  import { MIN_CLIP, MIN_LINE, updateClip, updateLine } from "../lib/edit";
  import type { Session } from "../lib/session.svelte";
  import { formatTime } from "../lib/time";

  let { session }: { session: Session } = $props();

  // Strips from top to bottom.
  const RULER = 20, CLIPS = 24, WAVE = 84, LINES = 44;
  const CLIPS_Y = RULER, WAVE_Y = CLIPS_Y + CLIPS, LINES_Y = WAVE_Y + WAVE, HEIGHT = LINES_Y + LINES;
  const PEAKS_PER_SECOND = 200, COARSE = 64, GRAB = 6;

  let canvas: HTMLCanvasElement;
  let width = $state(0);
  let zoom = $state(0); // pixels per second; 0 until the width is known
  let origin = $state(0); // time at the left edge
  let hoverY = 0;
  let dark = $state(0); // bumped when the colour scheme changes

  const fitZoom = $derived(width / Math.max(session.duration, 1));
  const view = $derived(width / (zoom || 1));
  const x = (t: number) => (t - origin) * zoom;
  const timeAt = (px: number) => Math.min(Math.max(0, origin + px / zoom), session.duration);
  const clampOrigin = (t: number) => Math.min(Math.max(0, t), Math.max(0, session.duration - view));

  // Loudest value of every 64 peaks, so zoomed-out drawing doesn't read millions of them.
  const coarse = $derived.by(() => {
    const p = session.peaks;
    const out = new Uint8Array(Math.ceil(p.length / COARSE));
    for (let i = 0; i < p.length; i++) if (p[i]! > out[(i / COARSE) | 0]!) out[(i / COARSE) | 0] = p[i]!;
    return out;
  });

  $effect(() => {
    if (width && !zoom) zoom = Math.max(fitZoom, Math.min(60, width / 60));
  });

  function zoomBy(factor: number, px = session.time >= origin && session.time <= origin + view ? x(session.time) : width / 2) {
    const t = timeAt(px);
    zoom = Math.min(Math.max(fitZoom, zoom * factor), 600);
    origin = clampOrigin(t - px / zoom);
  }

  function showTime(t: number) {
    if (t < origin || t > origin + view) origin = clampOrigin(t - view * 0.1);
  }
  let drag: Drag | null = null;
  $effect(() => {
    const t = session.time;
    if (zoom && !drag) showTime(t);
  });

  // ---- drawing

  const colour = (name: string) => getComputedStyle(canvas).getPropertyValue(name).trim();
  $effect(() => {
    const media = matchMedia("(prefers-color-scheme: dark)");
    const change = () => dark++;
    media.addEventListener("change", change);
    return () => media.removeEventListener("change", change);
  });
  const palette = $derived.by(() => {
    void dark;
    if (!width) return null;
    const names = ["surface", "lilac-soft", "ink", "ink-2", "hair", "violet", "lilac", "orange", "aqua", "aqua-soft"] as const;
    return Object.fromEntries(names.map((n) => [n, colour(`--${n}`)])) as Record<(typeof names)[number], string>;
  });

  function rulerStep(): number {
    return [0.1, 0.25, 0.5, 1, 2, 5, 10, 15, 30, 60, 120, 300, 600, 1800, 3600].find((s) => s * zoom >= 80) ?? 7200;
  }

  function label(g: CanvasRenderingContext2D, text: string, left: number, right: number, y: number) {
    const from = Math.max(left, 0) + 5;
    const room = Math.min(right, width) - from - 4;
    if (room < 12 || !text) return;
    g.save();
    g.beginPath();
    g.rect(from, y - 12, room, 24);
    g.clip();
    g.fillText(text, from, y);
    g.restore();
  }

  $effect(() => {
    const c = palette;
    if (!c || !zoom) return;
    const ratio = devicePixelRatio;
    canvas.width = Math.round(width * ratio);
    canvas.height = Math.round(HEIGHT * ratio);
    const g = canvas.getContext("2d")!;
    g.scale(ratio, ratio);
    g.textBaseline = "middle";
    const end = origin + view;

    g.fillStyle = c.surface;
    g.fillRect(0, 0, width, HEIGHT);
    g.fillStyle = c["lilac-soft"];
    g.fillRect(0, WAVE_Y, width, WAVE);

    // Clips: a labelled bar, and a tint down through the waveform.
    for (const [i, clip] of session.doc.clips.entries()) {
      if (clip.end < origin || clip.start > end) continue;
      const [a, b] = [x(clip.start), x(clip.end)];
      g.fillStyle = c["aqua-soft"];
      g.fillRect(a, WAVE_Y, b - a, WAVE);
      g.fillStyle = clip.id === session.clipId ? c.aqua : c.lilac;
      g.fillRect(a, CLIPS_Y + 2, Math.max(2, b - a), CLIPS - 4);
      g.fillStyle = clip.id === session.clipId ? "#221a3e" : c.ink;
      g.font = "600 12px " + colour("--grot");
      label(g, clip.title || `Clip ${i + 1}`, a, b, CLIPS_Y + CLIPS / 2);
    }
    const marking = drag?.kind === "new" ? [drag.from, drag.to] : session.markIn !== null ? [session.markIn, session.time] : null;
    if (marking) {
      const [a, b] = [x(Math.min(marking[0]!, marking[1]!)), x(Math.max(marking[0]!, marking[1]!))];
      g.fillStyle = c.orange;
      g.fillRect(a, CLIPS_Y + 2, Math.max(2, b - a), CLIPS - 4);
    }

    // Waveform
    const fine = PEAKS_PER_SECOND / zoom < COARSE;
    const data = fine ? session.peaks : coarse;
    const perPixel = PEAKS_PER_SECOND / zoom / (fine ? 1 : COARSE);
    const offset = origin * (PEAKS_PER_SECOND / (fine ? 1 : COARSE));
    g.fillStyle = c.violet;
    for (let px = 0; px < width; px++) {
      const from = Math.floor(offset + px * perPixel);
      const to = Math.max(from + 1, Math.floor(offset + (px + 1) * perPixel));
      let peak = 0;
      for (let i = from; i < to && i < data.length; i++) if (data[i]! > peak) peak = data[i]!;
      const h = Math.max(1, Math.sqrt(peak / 255) * (WAVE - 10));
      g.fillRect(px, WAVE_Y + (WAVE - h) / 2, 1, h);
    }

    // Subtitle lines sit right under the sound they belong to.
    g.font = "13px " + colour("--grot");
    for (const l of session.doc.lines) {
      if (l.end < origin) continue;
      if (l.start > end) break;
      const [a, b] = [x(l.start), x(l.end)];
      const selected = l.id === session.lineId;
      if (selected) {
        g.globalAlpha = 0.25;
        g.fillStyle = c.aqua;
        g.fillRect(a, WAVE_Y, b - a, WAVE);
        g.globalAlpha = 1;
      }
      g.fillStyle = selected ? c.aqua : c.surface;
      g.fillRect(a, LINES_Y + 4, Math.max(2, b - a), LINES - 8);
      g.strokeStyle = selected ? c.ink : c["ink-2"];
      if (b - a > 3) g.strokeRect(a + 0.5, LINES_Y + 4.5, b - a - 1, LINES - 9);
      g.fillStyle = selected ? "#221a3e" : c.ink;
      label(g, (l.target || l.source).replace(/\s+/g, " "), a, b, LINES_Y + LINES / 2);
    }

    // Ruler
    g.font = "11px " + colour("--mono");
    const step = rulerStep();
    for (let n = Math.floor(origin / step); n * step <= end; n++) {
      const px = Math.round(x(n * step)) + 0.5;
      g.fillStyle = c.hair;
      g.fillRect(px, 0, 1, RULER);
      g.fillStyle = c["ink-2"];
      g.fillText(formatTime(n * step, step < 1 ? 2 : 0), px + 4, RULER / 2);
    }
    g.fillStyle = c.hair;
    for (const y of [RULER, WAVE_Y, LINES_Y]) g.fillRect(0, y - 0.5, width, 1);

    const head = x(session.time);
    g.fillStyle = c.orange;
    g.fillRect(head - 1, 0, 2, HEIGHT);
  });

  // ---- mouse

  type Edge = "start" | "end" | "both";
  type Drag =
    | { kind: "seek" }
    | { kind: "new"; from: number; to: number }
    | { kind: "line" | "clip"; id: string; edge: Edge; grab: number; start: number; end: number; moved: boolean };

  /** What is under the pointer: an edge wins over the middle, a selected item over its neighbours. */
  function hit(px: number, y: number): { kind: "line" | "clip"; id: string; edge: Edge } | null {
    const kind = y >= LINES_Y ? "line" : y >= CLIPS_Y && y < WAVE_Y ? "clip" : null;
    if (!kind) return null;
    const items = kind === "line" ? session.doc.lines : session.doc.clips;
    const current = kind === "line" ? session.lineId : session.clipId;
    let best: { kind: "line" | "clip"; id: string; edge: Edge } | null = null;
    let score = Infinity;
    for (const it of items) {
      const [a, b] = [x(it.start), x(it.end)];
      if (px < a - GRAB || px > b + GRAB) continue;
      const grab = Math.min(GRAB, (b - a) / 4);
      const edge: Edge = px < a + grab ? "start" : px > b - grab ? "end" : "both";
      const inside = px >= a && px <= b;
      const s = (it.id === current ? 0 : 2) + (inside ? 0 : 1);
      if (s < score) {
        score = s;
        best = { kind, id: it.id, edge };
      }
    }
    return best;
  }

  function cursor(e: PointerEvent) {
    hoverY = e.offsetY;
    const h = hit(e.offsetX, hoverY);
    canvas.style.cursor = h ? (h.edge === "both" ? "grab" : "ew-resize") : hoverY >= CLIPS_Y && hoverY < WAVE_Y ? "crosshair" : "default";
  }

  let seekTo: number | null = null;
  function seekSoon(t: number) {
    // One seek per frame is as fast as the picture can follow.
    if (seekTo === null) requestAnimationFrame(() => { session.seek(seekTo!); seekTo = null; });
    seekTo = t;
  }

  function down(e: PointerEvent) {
    if (e.button !== 0) return;
    canvas.setPointerCapture(e.pointerId);
    (document.activeElement as HTMLElement | null)?.blur();
    const t = timeAt(e.offsetX);
    const h = hit(e.offsetX, e.offsetY);
    if (h) {
      const it = (h.kind === "line" ? session.doc.lines : session.doc.clips).find((i) => i.id === h.id)!;
      if (h.kind === "line") session.selectLine(session.doc.lines.find((l) => l.id === h.id)!, false);
      else session.clipId = h.id;
      session.tab = h.kind === "line" ? (session.tab === "style" ? "style" : "subtitles") : "clips";
      session.seal();
      drag = { ...h, grab: t, start: it.start, end: it.end, moved: false };
    } else if (e.offsetY >= CLIPS_Y && e.offsetY < WAVE_Y) {
      drag = { kind: "new", from: t, to: t };
    } else {
      drag = { kind: "seek" };
      session.seek(t);
    }
  }

  function move(e: PointerEvent) {
    if (!drag) return cursor(e);
    const t = timeAt(e.offsetX);
    if (drag.kind === "seek") return seekSoon(t);
    if (drag.kind === "new") {
      drag.to = t;
      session.time = t; // redraws, and shows where the clip will end
      return;
    }
    const by = t - drag.grab;
    if (!drag.moved && Math.abs(by * zoom) < 3) return;
    drag.moved = true;
    const min = drag.kind === "line" ? MIN_LINE : MIN_CLIP;
    let { start, end } = drag;
    if (drag.edge === "start") start = Math.min(Math.max(0, snap(start + by, drag.id)), end - min);
    else if (drag.edge === "end") end = Math.max(Math.min(session.duration, snap(end + by, drag.id)), start + min);
    else {
      const shift = Math.min(Math.max(by, -start), session.duration - end);
      [start, end] = [start + shift, end + shift];
    }
    const update = drag.kind === "line" ? updateLine : updateClip;
    session.edit(update(session.doc, drag.id, { start, end }), `drag:${drag.id}`);
  }

  function up(e: PointerEvent) {
    const d = drag;
    drag = null;
    if (!d) return;
    if (d.kind === "new") {
      if (Math.abs(d.to - d.from) * zoom < 4) session.seek(d.from);
      else {
        session.addClip({ start: Math.min(d.from, d.to), end: Math.max(d.from, d.to) });
        session.seek(d.from);
        session.tab = "clips";
      }
    } else if (d.kind !== "seek") {
      if (!d.moved) session.seek(d.kind === "line" ? d.start : timeAt(e.offsetX));
      session.seal();
    }
  }

  /** Stick to nearby line edges and the playhead. */
  function snap(t: number, id: string): number {
    const near = [session.time, ...session.doc.lines.flatMap((l) => (l.id === id ? [] : [l.start, l.end]))];
    let best = t, gap = 6 / zoom;
    for (const n of near) if (Math.abs(n - t) < gap) [best, gap] = [n, Math.abs(n - t)];
    return best;
  }

  function wheel(e: WheelEvent) {
    e.preventDefault();
    if (e.ctrlKey) zoomBy(Math.exp(-e.deltaY * 0.002), e.offsetX);
    else origin = clampOrigin(origin + ((e.deltaX || e.deltaY) * 0.7) / zoom);
  }
</script>

<section class="timeline">
  <div class="bar">
    <span class="eyebrow">Timeline</span>
    <span class="grow"></span>
    <button class="btn bare" onclick={() => zoomBy(1 / 1.6)} aria-label="Zoom out">−</button>
    <button class="btn bare" onclick={() => { zoom = fitZoom; origin = 0; }}>Whole video</button>
    <button class="btn bare" onclick={() => zoomBy(1.6)} aria-label="Zoom in">+</button>
  </div>
  <div class="area" bind:clientWidth={width} style:height="{HEIGHT}px">
    <canvas
      bind:this={canvas} style:width="{width}px" style:height="{HEIGHT}px"
      onpointerdown={down} onpointermove={move} onpointerup={up} onpointercancel={up}
      onwheel={wheel}
    ></canvas>
  </div>
</section>

<style>
  .timeline { border-top: 1px solid var(--ink); background: var(--surface); }
  .bar { display: flex; align-items: center; padding: 2px 12px; border-bottom: 1px solid var(--hair); }
  .area { overflow: hidden; }
  canvas { display: block; touch-action: none; }
</style>
