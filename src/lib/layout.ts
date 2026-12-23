// Where subtitles go when several are on screen, by the same rule as the exported video:
// each keeps the place it got when it appeared, and a new one moves out of the way of
// those already there. Lines with a free position stay exactly where they were put.
import type { Line, Row } from "./types";

export interface Box { readonly key: string; readonly line: Line; readonly left: number; readonly width: number; readonly height: number; readonly row: Row; readonly margin: number; readonly free: boolean }

/** The lines whose places decide where `shown` go: everything that was on screen when each appeared, and so on back. */
export function chain(lines: readonly Line[], shown: readonly Line[]): Line[] {
  const needed = new Set(shown);
  for (const l of needed) {
    for (const other of lines) {
      if (other.start > l.start) break;
      if (other !== l && other.end > l.start && !needed.has(other) && comesBefore(lines, other, l)) needed.add(other);
    }
  }
  return lines.filter((l) => needed.has(l));
}

const comesBefore = (lines: readonly Line[], a: Line, b: Line) => a.start < b.start || (a.start === b.start && lines.indexOf(a) < lines.indexOf(b));

/** Top edge of each box, by its key. `boxes` in order of appearance; free ones are left out. */
export function place(boxes: readonly Box[], pictureHeight: number): Map<string, number> {
  const tops = new Map<string, number>();
  const placed: { box: Box; y: number }[] = [];
  for (const box of boxes) {
    if (box.free) continue;
    let y = { top: box.margin, middle: (pictureHeight - box.height) / 2, bottom: pictureHeight - box.margin - box.height }[box.row];
    const there = placed.filter((p) => p.box.line.end > box.line.start && p.box.left < box.left + box.width && box.left < p.box.left + p.box.width);
    for (let moved = true; moved; ) {
      moved = false;
      for (const p of there) {
        // Touching by less than a hair is rounding, not overlap.
        if (y + box.height <= p.y + 0.5 || y >= p.y + p.box.height - 0.5) continue;
        y = box.row !== "bottom" ? p.y + p.box.height : p.y - box.height;
        moved = true;
      }
    }
    placed.push({ box, y });
    tops.set(box.key, y);
  }
  return tops;
}
