import { invoke } from "@tauri-apps/api/core";
import type { CustomService, Doc, Font, Format, Generated, Line, LocalModel, Media, Piece, Project, ProjectSummary, Provider, Range, Settings } from "./types";

export const api = {
  listProjects: () => invoke<ProjectSummary[]>("list_projects"),
  createProject: (path: string, file: string) => invoke<Project>("create_project", { path, file }),
  openProject: (file: string) => invoke<Project>("open_project", { file }),
  saveProjectAs: (id: string, file: string) => invoke<Project>("save_project_as", { id, file }),
  deleteProject: (id: string) => invoke<void>("delete_project", { id }),
  loadProject: (id: string) => invoke<Project>("load_project", { id }),
  /** Null for a project from before 0.5 that the app still keeps to itself. */
  projectFile: (id: string) => invoke<string | null>("project_file", { id }),
  relinkProject: (id: string, path: string) => invoke<Project>("relink_project", { id, path }),
  saveDoc: (id: string, doc: Doc) => invoke<void>("save_doc", { id, doc }),
  loadPeaks: async (id: string) => new Uint8Array(await invoke<ArrayBuffer>("load_peaks", { id })),
  loadSpectrogram: async (id: string, first: number, columns: number, perSecond: number) =>
    new Uint8Array(await invoke<ArrayBuffer>("load_spectrogram", { id, first, columns, perSecond })),
  loadSamples: async (id: string, first: number, count: number) => new Int16Array(await invoke<ArrayBuffer>("load_samples", { id, first, count })),
  prepareMedia: (job: string, id: string, force: boolean) => invoke<Media>("prepare_media", { job, id, force }),
  makeSubtitles: (job: string, id: string, ranges: readonly Range[], about: string) => invoke<Generated>("make_subtitles", { job, id, ranges, about }),
  translateLines: (job: string, lines: readonly Line[], wanted: string[], about: string) =>
    invoke<Record<string, string>>("translate_lines", { job, lines, wanted, about }),
  exportProject: (job: string, id: string, doc: Doc, format: Format, pieces: Piece[], dir: string) =>
    invoke<string[]>("export_project", { job, id, doc, format, pieces, dir }),
  cancelJob: (id: string) => invoke<void>("cancel_job", { id }),
  getSettings: () => invoke<Settings>("get_settings"),
  saveTranslation: (provider: Provider, key: string | null, custom: CustomService, local: LocalModel) =>
    invoke<void>("save_translation", { provider, key, custom, local }),
  testTranslation: () => invoke<void>("test_translation"),
  listFonts: () => invoke<Font[]>("list_fonts"),
  logPath: () => invoke<string | null>("log_path"),
  logProblem: (message: string) => invoke<void>("log_problem", { message }),
};
