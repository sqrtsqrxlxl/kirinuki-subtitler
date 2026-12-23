// Every change to a document, as plain functions: old document in, new document out.
import type { Clip, Doc, Line, Range, Place, Pos, SourceStyle, Speaker, Style, TextStyle } from "./types";

export const MIN_LINE = 0.1;
export const MIN_CLIP = 0.5;

export const newId = () => crypto.randomUUID().replaceAll("-", "").slice(0, 10);

const byStart = <T extends Range>(items: readonly T[]) => [...items].sort((a, b) => a.start - b.start);

export function updateLine(doc: Doc, id: string, change: Partial<Line>): Doc {
  const lines = doc.lines.map((l) => (l.id === id ? { ...l, ...change } : l));
  return { ...doc, lines: "start" in change ? byStart(lines) : lines };
}

export function updateClip(doc: Doc, id: string, change: Partial<Clip>): Doc {
  const clips = doc.clips.map((c) => (c.id === id ? { ...c, ...change } : c));
  return { ...doc, clips: "start" in change ? byStart(clips) : clips };
}

export const addClip = (doc: Doc, clip: Clip): Doc => ({ ...doc, clips: byStart([...doc.clips, clip]) });
export const removeClip = (doc: Doc, id: string): Doc => ({ ...doc, clips: doc.clips.filter((c) => c.id !== id) });
export const removeLine = (doc: Doc, id: string): Doc => ({ ...doc, lines: doc.lines.filter((l) => l.id !== id) });

/** A new empty line at `t`, up to 2 seconds long, that doesn't run into the speaker's next line. */
export function insertLine(doc: Doc, t: number, duration: number, speaker?: string): { doc: Doc; id: string } | null {
  const next = doc.lines.find((l) => l.start > t && l.speaker === speaker);
  const end = Math.min(t + 2, next?.start ?? Infinity, duration);
  if (end - t < MIN_LINE) return null;
  const line: Line = { id: newId(), start: t, end, source: "", target: "", ...(speaker && { speaker }) };
  return { doc: { ...doc, lines: byStart([...doc.lines, line]) }, id: line.id };
}

/** Split a line at time `t`. Text is cut at `caret` in the translation, else in proportion. */
export function splitLine(doc: Doc, id: string, t: number, caret?: number): { doc: Doc; id: string } | null {
  const line = doc.lines.find((l) => l.id === id);
  if (!line || t - line.start < MIN_LINE || line.end - t < MIN_LINE) return null;
  const share = (t - line.start) / (line.end - line.start);
  const cut = (text: string, at = Math.round(text.length * share)): [string, string] => {
    // Don't cut an emoji or a rare character in half.
    if (/[\uDC00-\uDFFF]/.test(text[at] ?? "")) at += 1;
    return [text.slice(0, at).trim(), text.slice(at).trim()];
  };
  const [target, target2] = cut(line.target, caret);
  const [source, source2] = cut(line.source);
  const second: Line = { ...line, id: newId(), start: t, source: source2, target: target2 };
  const lines = doc.lines.flatMap((l) => (l.id === id ? [{ ...l, end: t, source, target }, second] : [l]));
  return { doc: { ...doc, lines: byStart(lines) }, id: second.id };
}

/** Join a line with the same speaker's next one. */
export function mergeWithNext(doc: Doc, id: string): Doc | null {
  const i = doc.lines.findIndex((l) => l.id === id);
  const a = doc.lines[i];
  const b = a && doc.lines.slice(i + 1).find((l) => l.speaker === a.speaker);
  if (!a || !b) return null;
  const merged: Line = {
    ...a,
    end: Math.max(a.end, b.end),
    source: a.source + b.source,
    target: [a.target, b.target].filter(Boolean).join(" "),
  };
  return { ...doc, lines: doc.lines.flatMap((l) => (l === a ? [merged] : l === b ? [] : [l])) };
}

/** A line belongs to a range when its middle is inside it. */
export const lineIn = (l: Range, r: Range) => (l.start + l.end) / 2 >= r.start && (l.start + l.end) / 2 < r.end;
export const linesIn = (doc: Doc, ranges: readonly Range[]) => doc.lines.filter((l) => ranges.some((r) => lineIn(l, r)));

/** Put freshly made lines in place of whatever was in those parts. The rest stays untouched. */
export function replaceLines(doc: Doc, ranges: readonly Range[], lines: readonly Line[]): Doc {
  const kept = doc.lines.filter((l) => !ranges.some((r) => lineIn(l, r)));
  return { ...doc, lines: byStart([...kept, ...lines]) };
}

export function fillTranslations(doc: Doc, texts: Record<string, string>): Doc {
  return { ...doc, lines: doc.lines.map((l) => (texts[l.id] ? { ...l, target: texts[l.id]! } : l)) };
}

/** The lines on screen at `t`, in document order. */
export const linesAt = (lines: readonly Line[], t: number) => lines.filter((l) => l.start <= t && t < l.end);

// ---- speakers

export const MAX_SPEAKERS = 9;
/** Told apart easily next to each other, and dark enough to outline white text. What they look like in the app is in speaker-colors.ts. */
export const SPEAKER_COLORS = ["#5b3fd4", "#0e7a6b", "#7a6a00", "#b3246f", "#c8430a", "#3f7a1f", "#8a4fae", "#8f2f22", "#5e5570"] as const;

/** Add speakers until there are `count`. Each gets a row of their own above the last, so two can talk at once. */
export function withSpeakers(doc: Doc, count: number): Doc {
  const speakers = [...doc.speakers];
  while (speakers.length < Math.min(count, MAX_SPEAKERS)) {
    const color = SPEAKER_COLORS.find((c) => !speakers.some((s) => s.color === c)) ?? SPEAKER_COLORS[0];
    const row = speakers.length % 4;
    const { pos: _, ...base } = doc.style;
    const source = base.source && { source: { ...base.source, outlineColor: color } };
    const style: Style = { ...base, ...source, outlineColor: color, margin: base.margin + row * Math.round(base.size * 1.25) };
    speakers.push({ id: newId(), name: "", color, style });
  }
  return speakers.length === doc.speakers.length ? doc : { ...doc, speakers };
}

export function updateSpeaker(doc: Doc, id: string, change: Partial<Speaker>): Doc {
  return { ...doc, speakers: doc.speakers.map((s) => (s.id === id ? { ...s, ...change } : s)) };
}

/** The marking colour doubles as the outline until someone picks an outline of its own. */
export function recolorSpeaker(doc: Doc, id: string, color: string): Doc {
  const s = doc.speakers.find((x) => x.id === id);
  if (!s) return doc;
  const follow = <T extends TextStyle>(t: T): T => (t.outlineColor === s.color ? { ...t, outlineColor: color } : t);
  const { source } = s.style;
  return updateSpeaker(doc, id, { color, style: { ...follow(s.style), ...(source && { source: follow(source) }) } });
}

/** Their lines stay, without a speaker. */
export function removeSpeaker(doc: Doc, id: string): Doc {
  return { ...doc, speakers: doc.speakers.filter((s) => s.id !== id), lines: doc.lines.map((l) => (l.speaker === id ? { ...l, speaker: undefined } : l)) };
}

export const speakerIndex = (doc: Doc, line: Line) => doc.speakers.findIndex((s) => s.id === line.speaker);
export const speakerName = (doc: Doc, i: number) => doc.speakers[i]?.name.trim() || (i < 0 ? "No speaker" : `Speaker ${i + 1}`);
export const styleOf = (doc: Doc, line: Line): Style => doc.speakers[speakerIndex(doc, line)]?.style ?? doc.style;

/** The look of the original. Until it has one of its own, it is like the translation, but smaller. */
export function sourceOf(style: Style): SourceStyle {
  const { font, size, weight, color, outlineColor, outlineWidth, shadow } = style;
  return style.source ?? { font, size: Math.round(size * 0.6), weight, color, outlineColor, outlineWidth, shadow };
}

/** Change the style of one speaker, or of the lines that have none. */
export function updateStyle(doc: Doc, speaker: string | undefined, change: Partial<Style>): Doc {
  const s = doc.speakers.find((x) => x.id === speaker);
  return s ? updateSpeaker(doc, s.id, { style: { ...s.style, ...change } }) : { ...doc, style: { ...doc.style, ...change } };
}

/** Change the look or place of the original. */
export function updateSource(doc: Doc, speaker: string | undefined, change: Partial<SourceStyle>): Doc {
  const style = doc.speakers.find((s) => s.id === speaker)?.style ?? doc.style;
  return updateStyle(doc, speaker, { source: { ...sourceOf(style), ...change } });
}

/** Which part of a text's width its place refers to. */
export const ANCHOR = { left: 0, center: 0.5, right: 1 } as const;
/** As in the exported file, standard places keep a twentieth of the width free at the sides. */
export const anchorOf = (p: Place): number => (p.pos ? p.pos.x : 0.05 + 0.9 * ANCHOR[p.align]);

/** Roughly where one line of text sits, as shares of the picture. `high` is the picture's height in subtitle units. */
export function middleOf(p: Place, size: number, high: number): Pos {
  const y = { top: p.margin + size / 2, middle: high / 2, bottom: high - p.margin - size / 2 }[p.row];
  return p.pos ?? { x: anchorOf(p), y: y / high };
}
