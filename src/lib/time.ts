/** 75.5 -> "01:15", as on the ruler; hours appear only when needed. */
export function formatTime(t: number): string {
  const s = Math.round(Math.max(0, t));
  const h = Math.floor(s / 3600);
  return `${h ? `${h}:` : ""}${pad(Math.floor(s / 60) % 60)}:${pad(s % 60)}`;
}
/** The same without a zero in front: "1:15". */
export const formatLength = (t: number) => formatTime(t).replace(/^0/, "");
const pad = (v: number) => String(v).padStart(2, "0");

// Times are shown as hours:minutes:seconds:frames, where the frames count from the start of
// each real second. So they never drift from the clock, not even at 23.976 frames a second.

/** Number of the frame on screen at `t`. */
export const frameAt = (t: number, fps: number) => Math.floor(Math.max(0, t) * fps + 0.01);
/** The first frame of a second. */
const firstOf = (second: number, fps: number) => Math.ceil(second * fps - 0.01);

function split(t: number, fps: number): [second: number, frame: number] {
  const n = frameAt(t, fps);
  const s = Math.floor((n + 0.01) / fps);
  return [s, n - firstOf(s, fps)];
}
export const frameInSecond = (t: number, fps: number) => split(t, fps)[1];

export function formatFrames(t: number, fps: number): string {
  const [s, f] = split(t, fps);
  return [Math.floor(s / 3600), Math.floor(s / 60) % 60, s % 60, f].map(pad).join(":");
}

/** The same, with hours only when there are any. */
export const formatShort = (t: number, fps: number) => formatFrames(t, fps).replace(/^00:/, "");

/** How far something moved, in seconds and frames: "+00:11". */
export function formatShift(from: number, to: number, fps: number): string {
  const n = Math.round((to - from) * fps), whole = Math.round(fps);
  return `${n < 0 ? "−" : "+"}${pad(Math.floor(Math.abs(n) / whole))}:${pad(Math.abs(n) % whole)}`;
}

/** Reads "00:01:15:12" (or without the leading parts), "1:15.5" and plain seconds. Null when it isn't a time. */
export function parseFrames(text: string, fps: number): number | null {
  const parts = text.trim().replace(",", ".").split(":");
  if (parts.length > 4 || !parts.every((p, i) => (i === parts.length - 1 ? /^\d+(\.\d*)?$/ : /^\d+$/).test(p))) return null;
  const numbers = parts.map(Number);
  const total = (list: number[]) => list.reduce((sum, p) => sum * 60 + p, 0);
  if (parts.length === 1 || parts.at(-1)!.includes(".")) return total(numbers);
  const frame = numbers.pop()!;
  return frame < Math.ceil(fps) ? (firstOf(total(numbers), fps) + frame) / fps : null;
}
