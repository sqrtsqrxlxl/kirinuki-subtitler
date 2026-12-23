<script lang="ts">
  import { getCurrentWebview } from "@tauri-apps/api/webview";
  import { ask } from "@tauri-apps/plugin-dialog";
  import { onMount } from "svelte";
  import { api } from "../lib/api";
  import { app } from "../lib/app.svelte";
  import { isProjectFile, pickProject, pickProjectTarget, pickVideo, withoutEnding } from "../lib/project-file";
  import { formatLength } from "../lib/time";
  import type { ProjectSummary } from "../lib/types";
  import DarkButton from "./DarkButton.svelte";
  import Icon from "./Icon.svelte";

  let { onopen }: { onopen: (id: string) => void } = $props();
  let projects = $state.raw<ProjectSummary[]>([]);
  let dragging = $state(false);

  const load = async () => {
    try {
      projects = await api.listProjects();
    } catch (e) {
      app.fail(e);
    }
  };

  /** Start a project for a video, after asking where to save it. */
  async function create(video: string) {
    const file = await pickProjectTarget("Save the new project as", withoutEnding(video));
    if (file) onopen((await api.createProject(video, file)).id);
  }
  const openFile = async (file: string) => onopen((await api.openProject(file)).id);

  /** Show what goes wrong in any of these. */
  const attempt = (work: () => Promise<void>) => work().catch((e) => app.fail(e));

  const newProject = () => attempt(async () => {
    const video = await pickVideo("Choose the video for the new project");
    if (video) await create(video);
  });
  const openProject = () => attempt(async () => {
    const file = await pickProject();
    if (file) await openFile(file);
  });
  const drop = (path: string) => attempt(() => (isProjectFile(path) ? openFile(path) : create(path)));

  /** The name of the folder a file is in. */
  const folderOf = (file: string) => file.split(/[\\/]/).at(-2) ?? "";

  function enter(p: ProjectSummary) {
    if (p.fileMissing) app.fail(`The project file is not at ${p.file} any more. If you moved it, use “Open project” to find it.`);
    else onopen(p.id);
  }

  async function remove(p: ProjectSummary) {
    const sure = p.file
      ? await ask(`Take “${p.name}” off this list? The project file and the video stay where they are.`, { title: "Remove from list", okLabel: "Remove", cancelLabel: "Keep" })
      : await ask(`Delete “${p.name}” and its ${p.lines} subtitle lines? It was never saved as a file, so this can't be undone. The video is not touched.`, {
          title: "Delete project", kind: "warning", okLabel: "Delete", cancelLabel: "Keep",
        });
    if (!sure) return;
    await api.deleteProject(p.id).catch((e) => app.fail(e));
    await load();
  }

  onMount(() => {
    void load();
    const off = getCurrentWebview().onDragDropEvent(({ payload }) => {
      dragging = payload.type === "enter" || payload.type === "over";
      if (payload.type === "drop" && payload.paths[0]) void drop(payload.paths[0]);
    });
    return () => void off.then((f) => f());
  });
</script>

<div class="shell">
  <div class="band"></div>
  <header>
    <h1>Subtitler</h1>
    <span class="grow"></span>
    <DarkButton />
    <button class="btn icon" onclick={() => (app.settingsOpen = true)} aria-label="Settings" title="Settings"><Icon name="settings" /></button>
  </header>
  <main class={["panel main", { dragging }]}>
    <header>
      <h2>Projects</h2>
      <span class="grow"></span>
      <button class="btn" onclick={openProject}><Icon name="folder" />Open project</button>
      <button class="btn primary" onclick={newProject}><Icon name="plus" />New project</button>
    </header>
    <ul>
      {#each projects as p (p.id)}
        <li>
          <button class="project" onclick={() => enter(p)} title={p.file}>
            <span class="picture">
              <Icon name="film" size={32} />
              <img src="{app.settings!.mediaUrl}/{p.id}/thumb" alt="" onerror={(e) => ((e.currentTarget as HTMLElement).style.visibility = "hidden")} />
              {#if p.duration}<span class="length">{formatLength(p.duration)}</span>{/if}
            </span>
            <span class="text">
              <span class="name cut">{p.name}</span>
              {#if p.fileMissing || p.videoMissing}<span class="moved"><Icon name="warning" size={14} />{p.fileMissing ? "Project" : "Video"} not found</span>
              {:else}<span class="date"><span class="cut">{p.file ? folderOf(p.file) : "No project file"}</span><span>{new Date(p.updatedMs).toLocaleDateString()}</span></span>{/if}
            </span>
          </button>
          <button class="btn icon small remove" onclick={() => remove(p)} aria-label="{p.file ? 'Remove' : 'Delete'} {p.name}" title={p.file ? "Remove from this list" : "Delete"}><Icon name={p.file ? "close" : "trash"} /></button>
        </li>
      {/each}
    </ul>
  </main>
</div>

<style>
  .shell { height: 100%; display: flex; flex-direction: column; }
  .shell > header { flex: none; display: flex; align-items: center; gap: 8px; height: 47px; padding: 0 8px 0 14px; }
  h1 { font-size: 15px; font-weight: 700; }
  main { flex: 1; margin: 0 var(--gap) var(--gap); }
  .dragging { box-shadow: var(--panel-shadow), 0 0 0 3px var(--aqua); }
  ul { flex: 1; min-height: 0; overflow: hidden auto; list-style: none; margin: 0; padding: 16px; display: grid; grid-template-columns: repeat(auto-fill, minmax(230px, 1fr)); align-content: start; gap: 14px; }
  li { position: relative; min-width: 0; }
  .project {
    width: 100%; display: block; padding: 0; text-align: left; overflow: hidden; background: var(--btn-fill); border: 1px solid var(--btn-line); border-radius: var(--radius);
    box-shadow: inset 0 1px 0 var(--btn-shine), var(--btn-shadow); transition: border-color 0.1s, box-shadow 0.1s;
  }
  .project:hover { border-color: var(--violet); box-shadow: var(--btn-shadow), var(--halo); }
  .project:active { filter: brightness(0.94); }
  .picture { position: relative; display: grid; place-items: center; aspect-ratio: 16 / 9; background: var(--stage); color: #51467a; }
  img { position: absolute; inset: 0; width: 100%; height: 100%; object-fit: contain; }
  .length { position: absolute; right: 6px; bottom: 6px; padding: 1px 6px; border-radius: 3px; background: rgb(7 5 13 / 0.85); color: #f2eefb; font-size: 12px; font-weight: 600; }
  .text { display: grid; gap: 2px; padding: 9px 12px 10px; }
  .name { font-size: 14px; font-weight: 600; }
  .date { display: flex; justify-content: space-between; gap: 12px; }
  .date, .moved { font-size: 12px; color: var(--ink-3); }
  .moved { display: flex; align-items: center; gap: 5px; color: var(--warning); font-weight: 600; }
  .remove { position: absolute; right: 7px; top: 7px; opacity: 0; }
  li:hover .remove, .remove:focus-visible { opacity: 1; }
</style>
