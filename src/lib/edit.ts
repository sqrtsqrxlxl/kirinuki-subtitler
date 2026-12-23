// Every change to a document, as plain functions: old document in, new document out.
import type { Clip, Doc, Line, Range } from "./types";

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

/** A new empty line at `t`, up to 2 seconds long, that doesn't run into the next line. */
export function insertLine(doc: Doc, t: number, duration: number): { doc: Doc; id: string } | null {
  const next = doc.lines.find((l) => l.start > t);
  const end = Math.min(t + 2, next?.start ?? Infinity, duration);
  if (end - t < MIN_LINE) return null;
  const line: Line = { id: newId(), start: t, end, source: "", target: "" };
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
  const second: Line = { id: newId(), start: t, end: line.end, source: source2, target: target2 };
  const lines = doc.lines.flatMap((l) => (l.id === id ? [{ ...l, end: t, source, target }, second] : [l]));
  return { doc: { ...doc, lines }, id: second.id };
}

export function mergeWithNext(doc: Doc, id: string): Doc | null {
  const i = doc.lines.findIndex((l) => l.id === id);
  const [a, b] = [doc.lines[i], doc.lines[i + 1]];
  if (!a || !b) return null;
  const merged: Line = {
    ...a,
    end: Math.max(a.end, b.end),
    source: a.source + b.source,
    target: [a.target, b.target].filter(Boolean).join(" "),
  };
  return { ...doc, lines: [...doc.lines.slice(0, i), merged, ...doc.lines.slice(i + 2)] };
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

/** The line on screen at `t`. Later lines win, as they are drawn on top. */
export function lineAt(lines: readonly Line[], t: number): Line | undefined {
  return lines.findLast((l) => l.start <= t && t < l.end);
}
