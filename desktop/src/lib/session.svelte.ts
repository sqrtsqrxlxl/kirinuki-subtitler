// One open project. The document lives here and only changes through `edit`.
import { api } from "./api";
import { app } from "./app.svelte";
import * as edits from "./edit";
import { History } from "./history";
import { Saver, type SaveState } from "./saver";
import type { Doc, Line, Media, Project, Range } from "./types";

export type Tab = "clips" | "subtitles" | "style" | "export";

export class Session {
  readonly id: string;
  readonly name: string;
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
  /** Start of a clip being marked, before its end is set. */
  markIn = $state<number | null>(null);

  time = $state(0);
  playing = $state(false);
  video: HTMLVideoElement | null = null;
  private stopAt: number | null = null;

  /** Where the text cursor last was in the selected line's translation. */
  caret: number | undefined;

  private history = new History<Doc>();
  private saver: Saver<Doc>;

  constructor(project: Project) {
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

  addLine() {
    const r = edits.insertLine(this.doc, this.time, this.duration);
    if (!r) return app.fail("There is no room for a new line here. Move the playhead to a gap.");
    this.edit(r.doc);
    this.lineId = r.id;
    this.tab = "subtitles";
  }

  splitLine() {
    const l = this.line;
    if (!l) return;
    const inside = this.time - l.start >= edits.MIN_LINE && l.end - this.time >= edits.MIN_LINE;
    // A cursor at the very start or end says nothing about where to split.
    const caret = this.caret && this.caret < l.target.length ? this.caret : undefined;
    const share = caret ? caret / l.target.length : 0.5;
    const r = edits.splitLine(this.doc, l.id, inside ? this.time : l.start + (l.end - l.start) * share, caret);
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

  selectLine(l: Line, seek = true) {
    if (this.lineId !== l.id) this.caret = undefined;
    this.lineId = l.id;
    if (seek) this.seek(l.start);
  }

  stepLine(by: 1 | -1) {
    const lines = this.doc.lines;
    const i = lines.findIndex((l) => l.id === this.lineId);
    const next = i < 0 ? (edits.lineAt(lines, this.time) ?? lines.find((l) => l.start >= this.time) ?? lines.at(-1)) : lines[i + by];
    if (next) this.selectLine(next);
  }

  // ---- playback

  seek(t: number) {
    this.time = Math.min(Math.max(0, t), this.duration);
    this.stopAt = null;
    if (this.video) this.video.currentTime = this.time;
  }

  toggle() {
    if (!this.video) return;
    this.stopAt = null;
    if (this.video.paused) void this.video.play().catch(app.fail.bind(app));
    else this.video.pause();
  }

  playRange(r: Range) {
    if (!this.video) return;
    this.seek(r.start);
    this.stopAt = r.end;
    void this.video.play().catch(app.fail.bind(app));
  }

  /** Called for every shown frame while playing. */
  tick() {
    if (!this.video || this.video.seeking) return;
    this.time = this.video.currentTime;
    if (this.stopAt !== null && this.time >= this.stopAt) {
      this.stopAt = null;
      this.video.pause();
    }
  }

  // ---- slow work

  async prepare(force = false) {
    const media = await app.run("prepare", "Opening the video", (job) => api.prepareMedia(job, this.id, force));
    if (!media) return;
    this.peaks = media.hasAudio ? await api.loadPeaks(this.id) : new Uint8Array();
    this.media = media;
    this.previewVersion++;
  }

  async makeSubtitles(ranges: readonly Range[]) {
    if (!app.settings?.hasKey[app.settings.provider] && app.settings?.provider !== "custom") {
      app.settingsOpen = true;
      return;
    }
    const made = await app.run("subtitles", "Starting", (job) => api.makeSubtitles(job, this.id, ranges));
    if (!made) return;
    this.seal();
    this.edit(edits.replaceLines(this.doc, made.ranges, made.lines));
    void this.save().catch(() => {});
    this.tab = "subtitles";
    const first = made.lines[0];
    if (first) this.selectLine(first);
    void app.reloadSettings();
    if (made.problem) app.fail(`Some lines are not translated yet. ${made.problem} Use “Translate missing” to try them again.`);
    else app.tell(`Made ${made.lines.length} subtitle lines.`);
  }

  async translate(wanted: string[]) {
    const texts = await app.run("translate", "Translating", (job) => api.translateLines(job, this.doc.lines, wanted));
    if (!texts) return;
    this.seal();
    this.edit(edits.fillTranslations(this.doc, texts));
  }
}
