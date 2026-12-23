// Mirrors src-tauri/src/model.rs. Documents are never changed in place: every edit
// makes new objects, which is what lets undo simply keep the old ones.

export interface Range { readonly start: number; readonly end: number }
export interface Clip extends Range { readonly id: string; readonly title: string; readonly notes?: string }
/** The text's middle height and, depending on its alignment, its left edge, middle or right edge, as shares of the picture's width and height. */
export interface Pos { readonly x: number; readonly y: number }
export interface Line extends Range {
  readonly id: string;
  readonly source: string;
  readonly target: string;
  /** Id of who says it. Lines without one use the document's own style. */
  readonly speaker?: string;
  /** Where this one line goes, instead of where its style puts it. */
  readonly pos?: Pos;
}

export type Align = "left" | "center" | "right";
export interface Font { name: string; weights: number[] }

export type Row = "top" | "middle" | "bottom";

/** One of the nine standard places, or a free one. */
export interface Place {
  readonly align: Align;
  readonly row: Row;
  /** Distance from the top or bottom edge. */
  readonly margin: number;
  /** A free place in the picture, instead of `row` and `margin`. */
  readonly pos?: Pos;
}

/** The look of one language. */
export interface TextStyle {
  readonly font: string;
  readonly size: number;
  /** 100 to 900; 400 is regular and 700 bold. */
  readonly weight: number;
  readonly color: string;
  readonly outlineColor: string;
  readonly outlineWidth: number;
  /** How far the shadow falls; 0 is none. */
  readonly shadow: number;
}

/** The original has a place of its own, or else goes under the translation. */
export interface SourceStyle extends TextStyle { readonly place?: Place }

/** The look and place of the translation. */
export interface Style extends TextStyle, Place {
  /** Show the original under the translation. */
  readonly bilingual: boolean;
  /** The look of the original, once it has one of its own. See `sourceOf`. */
  readonly source?: SourceStyle;
}

/** Someone who talks. `color` marks them in the app; the subtitle's own colours are in `style`. */
export interface Speaker { readonly id: string; readonly name: string; readonly color: string; readonly style: Style }

export interface Doc {
  readonly clips: readonly Clip[];
  readonly lines: readonly Line[];
  readonly style: Style;
  readonly speakers: readonly Speaker[];
  /** The show and the names in it, for the translator. */
  readonly about?: string;
}

export interface Project { id: string; name: string; videoPath: string; updatedMs: number; doc: Doc }

export interface Media {
  duration: number;
  width: number;
  height: number;
  fps: number;
  hasAudio: boolean;
  /** 0 when not known. */
  sampleRate: number;
  direct: boolean;
}

export interface ProjectSummary {
  id: string;
  name: string;
  updatedMs: number;
  clips: number;
  lines: number;
  duration: number | null;
  videoMissing: boolean;
  /** The project file; null for projects from before 0.5, which the app keeps to itself. */
  file: string | null;
  fileMissing: boolean;
}

export type Provider = "deepseek" | "openai" | "anthropic" | "custom" | "local";
/** The models for translating on this computer. */
export type LocalModel = "hy-mt3-small" | "gemma4" | "hy-mt3-large";
export interface CustomService { baseUrl: string; model: string; anthropic: boolean }
export interface Settings {
  provider: Provider;
  hasKey: Partial<Record<Provider, boolean>>;
  custom: CustomService;
  exportDir: string;
  speechReady: boolean;
  local: LocalModel;
  /** The local models that are already downloaded. */
  localReady: LocalModel[];
  mediaUrl: string;
  version: string;
}

export type Format = "mp4" | "srt" | "ass";
export interface Piece { name: string; range: Range | null }
export interface Generated { ranges: Range[]; lines: Line[]; problem: string | null }
