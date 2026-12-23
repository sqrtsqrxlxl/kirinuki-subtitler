// Choosing project files and videos in the system's own dialogs.
import { open, save } from "@tauri-apps/plugin-dialog";
import { VIDEO_EXTENSIONS } from "./video";

/** Keep in step with PROJECT_EXTENSION in src-tauri/src/store.rs. */
const EXTENSION = "subtitler";
const filters = [{ name: "Subtitler project", extensions: [EXTENSION] }];

export const isProjectFile = (path: string) => path.toLowerCase().endsWith(`.${EXTENSION}`);

export const pickVideo = (title: string) => open({ title, filters: [{ name: "Video", extensions: VIDEO_EXTENSIONS }] });
export const pickProject = () => open({ title: "Open project", filters });

/** `suggestion` is a path or a name; its ending doesn't matter. */
export async function pickProjectTarget(title: string, suggestion: string): Promise<string | null> {
  const path = await save({ title, filters, defaultPath: isProjectFile(suggestion) ? suggestion : `${suggestion}.${EXTENSION}` });
  return path && !isProjectFile(path) ? `${path}.${EXTENSION}` : path;
}

export const withoutEnding = (path: string) => path.replace(/\.[^.\\/]+$/, "");
