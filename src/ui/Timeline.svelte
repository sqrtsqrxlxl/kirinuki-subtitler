<script lang="ts">
  import { untrack } from "svelte";
  import { app } from "../lib/app.svelte";
  import { MIN_CLIP, MIN_LINE, speakerIndex, speakerName, updateClip, updateLine } from "../lib/edit";
  import type { Session } from "../lib/session.svelte";
  import { SAMPLE_RATE, Sound, ramp } from "../lib/sound";
  import { shades, type Shades } from "../lib/speaker-colors";
  import { formatFrames, formatShift, formatShort, formatTime, frameAt, frameInSecond } from "../lib/time";
  import Chip from "./Chip.svelte";
  import Icon from "./Icon.svelte";

  let { session }: { session: Session } = $props();

  // Strips from top to bottom: ruler, clips, sound (two pictures of it), then one track for each speaker.
  const RULER = 24, CLIPS_Y = RULER;
  /** Swap the two pictures of the sound by changing this. */
  const SPECTROGRAM_ON_TOP = true;
  let spectrogram = $state(localStorage.spectrogram !== "off");
  // Lines without a speaker have a track on top, for as long as there are any.
  const speakerTracks = $derived.by(() => {
    const { speakers, lines } = session.doc;
    const nobody = !speakers.length || lines.some((l) => speakerIndex(session.doc, l) < 0);
    return [...(nobody ? [-1] : []), ...speakers.keys()];
  });
  // Cutting clips is about the sound alone, so there it takes over the room of the tracks.
  const cutting = $derived(session.tab === "clips");
  const tracks = $derived(cutting ? [] : speakerTracks);

  // Tracks get lower when there are many or the window is small. Dragging the top edge changes the
  // room for the sound; Clips, where the sound is the work, has a height of its own.
  const STRIP = 18, CLIPS_ROW = 44, TRACK = 44;
  let windowHeight = $state(innerHeight);
  const roomy = $derived(windowHeight >= 780);
  const SOUND = $derived(roomy ? 140 : 80);
  const LOWEST = $derived(roomy ? 262 : 214);
  const trackH = $derived(Math.round(Math.min(TRACK, Math.max(24, (Math.max(210, windowHeight - 570) - RULER - STRIP - SOUND) / speakerTracks.length))));
  /** What the panels above need, with the bars at the top and bottom of the window. */
  const ABOVE = 128 + 290;
  const highest = $derived(Math.max(LOWEST, windowHeight - ABOVE));
  const usual = $derived(cutting ? windowHeight - ABOVE - 80 : RULER + STRIP + SOUND + speakerTracks.length * trackH);
  const lowest = $derived(cutting ? LOWEST : Math.max(LOWEST, RULER + STRIP + 60 + speakerTracks.length * trackH));
  let chosen = $state<{ clips?: number; lines?: number }>(JSON.parse(localStorage.timelineHeight ?? "{}"));
  const HEIGHT = $derived(Math.round(Math.max(lowest, Math.min(highest, chosen[cutting ? "clips" : "lines"] ?? usual))));
  let pulled = 0;
  function resize(to: number | undefined) {
    chosen[cutting ? "clips" : "lines"] = to && Math.max(lowest, Math.min(highest, to));
    localStorage.timelineHeight = JSON.stringify(chosen);
  }
  function resizeKey(e: KeyboardEvent) {
    const by = { ArrowUp: 20, ArrowDown: -20 }[e.key];
    if (!by) return;
    e.preventDefault();
    e.stopPropagation();
    resize(HEIGHT + by);
  }
  const CLIPS = $derived(cutting ? CLIPS_ROW : STRIP);
  const SOUND_Y = $derived(CLIPS_Y + CLIPS);
  const TRACKS_Y = $derived(HEIGHT - tracks.length * trackH);
  const soundH = $derived(TRACKS_Y - SOUND_Y);
  const spectrumH = $derived(!spectrogram ? 0 : Math.round(soundH * 0.72));
  const waveH = $derived(soundH - spectrumH);
  const SPECTRUM_Y = $derived(SPECTROGRAM_ON_TOP ? SOUND_Y : SOUND_Y + waveH);
  const WAVE_Y = $derived(SPECTROGRAM_ON_TOP ? SOUND_Y + spectrumH : SOUND_Y);

  const rowOf = $derived(new Map(session.doc.lines.map((l) => [l.id, tracks.indexOf(speakerIndex(session.doc, l))])));

  const PEAKS_PER_SECOND = 200, COARSE = 64, GRAB = 6;

  let canvas: HTMLCanvasElement;
  let width = $state(0);
  let zoom = $state(0); // pixels per second; 0 until the width is known
  let origin = $state(0); // time at the left edge
  let hoverY = 0;
  let tool = $state<"select" | "split">("select");
  let arrived = $state(0); // bumped when a piece of sound does

  /** Far enough to see single frames, 60 pixels each. */
  const maxZoom = $derived(session.fps * 60);
  const fitZoom = $derived(width / Math.max(session.duration, 1));
  /** 0 shows the whole video, 1 single frames; every step in between zooms by the same factor. */
  const zoomShare = $derived(zoom ? Math.log(zoom / fitZoom) / Math.log(maxZoom / fitZoom) : 0);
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
    if (!width || zoom) return;
    zoom = Math.max(fitZoom, Math.min(60, width / 60));
    untrack(() => showTime(session.time));
  });

  function zoomBy(factor: number, px = inView(session.time) ? x(session.time) : width / 2) {
    const t = timeAt(px);
    zoom = Math.min(Math.max(fitZoom, zoom * factor), maxZoom);
    origin = clampOrigin(t - px / zoom);
  }

  const inView = (t: number) => t >= origin && t <= origin + view;
  function showTime(t: number) {
    if (!inView(t)) origin = clampOrigin(t - view * 0.1);
  }
  let drag: Drag | null = null;
  let landing = $state.raw<Landing | null>(null);
  let hovered = $state<string | null>(null);
  // Go where someone asked to be, and follow the playhead while it can be seen.
  // Scrolling or zooming away from it is never undone.
  let shown = untrack(() => ({ time: session.time, sought: session.sought }));
  $effect(() => {
    const now = { time: session.time, sought: session.sought };
    untrack(() => {
      if (zoom && !drag && (now.sought !== shown.sought || inView(shown.time))) showTime(now.time);
    });
    shown = now;
  });

  // ---- drawing

  const colour = (name: string) => getComputedStyle(canvas).getPropertyValue(name).trim();
  const palette = $derived.by(() => {
    void app.dark;
    if (!width) return null;
    const names = ["font", "panel", "panel-2", "head", "well", "line", "line-2", "btn-line", "ink", "ink-3", "violet", "orange", "aqua", "aqua-line", "on-aqua", "wave", "wave-core", "rim", "ghost", "sound-0", "sound-1", "sound-2", "sound-3", "sound-4", "sound-5", "tag", "tag-line", "tag-ink"] as const;
    return Object.fromEntries(names.map((n) => [n, colour(`--${n}`)])) as Record<(typeof names)[number], string>;
  });
  type Palette = NonNullable<typeof palette>;

  // As text, so that switching between light and dark, which share these colours, keeps the pictures.
  const loudness = $derived(palette && [0, 1, 2, 3, 4, 5].map((i) => palette![`sound-${i}` as "sound-0"]).join());
  const sound = $derived(!loudness ? null : new Sound(session.id, ramp(loudness.split(",")), () => arrived++));

  function rulerStep(): number {
    return [1, 2, 5, 10, 15, 30, 60, 120, 300, 600, 1800, 3600].find((s) => s * zoom >= 80) ?? 7200;
  }

  /** As much of the text as fits, ending in dots when it is cut. */
  function fitted(g: CanvasRenderingContext2D, text: string, room: number): string {
    if (g.measureText(text).width <= room) return text;
    let [fits, over] = [0, text.length];
    while (over - fits > 1) {
      const n = (fits + over) >> 1;
      if (g.measureText(text.slice(0, n) + "…").width <= room) fits = n;
      else over = n;
    }
    return fits ? text.slice(0, fits) + "…" : "";
  }

  interface Look extends Shades { text: string }

  /** A clip or a line: a flat block with a darker band on top and grips at both ends. Only a lifted one has a shadow. */
  function block(g: CanvasRenderingContext2D, c: Palette, r: { start: number; end: number }, y: number, height: number, look: Look, text: string, selected: boolean, lift = false) {
    // Far beyond the edges nothing shows, and huge shapes draw slowly.
    const a = Math.max(-20, x(r.start)), b = Math.min(width + 20, x(r.end));
    const wide = Math.max(2, b - a), band = height >= 28 ? 5 : 3;
    const shape = (grow = 0) => {
      g.beginPath();
      g.roundRect(a - grow, y - grow, wide + 2 * grow, height + 2 * grow, Math.min(4, wide / 2) + grow);
    };
    g.save();
    if (lift) {
      g.shadowColor = "rgb(0 0 0 / 0.5)";
      g.shadowOffsetY = 6 * devicePixelRatio;
      g.shadowBlur = 9 * devicePixelRatio;
    }
    g.fillStyle = look.fill;
    shape();
    g.fill();
    g.restore();
    g.save();
    g.clip();
    g.fillStyle = look.edge;
    g.fillRect(a, y, wide, band);
    g.fillStyle = look.edge;
    if (wide > 26) {
      const [top, long] = [y + band + (height - band - height / 3) / 2, height / 3];
      if (x(r.start) > -10) g.fillRect(a + 4, top, 2, long);
      if (x(r.end) < width + 10) g.fillRect(b - 6, top, 2, long);
    }
    g.fillStyle = look.text;
    g.font = `600 ${height < 24 ? 11 : 12}px ${c.font}`;
    const from = Math.max(a, 0) + 10, room = Math.min(b, width) - from - 10;
    if (room > 12 && height >= 18) g.fillText(fitted(g, text, room), from, y + band + (height - band) / 2);
    g.restore();
    if (wide > 3) {
      g.strokeStyle = look.edge;
      shape(-0.5);
      g.stroke();
    }
    if (selected) {
      g.save();
      g.strokeStyle = c.rim;
      g.lineWidth = 2;
      shape(1);
      g.stroke();
      g.restore();
    }
  }

  const speakerLook = (track: number): Look => ({ ...shades(session.doc.speakers[track]?.color, app.dark), text: app.dark ? "#150f26" : "#221a3e" });
  const space = $derived(trackH < 30 ? 2 : 4); // above and below a line on its track
  const lineY = (row: number) => TRACKS_Y + row * trackH + space;
  const lineH = $derived(trackH - 2 * space);
  const wording = (l: { target: string; source: string }) => (l.target || l.source).replace(/\s+/g, " ");
  const clipName = (i: number) => session.doc.clips[i]?.title || `Clip ${i + 1}`;
  const reach = (r: { start: number; end: number }) => Math.max(2, (r.end - r.start) * zoom);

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
    const strip = (y: number, height: number, fill: string) => {
      g.fillStyle = fill;
      g.fillRect(0, y, width, height);
    };
    strip(0, RULER, c.head);
    strip(CLIPS_Y, CLIPS, cutting ? c.panel : c.well);
    strip(SOUND_Y, soundH, c.well);
    if (spectrumH) strip(SPECTRUM_Y, spectrumH, c["sound-0"]);
    for (let i = 0; i < tracks.length; i++) strip(TRACKS_Y + i * trackH, trackH, i % 2 ? c["panel-2"] : c.panel);

    if (spectrumH && session.media?.hasAudio) sound.drawSpectrogram(g, origin, zoom, session.duration, SPECTRUM_Y, width, spectrumH);

    /** Mark the selected clip or line on the sound, where its edges can be pulled as well. */
    const grasp = (r: { start: number; end: number }) => {
      for (const [y, height, tone] of [[SPECTRUM_Y, spectrumH, "#fff"], [WAVE_Y, waveH, c.rim]] as const) {
        g.fillStyle = tone;
        g.globalAlpha = 0.07;
        g.fillRect(x(r.start), y, reach(r), height);
        g.globalAlpha = 0.7;
        for (const t of [r.start, r.end]) g.fillRect(Math.round(x(t)), y, 1, height);
      }
      g.globalAlpha = 1;
    };

    // Clips tint the sound under them, which is where they are cut.
    const { clips } = session.doc;
    if (cutting) {
      for (const clip of clips) {
        if (clip.end < origin || clip.start > end) continue;
        g.globalAlpha = clip.id === session.clipId ? 0.16 : 0.09;
        g.fillStyle = c.aqua;
        g.fillRect(x(clip.start), WAVE_Y, reach(clip), waveH);
      }
      g.globalAlpha = 1;
    }
    if (waveH) drawWave(g, c);

    g.fillStyle = c["line-2"];
    for (const y of [SOUND_Y, SOUND_Y + (SPECTROGRAM_ON_TOP ? spectrumH : waveH), ...tracks.map((_, i) => TRACKS_Y + i * trackH)]) g.fillRect(0, y - 1, width, 1);

    const clipLook: Look = { fill: c.aqua, edge: c["aqua-line"], text: c["on-aqua"] };
    for (const [i, clip] of clips.entries()) {
      if (clip.end < origin || clip.start > end || (landing?.id === clip.id)) continue;
      const selected = clip.id === session.clipId;
      if (cutting) block(g, c, clip, CLIPS_Y + 5, CLIPS - 10, clipLook, clipName(i), selected);
      else {
        g.globalAlpha = selected || hovered === clip.id ? 0.9 : 0.55;
        g.fillStyle = c.aqua;
        g.beginPath();
        g.roundRect(x(clip.start), CLIPS_Y + 3, reach(clip), CLIPS - 6, 3);
        g.fill();
        g.globalAlpha = 1;
      }
    }
    const cut = cutting && !landing && clips.find((i) => i.id === session.clipId);
    if (cut) grasp(cut);
    const marking = drag?.kind === "new" ? [drag.from, drag.to] : session.markIn !== null ? [session.markIn, session.time] : null;
    if (marking) {
      const [from, to] = [Math.min(marking[0]!, marking[1]!), Math.max(marking[0]!, marking[1]!)];
      g.fillStyle = c.orange;
      g.beginPath();
      g.roundRect(x(from), CLIPS_Y + 4, reach({ start: from, end: to }), CLIPS - 8, 3);
      g.fill();
    }

    // Each speaker's lines on a track of their own.
    for (const l of cutting ? [] : session.doc.lines) {
      if (l.end < origin) continue;
      if (l.start > end) break;
      const row = rowOf.get(l.id)!;
      const selected = l.id === session.lineId;
      if (selected) {
        grasp(l);
      }
      if (landing?.id !== l.id) block(g, c, l, lineY(row), lineH, speakerLook(tracks[row]!), wording(l), selected);
    }
    if (hovered && !landing) {
      const l = session.doc.lines.find((i) => i.id === hovered), clip = clips.find((i) => i.id === hovered);
      const [r, y, height] = l && !cutting ? [l, lineY(rowOf.get(l.id)!), lineH] : clip && cutting ? [clip, CLIPS_Y + 5, CLIPS - 10] : [];
      if (r && r.id !== session.lineId && r.id !== session.clipId) {
        g.globalAlpha = 0.12;
        g.fillStyle = "#fff";
        g.fillRect(x(r.start), y!, reach(r), height!);
        g.globalAlpha = 1;
      }
    }
    if (landing) drawLanding(g, landing, c, clipLook);
    drawRuler(g, c, end);
  });

  function drawRuler(g: CanvasRenderingContext2D, c: Palette, end: number) {
    const { fps } = session;
    g.font = `400 12px ${c.font}`;
    const tick = (t: number, text?: string) => {
      const px = Math.round(x(t));
      g.fillStyle = c["btn-line"];
      g.fillRect(px, RULER - (text ? 9 : 4), 1, text ? 9 : 4);
      g.fillStyle = c["ink-3"];
      if (text) g.fillText(text, px + 5, 10);
    };
    // Up close, count frames within each second; further out, whole seconds.
    const every = [1, 2, 5, 10, 15].find((n) => (n / fps) * zoom >= 80);
    if (every && fps > every) {
      for (let n = frameAt(origin, fps); n / fps <= end; n++) {
        const f = frameInSecond(n / fps, fps);
        if (f % every === 0 && (f === 0 || fps - f >= every * 0.9)) tick(n / fps, formatShort(n / fps, fps));
        else if (zoom / fps >= 6) tick(n / fps);
      }
    } else {
      const step = rulerStep(), parts = step % 4 ? (step % 5 ? 2 : 5) : 4;
      for (let n = Math.floor((origin * parts) / step); (n * step) / parts <= end; n++) tick((n * step) / parts, n % parts ? undefined : formatTime((n * step) / parts));
    }
    g.fillStyle = c.line;
    g.fillRect(0, RULER - 1, width, 1);
  }

  /** The dragged block as it would land: a dashed outline stays where it was, and a tag says how far it went. */
  function drawLanding(g: CanvasRenderingContext2D, to: Landing, c: Palette, clipLook: Look) {
    const line = session.doc.lines.find((i) => i.id === to.id), clip = session.doc.clips.findIndex((i) => i.id === to.id);
    const from = line ?? session.doc.clips[clip];
    if (!from) return;
    const [inset, height] = line ? [0, lineH] : cutting ? [5, CLIPS - 10] : [3, CLIPS - 6];
    const y = line ? lineY(to.row) : CLIPS_Y + inset, oldY = line ? lineY(rowOf.get(to.id)!) : y;
    g.save();
    g.strokeStyle = c.ghost;
    g.setLineDash([4, 3]);
    g.beginPath();
    g.roundRect(x(from.start) + 0.5, oldY + 0.5, reach(from) - 1, height - 1, 4);
    g.stroke();
    g.restore();
    block(g, c, to, y, height, line ? speakerLook(tracks[to.row]!) : clipLook, line ? wording(line) : clipName(clip), true, true);

    const byEnd = to.start === from.start && to.end !== from.end;
    const edge = x(byEnd ? to.end : to.start);
    g.fillStyle = to.stuck === null ? c.rim : c.orange;
    if (to.stuck === null) g.fillRect(edge, y - 4, 1, height + 8);
    else for (let at = CLIPS_Y; at < HEIGHT; at += 6) g.fillRect(x(to.stuck), at, 1, 3);
    const shift = byEnd ? formatShift(from.end, to.end, session.fps) : formatShift(from.start, to.start, session.fps);
    g.font = `600 12px ${c.font}`;
    const wide = g.measureText(shift).width + 16, left = Math.min(Math.max(2, edge - wide / 2), width - wide - 2), top = y > 60 ? y - 26 : y + height + 4;
    g.save();
    g.shadowColor = "rgb(0 0 0 / 0.4)";
    g.shadowBlur = 6 * devicePixelRatio;
    g.shadowOffsetY = 2 * devicePixelRatio;
    g.fillStyle = c.tag;
    g.beginPath();
    g.roundRect(left, top, wide, 22, 3);
    g.fill();
    g.restore();
    g.strokeStyle = c["tag-line"];
    g.beginPath();
    g.roundRect(left + 0.5, top + 0.5, wide - 1, 21, 3);
    g.stroke();
    g.fillStyle = c["tag-ink"];
    g.fillText(shift, left + 8, top + 11.5);
  }

  function drawWave(g: CanvasRenderingContext2D, c: Palette) {
    // Two tones: how loud it gets, and a brighter core.
    const bar = (px: number, loud: number) => {
      const h = Math.max(1, Math.sqrt(loud) * (waveH - 6));
      for (const [tone, size] of [[c.wave, h], [c["wave-core"], Math.max(1, h / 2)]] as const) {
        g.fillStyle = tone;
        g.fillRect(px, WAVE_Y + (waveH - size) / 2, 1, size);
      }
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
    canvas.style.cursor = tool === "split" && h?.kind === "line" && hoverY >= TRACKS_Y ? "text" : h ? (h.edge === "both" ? "grab" : "ew-resize") : hoverY >= CLIPS_Y && hoverY < SOUND_Y ? "crosshair" : "default";
  }

  function down(e: PointerEvent) {
    if (e.button !== 0) return;
    canvas.setPointerCapture(e.pointerId);
    (document.activeElement as HTMLElement | null)?.blur();
    const t = timeAt(e.offsetX);
    const h = hit(e.offsetX, e.offsetY);
    if (h?.kind === "line" && tool === "split" && e.offsetY >= TRACKS_Y) {
      session.selectLine(session.doc.lines.find((l) => l.id === h.id)!, false);
      session.splitLine(session.frameStart(t));
    } else if (h) {
      const it = (h.kind === "line" ? session.doc.lines : session.doc.clips).find((i) => i.id === h.id)!;
      if (h.kind === "line") session.selectLine(session.doc.lines.find((l) => l.id === h.id)!, false);
      else session.clipId = h.id;
      // Export has no list of lines to show it in.
      if (h.kind === "line" && session.tab === "export") session.tab = "subtitles";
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
    if (!session.snap) return null;
    const near = [session.time, ...session.doc.lines.flatMap((l) => (l.id === id ? [] : [l.start, l.end]))];
    let best: number | null = null, gap = 6 / zoom;
    for (const n of near) if (Math.abs(n - t) < gap) [best, gap] = [n, Math.abs(n - t)];
    return best;
  }

  function toggleSpectrogram() {
    spectrogram = !spectrogram;
    localStorage.spectrogram = spectrogram ? "on" : "off";
  }

  function wheel(e: WheelEvent) {
    e.preventDefault();
    if (e.ctrlKey) zoomBy(Math.exp(-e.deltaY * 0.002), e.offsetX);
    else origin = clampOrigin(origin + ((e.deltaX || e.deltaY) * 0.7) / zoom);
  }
</script>

<svelte:window bind:innerHeight={windowHeight} />

{#snippet zoomButton(icon: "minus" | "plus", name: string, factor: number)}
  <button class="btn icon small" onclick={() => zoomBy(factor)} aria-label={name} title={name}><Icon name={icon} /></button>
{/snippet}

<!-- The gap above: a separator that can be moved is a control. -->
<!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
<div
  class="edge" role="separator" aria-label="Height of the timeline" aria-orientation="horizontal" aria-valuenow={HEIGHT} tabindex="0"
  onpointerdown={(e) => { e.currentTarget.setPointerCapture(e.pointerId); pulled = HEIGHT + e.clientY; }}
  onpointermove={(e) => e.currentTarget.hasPointerCapture(e.pointerId) && resize(pulled - e.clientY)}
  ondblclick={() => resize(undefined)}
  onkeydown={resizeKey}
></div>
<section class="panel timeline" aria-label="Timeline">
  <header>
    <span class="digits">{formatFrames(session.time, session.fps)}</span>
    <span class="grow"></span>
    <button class={["btn icon small", { on: spectrogram }]} aria-pressed={spectrogram} onclick={toggleSpectrogram} aria-label="Spectrogram" title="Spectrogram"><Icon name="spectrogram" /></button>
    <span class="space"></span>
    {@render zoomButton("minus", "Zoom out", 1 / 1.6)}
    <input
      class="zoom" type="range" min="0" max="1" step="any" value={zoomShare} aria-label="Zoom" style:--done="{zoomShare * 100}%"
      oninput={(e) => zoomBy((fitZoom * (maxZoom / fitZoom) ** Number(e.currentTarget.value)) / zoom)} onchange={(e) => e.currentTarget.blur()}
    />
    {@render zoomButton("plus", "Zoom in", 1.6)}
  </header>
  <div class="body" style:height="{HEIGHT}px">
    <div class="tools">
      <button class={["btn icon small", { on: cutting || tool === "select" }]} onclick={() => (tool = "select")} aria-label="Select" title="Select"><Icon name="select" /></button>
      {#if cutting}
        <button class="btn icon small" onclick={() => session.markClip("in")} aria-label="Mark in" title="Mark in (I)"><Icon name="in" /></button>
        <button class="btn icon small" onclick={() => session.markClip("out")} aria-label="Mark out" title="Mark out (O)"><Icon name="out" /></button>
      {:else}
        <button class={["btn icon small", { on: tool === "split" }]} onclick={() => (tool = "split")} aria-label="Split" title="Split"><Icon name="split" /></button>
        <button class="btn icon small" disabled={!session.line} onclick={() => session.mergeLine()} aria-label="Merge with the next line" title="Merge with the next line (M)"><Icon name="merge" /></button>
      {/if}
      <button class={["btn icon small", { on: session.snap }]} aria-pressed={session.snap} onclick={() => (session.snap = !session.snap)} aria-label="Snap" title="Snap"><Icon name="snap" /></button>
    </div>
    <div class="names">
      {#each tracks as n, i (n)}
        {const speaker = $derived(session.doc.speakers[n])}
        {const hidden = $derived(session.hidden.has(speaker?.id ?? ""))}
        <div class="track" style:top="{TRACKS_Y + i * trackH}px" style:height="{trackH}px">
          <button class="who" onclick={() => { session.styleFor = speaker?.id; session.tab = "style"; }} title={speakerName(session.doc, n)}>
            <Chip doc={session.doc} index={n} /><span class="cut">{n < 0 ? "None" : speakerName(session.doc, n)}</span>
          </button>
          <button class="bare eye" aria-pressed={!hidden} onclick={() => session.toggleHidden(speaker?.id)} aria-label="Show on the video" title="Show on the video"><Icon name={hidden ? "hidden" : "eye"} /></button>
        </div>
      {/each}
    </div>
    <div class="area" bind:clientWidth={width}>
      <canvas
        bind:this={canvas} style:width="{width}px" style:height="{HEIGHT}px"
        onpointerdown={down} onpointermove={move} onpointerup={up} onpointercancel={up} onpointerleave={() => (hovered = null)}
        onwheel={wheel}
      ></canvas>
      <!-- Apart from the canvas, so playing moves only this. -->
      {#if zoom}
        <div class="playhead" style:transform="translateX({x(session.time)}px)">
          <svg width="15" height="13" viewBox="0 0 15 13" aria-hidden="true"><path d="M.5 .5h14L7.5 12.5z" /></svg>
        </div>
      {/if}
    </div>
  </div>
</section>

<style>
  .edge { flex: none; height: var(--gap); cursor: row-resize; touch-action: none; border-radius: var(--radius-small); }
  .edge:hover, .edge:active { background: var(--violet); }
  .timeline { flex: none; margin: 0 var(--gap) var(--gap); }
  header { padding-left: 6px; }
  .digits {
    display: flex; align-items: center; height: 26px; padding: 0 12px; border-radius: var(--radius-small); background: var(--stage); border: 1px solid var(--tag-line);
    box-shadow: inset 0 2px 4px rgb(0 0 0 / 0.8); font-size: 17px; font-weight: 700; color: var(--digits);
  }
  .space { width: 6px; }
  .zoom { width: 120px; }
  .body { display: flex; }
  .tools { display: flex; flex-direction: column; align-items: center; gap: 6px; flex: none; width: 40px; padding-top: 8px; background: var(--head); border-right: 1px solid var(--line); }
  .names { position: relative; flex: none; width: 120px; background: var(--head); border-right: 1px solid var(--line); }
  .track { position: absolute; left: 0; right: 0; display: flex; align-items: center; border-top: 1px solid var(--line-2); }
  .who { border: 0; background: none; flex: 1; min-width: 0; height: 100%; display: flex; align-items: center; gap: 6px; padding: 0 0 0 8px; font-weight: 600; text-align: left; }
  .who:hover { background: var(--line-2); }
  .eye[aria-pressed="false"] { color: var(--ink); }
  .area { flex: 1; min-width: 0; position: relative; overflow: hidden; }
  canvas { display: block; touch-action: none; }
  .playhead { position: absolute; left: 0; top: 10px; bottom: 0; width: 1px; background: var(--orange); pointer-events: none; }
  .playhead svg { position: absolute; left: -7px; top: -10px; }
  .playhead path { fill: var(--orange); stroke: var(--orange-line); }
</style>
