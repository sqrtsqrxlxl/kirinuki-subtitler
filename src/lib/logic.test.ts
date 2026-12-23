import { expect, test } from "vitest";
import * as edit from "./edit";
import { History } from "./history";
import { chain, place, type Box } from "./layout";
import { Saver, type SaveState } from "./saver";
import { ramp } from "./sound";
import { formatFrames, formatTime, parseFrames } from "./time";
import type { Doc, Line } from "./types";

const line = (id: string, start: number, end: number, target = "", source = ""): Line => ({ id, start, end, target, source });
const doc = (...lines: Line[]): Doc => ({ clips: [], lines, style: { size: 72, margin: 48, outlineColor: "#000000" } as Doc["style"], speakers: [] });

test("times count whole frames and read back as written", () => {
  expect(formatTime(3725)).toBe("1:02:05");
  expect(formatFrames(75.5, 30)).toBe("00:01:15:15");
  expect(parseFrames("1:15:15", 30)).toBe(75.5);
  expect(parseFrames("1:15.5", 30)).toBe(75.5);
  expect(parseFrames("3", 30)).toBe(3);
  for (const bad of ["", "abc", "1:2:3:4:5", "-5", "1:", "1:15:30"]) expect(parseFrames(bad, 30)).toBeNull();
  for (const fps of [24000 / 1001, 25, 30000 / 1001, 60]) {
    for (const n of [0, 1, 23, 24, 100, 86_313, 172_627]) {
      const shown = formatFrames(n / fps, fps);
      expect(Math.round(parseFrames(shown, fps)! * fps), `${shown} at ${fps}`).toBe(n);
      expect(Number(shown.slice(-2))).toBeLessThan(Math.ceil(fps));
    }
  }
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

test("speakers get their own rows and colours, and leave their lines behind", () => {
  const d = edit.withSpeakers(doc(line("a", 0, 1)), 2);
  expect(d.speakers.map((s) => s.style.margin)).toEqual([48, 138]);
  expect(new Set(d.speakers.map((s) => s.color)).size).toBe(2);
  const id = d.speakers[1]!.id;
  const said = edit.updateLine(d, "a", { speaker: id });
  expect(edit.styleOf(said, said.lines[0]!)).toBe(d.speakers[1]!.style);
  const red = edit.recolorSpeaker(said, id, "#ff0000");
  expect(red.speakers[1]!.style.outlineColor).toBe("#ff0000");
  // The original follows the translation until it gets a look of its own.
  const style = red.speakers[1]!.style;
  expect(edit.sourceOf(style)).toMatchObject({ size: 43, outlineColor: "#ff0000" });
  const own = edit.updateStyle(red, id, { source: { ...edit.sourceOf(style), size: 50 } });
  expect(edit.sourceOf(edit.recolorSpeaker(own, id, "#00ff00").speakers[1]!.style)).toMatchObject({ size: 50, outlineColor: "#00ff00" });
  const gone = edit.removeSpeaker(said, id);
  expect(edit.styleOf(gone, gone.lines[0]!)).toBe(gone.style);
  expect(edit.withSpeakers(d, 99).speakers).toHaveLength(edit.MAX_SPEAKERS);
});

test("lines of different speakers may overlap when merging and adding", () => {
  const by = (l: Line, speaker: string): Line => ({ ...l, speaker });
  const d = doc(by(line("a1", 0, 2, "一"), "a"), by(line("b1", 1, 3, "二"), "b"), by(line("a2", 2.5, 4, "三"), "a"));
  const merged = edit.mergeWithNext(d, "a1")!;
  expect(merged.lines.map((l) => [l.id, l.end, l.target])).toEqual([["a1", 4, "一 三"], ["b1", 3, "二"]]);
  expect(edit.insertLine(d, 0.5, 100, "a")!.doc.lines[1]).toMatchObject({ start: 0.5, end: 2.5, speaker: "a" });
  expect(edit.splitLine(d, "a1", 1.5)!.doc.lines.map((l) => l.speaker)).toEqual(["a", "b", "a", "a"]);
});

test("overlapping subtitles stack, and one that moved up stays up", () => {
  const [a, b, c] = [line("a", 0, 2), line("b", 1, 4), line("c", 3, 5)];
  const box = (l: Line, more: Partial<Box> = {}): Box => ({ key: l.id, line: l, left: 0, width: 100, height: 80, row: "bottom", margin: 50, free: false, ...more });
  // At 3.5 s only b and c show, but b still sits where a pushed it.
  expect(chain([a, b, c], [b, c])).toEqual([a, b, c]);
  expect([...place([box(a), box(b), box(c)], 1000)]).toEqual([["a", 870], ["b", 790], ["c", 870]]);
  expect([...place([box(a, { row: "top" }), box(b, { row: "top" }), box(c, { free: true })], 1000)]).toEqual([["a", 50], ["b", 130]]);
  expect([...place([box(a, { row: "middle" }), box(b, { row: "middle" })], 1000)]).toEqual([["a", 460], ["b", 540]]);
  // Side by side there is room for both.
  expect(place([box(a), box(b, { left: 200 })], 1000).get("b")).toBe(870);
});

test("a spectrogram without colour is grey all the way, however its ends are written", () => {
  const table = ramp(["#000", "#ffffff"]);
  for (let v = 0; v < 256; v++) expect([...table.subarray(v * 4, v * 4 + 4)]).toEqual([v, v, v, 255]);
});
