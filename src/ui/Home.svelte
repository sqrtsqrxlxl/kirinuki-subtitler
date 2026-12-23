<script lang="ts">
  import { getCurrentWebview } from "@tauri-apps/api/webview";
  import { ask } from "@tauri-apps/plugin-dialog";
  import { onMount } from "svelte";
  import { api } from "../lib/api";
  import { app } from "../lib/app.svelte";
  import { isProjectFile, pickProject, pickProjectTarget, pickVideo, withoutEnding } from "../lib/project-file";
  import { formatTime } from "../lib/time";
  import type { ProjectSummary } from "../lib/types";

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

<main>
  <header>
    <h1>Subtitler<i>.</i></h1>
    <span class="grow"></span>
    <button class="btn" onclick={() => (app.settingsOpen = true)}>Settings</button>
  </header>
  <div class="band"><span></span><span></span><span></span><span></span></div>

  <div class={["start", { dragging }]}>
    <button onclick={newProject}><strong>New project</strong></button>
    <button onclick={openProject}><strong>Open project</strong></button>
  </div>

  {#if projects.length}
    <h2 class="eyebrow">Recent projects</h2>
    <ul>
      {#each projects as p (p.id)}
        <li>
          <button class="project" onclick={() => enter(p)} title={p.file}>
            <img src="{app.settings!.mediaUrl}/{p.id}/thumb" alt="" onerror={(e) => ((e.currentTarget as HTMLElement).style.visibility = "hidden")} />
            <span class="name">{p.name}</span>
            <span class="quiet">
              {#if p.fileMissing}The project file has moved{:else if p.videoMissing}The video file has moved{:else}
                {p.clips} {p.clips === 1 ? "clip" : "clips"}, {p.lines} {p.lines === 1 ? "line" : "lines"}
              {/if}
            </span>
            <span class="mono quiet">{p.duration ? formatTime(p.duration, 0) : ""}</span>
            <span class="quiet">{new Date(p.updatedMs).toLocaleDateString()}</span>
          </button>
          <button class="btn bare" onclick={() => remove(p)} aria-label="{p.file ? 'Remove' : 'Delete'} {p.name}">{p.file ? "Remove" : "Delete"}</button>
        </li>
      {/each}
    </ul>
  {/if}
</main>

<style>
  main { height: 100%; overflow-y: auto; padding: 32px max(32px, calc(50vw - 480px)); display: grid; gap: 20px; align-content: start; }
  header { display: flex; align-items: center; }
  h1 { font-size: 24px; letter-spacing: -0.02em; }
  h1 i { font-style: normal; color: var(--orange); }
  .band { height: 6px; display: grid; grid-template-columns: 3fr 2.2fr 1.4fr 1.6fr; }
  .band span:nth-child(1) { background: var(--violet); }
  .band span:nth-child(2) { background: var(--lilac); }
  .band span:nth-child(3) { background: var(--orange); }
  .band span:nth-child(4) { background: var(--aqua); }
  .start { display: grid; grid-template-columns: 1fr 1fr; gap: 20px; }
  .start button { display: grid; gap: 4px; place-content: center; text-align: center; height: 140px; background: var(--surface); border: 1px solid var(--ink); }
  .start strong { font-size: 20px; }
  .start button:hover, .dragging button { background: var(--lilac-soft); }
  .dragging button { outline: 3px solid var(--aqua); }
  h2 { margin-top: 12px; }
  ul { list-style: none; margin: 0; padding: 0; border-top: 1px solid var(--hair); }
  li { display: flex; align-items: center; border-bottom: 1px solid var(--hair); }
  .project {
    flex: 1; min-width: 0; display: grid; grid-template-columns: 96px minmax(0, 1fr) 170px 80px 90px; gap: 16px; align-items: center;
    padding: 8px 0; background: none; border: 0; text-align: left;
  }
  .project:hover { background: var(--lilac-soft); }
  img { width: 96px; height: 54px; object-fit: cover; background: var(--well); display: block; }
  .name { font-weight: 600; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
</style>
