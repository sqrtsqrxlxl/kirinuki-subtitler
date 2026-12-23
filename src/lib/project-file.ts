// Choosing project files and videos in the system's own dialogs.
import { open, save } from "@tauri-apps/plugin-dialog";
import { api } from "./api";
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

// What to open next, as the id of a project; null when the user changed their mind.

/** Start a project for a video, after asking where to save it. */
export async function createFor(video: string): Promise<string | null> {
  const file = await pickProjectTarget("Save the new project as", withoutEnding(video));
  return file && (await api.createProject(video, file)).id;
}
export async function chooseNew(): Promise<string | null> {
  const video = await pickVideo("Choose the video for the new project");
  return video && createFor(video);
}
export const openFile = async (file: string) => (await api.openProject(file)).id;
export async function chooseOpen(): Promise<string | null> {
  const file = await pickProject();
  return file && openFile(file);
}
