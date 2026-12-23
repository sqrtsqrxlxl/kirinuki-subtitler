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

export interface Style {
  readonly font: string;
  readonly size: number;
  /** 100 to 900; 400 is regular and 700 bold. */
  readonly weight: number;
  readonly align: Align;
  readonly color: string;
  readonly outlineColor: string;
  readonly outlineWidth: number;
  readonly top: boolean;
  readonly margin: number;
  /** A free place in the picture, instead of `top` and `margin`. */
  readonly pos?: Pos;
  readonly bilingual: boolean;
}

/** Someone who talks. `color` marks them in the app; the subtitle's own colours are in `style`. */
export interface Speaker { readonly id: string; readonly name: string; readonly color: string; readonly style: Style }

export interface Doc {
  readonly clips: readonly Clip[];
  readonly lines: readonly Line[];
  readonly style: Style;
  readonly speakers: readonly Speaker[];
}

export interface Project { id: string; name: string; videoPath: string; updatedMs: number; doc: Doc }

export interface Media {
  duration: number;
  width: number;
  height: number;
  fps: number;
  hasAudio: boolean;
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
export interface CustomService { baseUrl: string; model: string; anthropic: boolean }
export interface Settings {
  provider: Provider;
  hasKey: Partial<Record<Provider, boolean>>;
  custom: CustomService;
  exportDir: string;
  speechReady: boolean;
  localReady: boolean;
  mediaUrl: string;
  version: string;
}

export type Format = "mp4" | "srt" | "ass";
export interface Piece { name: string; range: Range | null }
export interface Generated { ranges: Range[]; lines: Line[]; problem: string | null }
