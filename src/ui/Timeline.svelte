<script lang="ts">
  import { MIN_CLIP, MIN_LINE, speakerIndex, speakerName, updateClip, updateLine } from "../lib/edit";
  import type { Session } from "../lib/session.svelte";
  import { SAMPLE_RATE, Sound, ramp } from "../lib/sound";
  import { formatFrames, formatTime, frameAt, frameInSecond } from "../lib/time";

  let { session }: { session: Session } = $props();

  // Strips from top to bottom: ruler, clips, sound, then one track for each speaker.
  const RULER = 20, CLIPS = 24;
  const CLIPS_Y = RULER, SOUND_Y = CLIPS_Y + CLIPS;
  type Look = "both" | "wave" | "spectrogram";
  let look = $state<Look>((localStorage.soundLook as Look) || "both");
  // Lines without a speaker have a track on top, for as long as there are any.
  const speakerTracks = $derived.by(() => {
    const { speakers, lines } = session.doc;
    const nobody = !speakers.length || lines.some((l) => speakerIndex(session.doc, l) < 0);
    return [...(nobody ? [-1] : []), ...speakers.keys()];
  });
  // Cutting clips is about the sound alone, so there it takes over the room of the tracks.
  const cutting = $derived(session.tab === "clips");
  const tracks = $derived(cutting ? [] : speakerTracks);
  const trackH = $derived(speakerTracks.length === 1 ? 44 : speakerTracks.length < 5 ? 30 : 22);
  const extra = $derived(cutting ? speakerTracks.length * trackH : 0);
  const waveH = $derived({ both: 52 + Math.round(extra * 0.4), wave: 104 + extra, spectrogram: 0 }[look]);
  const spectrumH = $derived({ both: 84 + extra - Math.round(extra * 0.4), wave: 0, spectrogram: 112 + extra }[look]);
  const SPECTRUM_Y = $derived(SOUND_Y + waveH);
  const TRACKS_Y = $derived(SPECTRUM_Y + spectrumH);

  const HEIGHT = $derived(TRACKS_Y + tracks.length * trackH);
  const rowOf = $derived(new Map(session.doc.lines.map((l) => [l.id, tracks.indexOf(speakerIndex(session.doc, l))])));

  const PEAKS_PER_SECOND = 200, COARSE = 64, GRAB = 6;

  let canvas: HTMLCanvasElement;
  let width = $state(0);
  let zoom = $state(0); // pixels per second; 0 until the width is known
  let origin = $state(0); // time at the left edge
  let hoverY = 0;
  let dark = $state(0); // bumped when the colour scheme changes
  let arrived = $state(0); // bumped when a piece of sound does

  /** Far enough to see single frames, 60 pixels each. */
  const maxZoom = $derived(session.fps * 60);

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
    zoom = Math.min(Math.max(fitZoom, zoom * factor), maxZoom);
    origin = clampOrigin(t - px / zoom);
  }

  function showTime(t: number) {
    if (t < origin || t > origin + view) origin = clampOrigin(t - view * 0.1);
  }
  let drag: Drag | null = null;
  let landing = $state.raw<Landing | null>(null);
  let hovered = $state<string | null>(null);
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
    const names = ["surface", "lilac-soft", "ink", "ink-2", "hair", "violet", "lilac", "orange", "aqua", "aqua-soft", "sound-0", "sound-1", "sound-2", "sound-3"] as const;
    return Object.fromEntries(names.map((n) => [n, colour(`--${n}`)])) as Record<(typeof names)[number], string>;
  });

  const sound = $derived(palette && new Sound(session.id, ramp([0, 1, 2, 3].map((i) => palette![`sound-${i}` as "sound-0"])), () => arrived++));

  function rulerStep(): number {
    return [1, 2, 5, 10, 15, 30, 60, 120, 300, 600, 1800, 3600].find((s) => s * zoom >= 80) ?? 7200;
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
    if (!c || !zoom || !sound) return;
    void arrived;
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
    g.fillRect(0, SOUND_Y, width, waveH);
    g.fillStyle = c["sound-0"];
    g.fillRect(0, SPECTRUM_Y, width, spectrumH);

    // Clips: a labelled bar, and a tint down through the waveform.
    for (const [i, clip] of session.doc.clips.entries()) {
      if (clip.end < origin || clip.start > end) continue;
      const [a, b] = [x(clip.start), x(clip.end)];
      g.fillStyle = c["aqua-soft"];
      g.fillRect(a, SOUND_Y, b - a, waveH);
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

    if (waveH) drawWave(g, c.violet);
    if (spectrumH && session.media?.hasAudio) sound.drawSpectrogram(g, origin, zoom, session.duration, SPECTRUM_Y, width, spectrumH);

    // Each speaker's lines on a track of their own.
    g.fillStyle = c.hair;
    for (let i = 0; i < tracks.length; i++) g.fillRect(0, TRACKS_Y + i * trackH - 0.5, width, 1);
    g.font = "13px " + colour("--grot");
    for (const l of cutting ? [] : session.doc.lines) {
      if (l.end < origin) continue;
      if (l.start > end) break;
      const row = rowOf.get(l.id)!;
      const [a, b] = [x(l.start), x(l.end)];
      const [y, height, wide] = [TRACKS_Y + row * trackH + 3, trackH - 6, Math.max(2, b - a)];
      const selected = l.id === session.lineId;
      const mark = session.doc.speakers[tracks[row]!]?.color;
      if (selected) {
        g.globalAlpha = 0.22;
        g.fillStyle = c.aqua;
        g.fillRect(a, SOUND_Y, b - a, TRACKS_Y - SOUND_Y);
        g.globalAlpha = 1;
        g.fillRect(a, SOUND_Y, 1, TRACKS_Y - SOUND_Y);
        g.fillRect(b - 1, SOUND_Y, 1, TRACKS_Y - SOUND_Y);
      }
      g.fillStyle = selected ? c.aqua : c.surface;
      g.fillRect(a, y, wide, height);
      if (mark) {
        g.fillStyle = mark;
        g.globalAlpha = selected ? 0 : 0.18;
        g.fillRect(a, y, wide, height);
        g.globalAlpha = 1;
        g.fillRect(a, y, Math.min(4, wide), height);
      }
      g.strokeStyle = selected ? c.ink : (mark ?? c["ink-2"]);
      if (b - a > 3) g.strokeRect(a + 0.5, y + 0.5, b - a - 1, height - 1);
      g.fillStyle = selected ? "#221a3e" : c.ink;
      label(g, (l.target || l.source).replace(/\s+/g, " "), a + (mark ? 4 : 0), b, y + height / 2);
    }

    if (hovered && !landing) {
      const l = session.doc.lines.find((i) => i.id === hovered), clip = session.doc.clips.find((i) => i.id === hovered);
      if (l && !cutting) rim(g, l, TRACKS_Y + rowOf.get(l.id)! * trackH + 3, trackH - 6, c.ink);
      else if (clip) rim(g, clip, CLIPS_Y + 2, CLIPS - 4, c.ink);
    }
    if (landing) drawLanding(g, landing, c);

    // Ruler
    g.font = "11px " + colour("--mono");
    const { fps } = session;
    const mark = (t: number, text: string) => {
      const px = Math.round(x(t)) + 0.5;
      g.fillStyle = c.hair;
      g.fillRect(px, 0, 1, RULER);
      g.fillStyle = c["ink-2"];
      g.fillText(text, px + 4, RULER / 2);
    };
    // Up close, count frames within each second; further out, whole seconds.
    const every = [1, 2, 5, 10, 15].find((n) => (n / fps) * zoom >= 100);
    if (every && fps > every) {
      for (let n = frameAt(origin, fps); n / fps <= end; n++) {
        const f = frameInSecond(n / fps, fps);
        if (f % every === 0 && (f === 0 || fps - f >= every * 0.9)) mark(n / fps, formatFrames(n / fps, fps));
      }
    } else {
      const step = rulerStep();
      for (let n = Math.floor(origin / step); n * step <= end; n++) mark(n * step, formatTime(n * step));
    }
    // A tick for every frame, once there is room.
    if (zoom / fps >= 6) {
      g.fillStyle = c["ink-2"];
      for (let n = Math.ceil(origin * fps); n / fps <= end; n++) g.fillRect(Math.round(x(n / fps)), RULER - 5, 1, 5);
    }
    g.fillStyle = c.hair;
    for (const y of [RULER, SOUND_Y, SPECTRUM_Y]) g.fillRect(0, y - 0.5, width, 1);
  });

  function rim(g: CanvasRenderingContext2D, r: { start: number; end: number }, y: number, height: number, stroke: string) {
    g.strokeStyle = stroke;
    g.lineWidth = 2;
    g.strokeRect(x(r.start), y, Math.max(2, (r.end - r.start) * zoom), height);
    g.lineWidth = 1;
  }

  /** The dragged block as it would land: the place it leaves fades, the new one has a rim and a shadow. */
  function drawLanding(g: CanvasRenderingContext2D, to: Landing, c: NonNullable<typeof palette>) {
    const line = to.kind === "line";
    const [y, height] = line ? [TRACKS_Y + to.row * trackH + 3, trackH - 6] : [CLIPS_Y + 2, CLIPS - 4];
    const from = (line ? session.doc.lines : session.doc.clips).find((i) => i.id === to.id);
    if (!from) return;
    const oldY = line ? TRACKS_Y + rowOf.get(to.id)! * trackH + 3 : y;
    g.globalAlpha = 0.6;
    g.fillStyle = c.surface;
    g.fillRect(x(from.start), oldY, (from.end - from.start) * zoom, height);
    g.globalAlpha = 1;
    if (line) {
      g.globalAlpha = 0.35;
      g.fillStyle = c.lilac;
      g.fillRect(0, TRACKS_Y + to.row * trackH, width, trackH);
      g.globalAlpha = 1;
    }
    g.save();
    g.shadowColor = "rgb(13 9 24 / 0.5)";
    g.shadowBlur = 8;
    g.shadowOffsetY = 3;
    g.globalAlpha = 0.85;
    g.fillStyle = (line && session.doc.speakers[tracks[to.row]!]?.color) || c.aqua;
    g.fillRect(x(to.start), y, Math.max(2, (to.end - to.start) * zoom), height);
    g.restore();
    rim(g, to, y, height, c.orange);
    if (to.stuck !== null) {
      g.fillStyle = c.orange;
      for (let at = CLIPS_Y; at < HEIGHT; at += 6) g.fillRect(x(to.stuck), at, 1, 3);
    }
  }

  function drawWave(g: CanvasRenderingContext2D, fill: string) {
    g.fillStyle = fill;
    const bar = (px: number, loud: number) => {
      const h = Math.max(1, Math.sqrt(loud) * (waveH - 8));
      g.fillRect(px, SOUND_Y + (waveH - h) / 2, 1, h);
    };
    // Up close the peaks are too coarse, so read the sound itself.
    const close = zoom > PEAKS_PER_SECOND && session.media?.hasAudio ? sound!.samplesBetween(origin, Math.min(origin + view, session.duration)) : null;
    const fine = PEAKS_PER_SECOND / zoom < COARSE;
    const data = fine ? session.peaks : coarse;
    const perSecond = PEAKS_PER_SECOND / (fine ? 1 : COARSE);
    for (let px = 0; px < width; px++) {
      const [t0, t1] = [origin + px / zoom, origin + (px + 1) / zoom];
      if (close) {
        let loudest: number | null = null;
        for (let i = Math.floor(t0 * SAMPLE_RATE); i < t1 * SAMPLE_RATE; i++) {
          const v = close(i);
          if (v !== null) loudest = Math.max(loudest ?? 0, Math.abs(v));
        }
        if (loudest !== null) {
          bar(px, loudest / 32768);
          continue;
        }
      }
      const from = Math.floor(t0 * perSecond), to = Math.max(from + 1, Math.floor(t1 * perSecond));
      let peak = 0;
      for (let i = from; i < to && i < data.length; i++) if (data[i]! > peak) peak = data[i]!;
      bar(px, peak / 255);
    }
  }

  // ---- mouse

  type Edge = "start" | "end" | "both";
  type Drag =
    | { kind: "seek" }
    | { kind: "new"; from: number; to: number }
    | { kind: "line" | "clip"; id: string; edge: Edge; grab: number; start: number; end: number; row: number };
  /** Where a dragged block would go if let go now. */
  interface Landing { kind: "line" | "clip"; id: string; start: number; end: number; row: number; stuck: number | null }

  const rowAt = (y: number) => Math.min(tracks.length - 1, Math.max(0, Math.floor((y - TRACKS_Y) / trackH)));

  /** What is under the pointer: an edge wins over the middle, a selected item over its neighbours. */
  function hit(px: number, y: number): { kind: "line" | "clip"; id: string; edge: Edge } | null {
    if (y >= SOUND_Y && y < TRACKS_Y) {
      // The edges of the selected line, or clip, can be pulled right on the sound.
      const l = cutting ? session.doc.clips.find((c) => c.id === session.clipId) : session.line;
      if (!l) return null;
      const [a, b] = [Math.abs(px - x(l.start)), Math.abs(px - x(l.end))];
      return Math.min(a, b) > GRAB - 1 ? null : { kind: cutting ? "clip" : "line", id: l.id, edge: a < b ? "start" : "end" };
    }
    const kind = y >= TRACKS_Y ? "line" : y >= CLIPS_Y ? "clip" : null;
    if (!kind) return null;
    const row = rowAt(y);
    const items = kind === "line" ? session.doc.lines.filter((l) => rowOf.get(l.id) === row) : session.doc.clips;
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
    hovered = h?.id ?? null;
    canvas.style.cursor = h ? (h.edge === "both" ? "grab" : "ew-resize") : hoverY >= CLIPS_Y && hoverY < SOUND_Y ? "crosshair" : "default";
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
      drag = { ...h, grab: t, start: it.start, end: it.end, row: rowAt(e.offsetY) };
    } else if (e.offsetY >= CLIPS_Y && e.offsetY < SOUND_Y) {
      drag = { kind: "new", from: session.frameStart(t), to: session.frameStart(t) };
    } else {
      drag = { kind: "seek" };
      session.seek(session.frameStart(t));
    }
  }

  function move(e: PointerEvent) {
    if (!drag) return cursor(e);
    const t = timeAt(e.offsetX);
    if (drag.kind === "seek") return session.scrub(t);
    if (drag.kind === "new") {
      drag.to = session.frameStart(t);
      session.time = drag.to; // redraws, and shows where the clip will end
      return;
    }
    const by = t - drag.grab;
    // Up or down to another track gives the line to that speaker.
    const row = drag.kind === "line" && drag.edge === "both" ? rowAt(e.offsetY) : drag.row;
    if (!landing && Math.abs(by * zoom) < 3 && row === drag.row) return;
    const min = drag.kind === "line" ? MIN_LINE : MIN_CLIP;
    let { start, end } = drag;
    let stuck: number | null = null;
    if (drag.edge === "start") {
      stuck = snap(start + by, drag.id);
      start = Math.min(Math.max(0, stuck ?? nearestFrame(start + by)), end - min);
    } else if (drag.edge === "end") {
      stuck = snap(end + by, drag.id);
      end = Math.max(Math.min(session.duration, stuck ?? nearestFrame(end + by)), start + min);
    } else {
      const [a, b] = [snap(start + by, drag.id), snap(end + by, drag.id)];
      stuck = a ?? b;
      const wanted = a !== null ? a - start : b !== null ? b - end : nearestFrame(start + by) - start;
      // A small sideways slip while changing tracks is not meant.
      const shift = Math.abs(by * zoom) < 6 ? 0 : Math.min(Math.max(wanted, -start), session.duration - end);
      if (!shift) stuck = null;
      [start, end] = [start + shift, end + shift];
    }
    landing = { kind: drag.kind, id: drag.id, start, end, row, stuck };
  }

  const nearestFrame = (t: number) => Math.round(t * session.fps) / session.fps;

  /** Put the dragged block where its outline is. */
  function land(l: Landing, from: { start: number; end: number; row: number }) {
    const { id, start, end } = l;
    if (l.kind === "clip") return session.edit(updateClip(session.doc, id, { start, end }));
    const moved = start === from.start && end === from.end ? session.doc : updateLine(session.doc, id, { start, end });
    if (l.row === from.row) session.edit(moved);
    else session.giveLine(id, session.doc.speakers[tracks[l.row]!]?.id, moved);
  }

  function up(e: PointerEvent) {
    const [d, to] = [drag, landing];
    drag = landing = null;
    if (!d || e.type === "pointercancel") return;
    if (d.kind === "new") {
      if (Math.abs(d.to - d.from) * zoom < 4) session.seek(d.from);
      else {
        session.addClip({ start: Math.min(d.from, d.to), end: Math.max(d.from, d.to) });
        session.seek(d.from);
        session.tab = "clips";
      }
    } else if (d.kind !== "seek") {
      if (to) land(to, d);
      else session.seek(d.kind === "line" && e.offsetY >= TRACKS_Y ? d.start : session.frameStart(timeAt(e.offsetX)));
      session.seal();
    }
  }

  /** A line edge or the playhead near `t`, to stick to. */
  function snap(t: number, id: string): number | null {
    const near = [session.time, ...session.doc.lines.flatMap((l) => (l.id === id ? [] : [l.start, l.end]))];
    let best: number | null = null, gap = 6 / zoom;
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
    <label class="check quiet">Sound
      <select bind:value={look} onchange={(e) => { localStorage.soundLook = look; e.currentTarget.blur(); }}>
        <option value="both">Waveform and spectrogram</option>
        <option value="wave">Waveform</option>
        <option value="spectrogram">Spectrogram</option>
      </select>
    </label>
    <button class="btn bare" onclick={() => zoomBy(1 / 1.6)} aria-label="Zoom out">−</button>
    <button class="btn bare" onclick={() => { zoom = fitZoom; origin = 0; }}>Whole video</button>
    <button class="btn bare" onclick={() => { zoom = maxZoom; origin = clampOrigin(session.time - view / 2); }}>Frames</button>
    <button class="btn bare" onclick={() => zoomBy(1.6)} aria-label="Zoom in">+</button>
  </div>
  <div class="body" style:height="{HEIGHT}px">
    <div class="names">
      <span style:top="{CLIPS_Y}px" style:height="{CLIPS}px">Clips</span>
      <span style:top="{SOUND_Y}px" style:height="{TRACKS_Y - SOUND_Y}px">Sound</span>
      {#each tracks as n, i (n)}
        <button
          class={{ chosen: session.line && speakerIndex(session.doc, session.line) === n }}
          style:top="{TRACKS_Y + i * trackH}px" style:height="{trackH}px" style:--speaker={session.doc.speakers[n]?.color}
          onclick={() => { session.styleFor = session.doc.speakers[n]?.id; session.tab = "style"; }}
        >{n < 0 && tracks.length === 1 ? "Subtitles" : `${n < 0 ? "" : `${n + 1} `}${speakerName(session.doc, n)}`}</button>
      {/each}
    </div>
    <div class="area" bind:clientWidth={width}>
      <canvas
        bind:this={canvas} style:width="{width}px" style:height="{HEIGHT}px"
        onpointerdown={down} onpointermove={move} onpointerup={up} onpointercancel={up} onpointerleave={() => (hovered = null)}
        onwheel={wheel}
      ></canvas>
      <!-- Apart from the canvas, so playing moves only this. -->
      {#if zoom}<div class="playhead" style:transform="translateX({x(session.time)}px)"></div>{/if}
    </div>
  </div>
</section>

<style>
  .timeline { border-top: 1px solid var(--ink); background: var(--surface); }
  .bar { display: flex; align-items: center; padding: 2px 12px; border-bottom: 1px solid var(--hair); }
  .bar .check { font-size: 12px; margin-right: 12px; }
  .bar select { border: 1px solid var(--hair); background: var(--surface); height: 24px; color: var(--ink); }
  .body { display: flex; }
  .names { position: relative; width: 104px; flex: none; border-right: 1px solid var(--ink); font-size: 12px; }
  .names > * { position: absolute; left: 0; right: 0; display: flex; align-items: center; padding: 0 8px; border: 0; border-top: 1px solid var(--hair); color: var(--ink-2); }
  .names button { display: block; background: none; border-left: 6px solid var(--speaker, transparent); text-align: left; font-weight: 600; color: var(--ink); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .names button:hover { background: var(--lilac-soft); }
  .names button.chosen { background: var(--aqua-soft); }
  .area { flex: 1; min-width: 0; position: relative; overflow: hidden; }
  canvas { display: block; touch-action: none; }
  .playhead { position: absolute; left: -1px; top: 0; bottom: 0; width: 1px; background: var(--orange); pointer-events: none; }
  .playhead::before { content: ""; position: absolute; left: -5px; top: 0; border: solid transparent; border-width: 0 5.5px; border-top: 8px solid var(--orange); }
</style>
