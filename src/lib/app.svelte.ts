// State shared by the whole window: settings, messages and the one slow job.
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { api } from "./api";
import { newId } from "./edit";
import type { Settings } from "./types";

export type JobKind = "prepare" | "subtitles" | "translate" | "export";

/** A button on a notice. */
export interface Action { name: string; run: () => void }

class AppState {
  /** The colour scheme: what was last chosen with the button, or else the system's. */
  dark = $state(false);

  settings = $state.raw<Settings | null>(null);
  settingsOpen = $state(false);
  /** Whether the chosen way of translating has what it needs. */
  canTranslate = $derived.by(() => {
    const s = this.settings;
    return !!s && (s.provider === "custom" || s.provider === "local" || !!s.hasKey[s.provider]);
  });
  notice = $state.raw<{ text: string; bad: boolean; action?: Action } | null>(null);
  job = $state<{ id: string; kind: JobKind; fraction: number; message: string; cancelling: boolean } | null>(null);

  /** Call before anything is drawn. */
  startColours() {
    const system = matchMedia("(prefers-color-scheme: dark)");
    const chosen = localStorage.theme;
    this.show(chosen ? chosen === "dark" : system.matches);
    if (chosen) this.colourTitleBar();
    system.addEventListener("change", () => !localStorage.theme && this.show(system.matches));
  }

  private show(dark: boolean) {
    document.documentElement.dataset.theme = dark ? "dark" : "light"; // first, because the timeline reads its colours from there
    this.dark = dark;
  }

  toggleDark() {
    this.show(!this.dark);
    localStorage.theme = this.dark ? "dark" : "light";
    this.colourTitleBar();
  }

  private colourTitleBar() {
    void getCurrentWindow().setTheme(this.dark ? "dark" : "light").catch(() => {});
  }

  async start() {
    await listen<{ id: string; fraction: number; message: string }>("progress", ({ payload }) => {
      if (this.job?.id !== payload.id) return;
      this.job.fraction = payload.fraction;
      if (payload.message) this.job.message = payload.message;
    });
    await this.reloadSettings();
  }

  async reloadSettings() {
    this.settings = await api.getSettings();
  }

  tell(text: string, action?: Action) {
    this.notice = { text, bad: false, action };
  }

  fail(e: unknown) {
    this.notice = { text: e instanceof Error ? e.message : String(e), bad: true };
  }

  /** Run a slow task with progress and Cancel. Undefined if it failed, was cancelled, or another is running. */
  async run<T>(kind: JobKind, message: string, work: (job: string) => Promise<T>): Promise<T | undefined> {
    if (this.job) {
      this.fail("Something else is still running. Wait for it to finish or cancel it.");
      return undefined;
    }
    const id = newId();
    this.job = { id, kind, fraction: 0, message, cancelling: false };
    this.notice = null;
    try {
      return await work(id);
    } catch (e) {
      if (String(e) !== "cancelled") this.fail(e);
      return undefined;
    } finally {
      this.job = null;
    }
  }

  cancel() {
    if (!this.job) return;
    this.job.cancelling = true;
    void api.cancelJob(this.job.id);
  }
}

export const app = new AppState();
