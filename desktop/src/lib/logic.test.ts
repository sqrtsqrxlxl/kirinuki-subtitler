import { expect, test } from "vitest";
import * as edit from "./edit";
import { History } from "./history";
import { Saver, type SaveState } from "./saver";
import { formatTime, parseTime } from "./time";
import type { Doc, Line } from "./types";

const line = (id: string, start: number, end: number, target = "", source = ""): Line => ({ id, start, end, target, source });
const doc = (...lines: Line[]): Doc => ({ clips: [], lines, style: {} as Doc["style"] });

test("times read back as written", () => {
  expect(formatTime(75.5)).toBe("01:15.50");
  expect(formatTime(59.999)).toBe("01:00.00");
  expect(formatTime(3725, 0)).toBe("1:02:05");
  expect(parseTime("1:02:05.25")).toBe(3725.25);
  expect(parseTime("01:15,5")).toBe(75.5);
  for (const bad of ["", "abc", "1:2:3:4", "-5", "1:"]) expect(parseTime(bad)).toBeNull();
});

test("splitting cuts text at the caret and never loses any", () => {
  const r = edit.splitLine(doc(line("a", 0, 10, "你好世界", "こんにちは")), "a", 5, 1)!;
  expect(r.doc.lines.map((l) => [l.start, l.end, l.target])).toEqual([[0, 5, "你"], [5, 10, "好世界"]]);
  expect(r.doc.lines.map((l) => l.source).join("")).toBe("こんにちは");
  expect(edit.splitLine(doc(line("a", 0, 10)), "a", 0.01)).toBeNull();
  const emoji = edit.splitLine(doc(line("a", 0, 2, "😀😀😀")), "a", 1)!;
  expect(emoji.doc.lines.map((l) => l.target).join("")).toBe("😀😀😀");
});

test("merging the last line does nothing", () => {
  const d = doc(line("a", 0, 1, "你"), line("b", 1, 2, "好"));
  expect(edit.mergeWithNext(d, "a")!.lines).toEqual([line("a", 0, 2, "你 好")]);
  expect(edit.mergeWithNext(d, "b")).toBeNull();
});

test("new lines fit in front of the next one", () => {
  const d = doc(line("a", 5, 6));
  expect(edit.insertLine(d, 4.5, 100)!.doc.lines[0]).toMatchObject({ start: 4.5, end: 5 });
  expect(edit.insertLine(d, 4.95, 100)).toBeNull();
});

test("making subtitles again only touches the chosen part", () => {
  const d = doc(line("keep1", 0, 2), line("old", 11, 12), line("keep2", 30, 31));
  const out = edit.replaceLines(d, [{ start: 10, end: 20 }], [line("new", 12, 13)]);
  expect(out.lines.map((l) => l.id)).toEqual(["keep1", "new", "keep2"]);
});

test("typing is one undo step, and undo stays undone", () => {
  let t = 0;
  const h = new History<string>(500, () => t);
  h.record("", "text");
  t = 100;
  h.record("a", "text");
  t = 5000;
  h.record("ab", "text");
  expect(h.undo("abc")).toBe("ab");
  expect(h.undo("ab")).toBe("");
  expect(h.undo("")).toBeNull();
  expect(h.redo("")).toBe("ab");
  h.record("ab", null);
  expect(h.canRedo).toBe(false);
});

test("saves never overlap and the newest document wins", async () => {
  const written: number[] = [];
  let active = 0;
  const saver = new Saver<number>(async (n) => {
    expect(++active).toBe(1);
    await new Promise((r) => setTimeout(r, 5));
    written.push(n);
    active--;
  }, () => {}, 0);
  saver.queue(1);
  const first = saver.flush();
  saver.queue(2);
  saver.queue(3);
  await Promise.all([first, saver.flush()]);
  expect(written).toEqual([1, 3]);
});

test("a failed save is kept and tried again", async () => {
  let broken = true;
  const states: SaveState[] = [];
  const written: string[] = [];
  const saver = new Saver<string>(async (d) => {
    if (broken) throw new Error("disk full");
    written.push(d);
  }, (s) => states.push(s), 10_000);
  saver.queue("x");
  await expect(saver.flush()).rejects.toThrow("disk full");
  broken = false;
  await saver.flush();
  expect(written).toEqual(["x"]);
  expect(states.at(-1)).toBe("saved");
});
