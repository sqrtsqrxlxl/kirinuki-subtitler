// One open project. The document lives here and only changes through `edit`.
import { ask } from "@tauri-apps/plugin-dialog";
import { api } from "./api";
import { app } from "./app.svelte";
import * as edits from "./edit";
import { History } from "./history";
import { frameAt } from "./time";
import { Saver, type SaveState } from "./saver";
import type { Doc, Format, Line, Media, Project, Range } from "./types";

export type Tab = "clips" | "subtitles" | "style" | "export";

export class Session {
  readonly id: string;
  name = $state("");
  /** The project file; null for a project from before 0.5 that has not been saved as one. */
  file = $state<string | null>(null);
  doc = $state.raw<Doc>(null!);
  media = $state.raw<Media | null>(null);
  peaks = $state.raw<Uint8Array>(new Uint8Array());
  /** Changes when the preview file does, so the player fetches it again. */
  previewVersion = $state(0);
  saveState = $state<SaveState>("saved");
  canUndo = $state(false);
  canRedo = $state(false);

  tab = $state<Tab>("clips");
  lineId = $state<string | null>(null);
  clipId = $state<string | null>(null);
  /** Whose style the Style step shows: a speaker's id, or none for lines without a speaker. */
  styleFor = $state<string | undefined>();
  /** Speakers whose subtitles are not shown on the video for now, by id; "" is nobody's. Exports have them all. */
  hidden = $state.raw<ReadonlySet<string>>(new Set());
  /** Dragged edges stick to the playhead and to other lines. */
  snap = $state(true);
  /** What to export, and where to. */
  exportWhole = $state(false);
  exportFormat = $state<Format>("mp4");
  exportFolder = $state(app.settings?.exportDir ?? "");
  /** Clips left out of the export. */
  exportSkipped = $state.raw<ReadonlySet<string>>(new Set());
  /** Start of a clip being marked, before its end is set. */
  markIn = $state<number | null>(null);

  time = $state(0);
  playing = $state(false);
  video: HTMLVideoElement | null = null;
  private stopAt: number | null = null;
  /** Where Space goes back to when it stops. */
  private returnTo = 0;

  /** Where the text cursor last was in the selected line's translation. */
  caret: number | undefined;

  private history = new History<Doc>();
  private saver: Saver<Doc>;

  constructor(project: Project, file: string | null) {
    this.file = file;
    this.id = project.id;
    this.name = project.name;
    this.doc = project.doc;
    if (project.doc.lines.length) this.tab = "subtitles";
    this.saver = new Saver(
      (doc) => api.saveDoc(this.id, doc),
      (state, error) => {
        if (state === "failed" && this.saveState !== "failed") app.fail(`Your last change is not saved yet: ${error}`);
        this.saveState = state;
      },
    );
  }

  get duration() { return this.media?.duration ?? 0; }
  get fps() { return this.media?.fps || 30; }
  get line(): Line | undefined { return this.doc.lines.find((l) => l.id === this.lineId); }

  // ---- editing

  /** Apply a change. Edits with the same `group` in quick succession undo as one. */
  edit(next: Doc | null | undefined, group: string | null = null) {
    if (!next || next === this.doc) return;
    this.history.record(this.doc, group);
    this.show(next);
  }

  private show(doc: Doc) {
    this.doc = doc;
    this.canUndo = this.history.canUndo;
    this.canRedo = this.history.canRedo;
    this.saver.queue(doc);
  }

  undo() {
    const d = this.history.undo(this.doc);
    if (d) this.show(d);
  }
  redo() {
    const d = this.history.redo(this.doc);
    if (d) this.show(d);
  }
  /** Finish the current typing or dragging step. */
  seal() { this.history.seal(); }
  save() { return this.saver.flush(); }

  /** Save under a new name or in another folder, and carry on there. */
  async saveAs(file: string) {
    await this.save();
    this.name = (await api.saveProjectAs(this.id, file)).name;
    this.file = file;
  }

  /** Give the selected line to speaker number `n`, making speakers up to that number. 0 is nobody. */
  assign(n: number) {
    const l = this.line;
    if (!l) return app.fail("Select a subtitle line first, then press the speaker's number.");
    const doc = edits.withSpeakers(this.doc, n);
    this.giveLine(l.id, doc.speakers[n - 1]?.id, doc);
  }

  giveLine(id: string, speaker: string | undefined, doc = this.doc, group: string | null = null) {
    if (doc === this.doc && doc.lines.find((l) => l.id === id)?.speaker === speaker) return;
    this.edit(edits.updateLine(doc, id, { speaker }), group);
    if (id === this.lineId) this.styleFor = speaker;
  }

  addSpeaker(): string | undefined {
    const doc = edits.withSpeakers(this.doc, this.doc.speakers.length + 1);
    if (doc === this.doc) app.fail(`There can be up to ${edits.MAX_SPEAKERS} speakers.`);
    this.edit(doc);
    return doc.speakers.at(-1)?.id;
  }

  addLine() {
    const r = edits.insertLine(this.doc, this.time, this.duration, this.line?.speaker);
    if (!r) return app.fail("There is no room for a new line here. Move the playhead to a gap.");
    this.edit(r.doc);
    this.lineId = r.id;
    this.tab = "subtitles";
  }

  /** Split the selected line at `at`, or where the playhead or the text cursor is. */
  splitLine(at?: number) {
    const l = this.line;
    if (!l) return;
    if (at !== undefined) return this.splitAt(l, at);
    const inside = this.time - l.start >= edits.MIN_LINE && l.end - this.time >= edits.MIN_LINE;
    // A cursor at the very start or end says nothing about where to split.
    const caret = this.caret && this.caret < l.target.length ? this.caret : undefined;
    const share = caret ? caret / l.target.length : 0.5;
    this.splitAt(l, inside ? this.time : l.start + (l.end - l.start) * share, caret);
  }

  private splitAt(l: Line, t: number, caret?: number) {
    const r = edits.splitLine(this.doc, l.id, t, caret);
    if (!r) return app.fail("This line is too short to split there.");
    this.edit(r.doc);
    this.lineId = r.id;
  }

  mergeLine() {
    if (this.lineId) this.edit(edits.mergeWithNext(this.doc, this.lineId));
  }

  deleteLine() {
    const i = this.doc.lines.findIndex((l) => l.id === this.lineId);
    if (i < 0) return;
    const next = this.doc.lines[i + 1] ?? this.doc.lines[i - 1];
    this.edit(edits.removeLine(this.doc, this.lineId!));
    this.lineId = next?.id ?? null;
  }

  setLineEdge(edge: "start" | "end") {
    const l = this.line;
    if (!l) return;
    if (edge === "start" ? l.end - this.time < edits.MIN_LINE : this.time - l.start < edits.MIN_LINE) {
      return app.fail(edge === "start" ? "The start must be before the line's end." : "The end must be after the line's start.");
    }
    this.edit(edits.updateLine(this.doc, l.id, { [edge]: this.time }));
  }

  markClip(edge: "in" | "out") {
    this.tab = "clips";
    if (edge === "in") {
      this.markIn = this.time;
      return;
    }
    if (this.markIn === null) return app.fail("Mark the start of the clip first (I), then its end (O).");
    this.addClip({ start: Math.min(this.markIn, this.time), end: Math.max(this.markIn, this.time) });
  }

  addClip(r: Range) {
    if (r.end - r.start < edits.MIN_CLIP) return app.fail("A clip must be at least half a second long.");
    const clip = { id: edits.newId(), title: "", start: Math.max(0, r.start), end: Math.min(this.duration, r.end) };
    this.edit(edits.addClip(this.doc, clip));
    this.clipId = clip.id;
    this.markIn = null;
  }

  /** A clip of up to a minute from the playhead on, to adjust from there. */
  addClipHere() {
    this.addClip({ start: this.time, end: this.time + 60 });
  }

  removeClip() {
    if (!this.clipId) return;
    this.edit(edits.removeClip(this.doc, this.clipId));
    this.clipId = null;
  }

  selectLine(l: Line, seek = true) {
    if (this.lineId !== l.id) this.caret = undefined;
    this.lineId = l.id;
    this.styleFor = l.speaker;
    if (seek) this.seek(l.start);
  }

  stepLine(by: 1 | -1) {
    const lines = this.doc.lines;
    const i = lines.findIndex((l) => l.id === this.lineId);
    const next = i < 0 ? (edits.linesAt(lines, this.time)[0] ?? lines.find((l) => l.start >= this.time) ?? lines.at(-1)) : lines[i + by];
    if (next) this.selectLine(next);
  }

  // ---- playback, after Aegisub: Space plays, and Space again goes back to where it started

  /** Replaced each time someone asks for a place, so the timeline knows to show it. */
  sought = $state.raw({});

  seek(t: number) {
    this.sought = {};
    this.moveTo(t);
  }

  private moveTo(t: number) {
    this.time = Math.min(Math.max(0, t), this.duration);
    this.stopAt = null;
    this.returnTo = this.time;
    // A hair later, so rounding can't show the frame before the one asked for.
    if (this.video) this.video.currentTime = this.time + 0.001;
  }

  private play() {
    this.video?.play().catch((e) => {
      // Stopping before the first frame came is not a problem.
      if (e.name !== "AbortError") app.fail(e);
    });
  }

  /** Play from here, or stop and go back to where playing began. */
  toggle() {
    if (!this.video) return;
    if (this.video.paused) {
      this.returnTo = this.time;
      this.stopAt = null;
      this.play();
    } else this.stop();
  }

  /** Play from here, or pause right here. */
  togglePause() {
    if (!this.video) return;
    this.stopAt = null;
    if (this.video.paused) {
      this.returnTo = this.time;
      this.play();
    } else this.video.pause();
  }

  /** Play again from where playing began. */
  replay() {
    this.seek(this.returnTo);
    if (this.video?.paused) this.play();
  }

  toggleHidden(speaker: string | undefined) {
    const next = new Set(this.hidden);
    if (!next.delete(speaker ?? "")) next.add(speaker ?? "");
    this.hidden = next;
  }

  private stop() {
    this.video?.pause();
    this.moveTo(this.returnTo);
  }

  /** Play a stretch once, then go back to `back`. */
  playRange(r: Range, back = r.start) {
    if (!this.video) return;
    this.seek(r.start);
    this.returnTo = back;
    this.stopAt = Math.min(r.end, this.duration);
    this.play();
  }

  /** Half a second just before or after the selected line, or at its beginning or end. */
  playAround(where: "before" | "after" | "first" | "last") {
    const l = this.line;
    if (!l) return;
    const from = { before: l.start - 0.5, after: l.end, first: l.start, last: l.end - 0.5 }[where];
    this.playRange({ start: Math.max(0, from), end: from + 0.5 }, l.start);
  }

  /** Step whole frames, landing exactly on one. */
  stepFrame(by: 1 | -1) {
    if (this.playing) this.video?.pause();
    this.seek((frameAt(this.time, this.fps) + by) / this.fps);
  }

  /** Start of the frame that is on screen at `t`. */
  frameStart(t: number) { return frameAt(t, this.fps) / this.fps; }

  private scrubTo: number | null = null;
  /** Follow a dragged playhead. One seek per frame is as fast as the picture can go. */
  scrub(t: number) {
    if (this.scrubTo === null) {
      requestAnimationFrame(() => {
        this.seek(this.frameStart(this.scrubTo!));
        this.scrubTo = null;
      });
    }
    this.scrubTo = t;
  }

  /** The player stopped, by itself or not: rest on the frame that shows. */
  paused() {
    this.playing = false;
    this.time = this.frameStart(this.time);
  }

  /** Called for every shown frame while playing. */
  tick() {
    if (!this.video || this.video.seeking || this.video.paused) return;
    this.time = this.video.currentTime;
    if (this.stopAt !== null && this.time >= this.stopAt) this.stop();
  }

  // ---- slow work

  async prepare(force = false) {
    const media = await app.run("prepare", "Opening the video", (job) => api.prepareMedia(job, this.id, force));
    if (!media) return;
    this.peaks = media.hasAudio ? await api.loadPeaks(this.id) : new Uint8Array();
    this.media = media;
    this.previewVersion++;
  }

  /** The clips that have no subtitles yet, or the whole video when there are no clips. */
  get unmade(): readonly Range[] {
    const { clips, lines } = this.doc;
    if (!clips.length) return lines.length ? [] : [this.whole];
    return clips.filter((c) => !lines.some((l) => edits.lineIn(l, c)));
  }
  get whole(): Range { return { start: 0, end: this.duration }; }

  /** Make subtitles, after asking when that replaces some. */
  async remake(ranges: readonly Range[]) {
    const n = edits.linesIn(this.doc, ranges).length;
    if (n && !(await ask(`This replaces the ${n} subtitle ${n === 1 ? "line" : "lines"} already there. You can undo it.`, { title: "Make subtitles again", okLabel: "Replace", cancelLabel: "Keep" }))) return;
    await this.makeSubtitles(ranges);
  }

  async makeSubtitles(ranges: readonly Range[]) {
    if (!app.canTranslate) {
      app.settingsOpen = true;
      return;
    }
    const made = await app.run("subtitles", "Starting", (job) => api.makeSubtitles(job, this.id, ranges, this.doc.about ?? ""));
    if (!made) return;
    this.seal();
    this.edit(edits.replaceLines(this.doc, made.ranges, made.lines));
    void this.save().catch(() => {});
    this.tab = "subtitles";
    const first = made.lines[0];
    if (first) this.selectLine(first);
    void app.reloadSettings();
    if (made.problem) app.fail(`Some lines are not translated yet. ${made.problem} Press Translate to try them again.`);
    else app.tell(`Made ${made.lines.length} subtitle lines.`);
  }

  async translate(wanted: string[]) {
    const texts = await app.run("translate", "Translating", (job) => api.translateLines(job, this.doc.lines, wanted, this.doc.about ?? ""));
    if (!texts) return;
    this.seal();
    this.edit(edits.fillTranslations(this.doc, texts));
  }
}
