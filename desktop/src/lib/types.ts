// Mirrors src-tauri/src/model.rs. Documents are never changed in place: every edit
// makes new objects, which is what lets undo simply keep the old ones.

export interface Range { readonly start: number; readonly end: number }
export interface Clip extends Range { readonly id: string; readonly title: string }
export interface Line extends Range { readonly id: string; readonly source: string; readonly target: string }

export interface Style {
  readonly font: string;
  readonly size: number;
  readonly bold: boolean;
  readonly color: string;
  readonly outlineColor: string;
  readonly outlineWidth: number;
  readonly top: boolean;
  readonly margin: number;
  readonly bilingual: boolean;
}

export interface Doc {
  readonly clips: readonly Clip[];
  readonly lines: readonly Line[];
  readonly style: Style;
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
