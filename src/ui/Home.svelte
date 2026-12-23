<script lang="ts">
  import { getCurrentWebview } from "@tauri-apps/api/webview";
  import { ask, open as pickFile } from "@tauri-apps/plugin-dialog";
  import { onMount } from "svelte";
  import { api } from "../lib/api";
  import { app } from "../lib/app.svelte";
  import { formatTime } from "../lib/time";
  import type { ProjectSummary } from "../lib/types";
  import { VIDEO_EXTENSIONS } from "../lib/video";

  let { onopen }: { onopen: (id: string) => void } = $props();
  let projects = $state.raw<ProjectSummary[]>([]);
  let loaded = $state(false);
  let dragging = $state(false);

  const load = async () => {
    try {
      projects = await api.listProjects();
    } catch (e) {
      app.fail(e);
    }
    loaded = true;
  };

  async function create(path: string) {
    try {
      onopen((await api.createProject(path)).id);
    } catch (e) {
      app.fail(e);
    }
  }

  async function choose() {
    const path = await pickFile({ title: "Open a video", filters: [{ name: "Video", extensions: VIDEO_EXTENSIONS }] });
    if (path) await create(path);
  }

  async function remove(p: ProjectSummary) {
    const sure = await ask(`Delete “${p.name}” and its ${p.lines} subtitle lines? The original video is not touched.`, {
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
      if (payload.type === "drop" && payload.paths[0]) void create(payload.paths[0]);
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

  <button class={["open", { dragging }]} onclick={choose}>
    <strong>Open a video</strong>
    <span class="quiet">or drop a file here</span>
  </button>

  {#if projects.length}
    <h2 class="eyebrow">Recent</h2>
    <ul>
      {#each projects as p (p.id)}
        <li>
          <button class="project" onclick={() => onopen(p.id)}>
            <img src="{app.settings!.mediaUrl}/{p.id}/thumb" alt="" onerror={(e) => ((e.currentTarget as HTMLElement).style.visibility = "hidden")} />
            <span class="name">{p.name}</span>
            <span class="quiet">
              {#if p.videoMissing}The video file has moved{:else}
                {p.clips} {p.clips === 1 ? "clip" : "clips"}, {p.lines} {p.lines === 1 ? "line" : "lines"}
              {/if}
            </span>
            <span class="mono quiet">{p.duration ? formatTime(p.duration, 0) : ""}</span>
            <span class="quiet">{new Date(p.updatedMs).toLocaleDateString()}</span>
          </button>
          <button class="btn bare" onclick={() => remove(p)} aria-label="Delete {p.name}">Delete</button>
        </li>
      {/each}
    </ul>
  {:else if loaded}
    <p class="quiet">Videos you open are kept here with their clips and subtitles.</p>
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
  .open { display: grid; gap: 4px; place-content: center; text-align: center; height: 168px; background: var(--surface); border: 1px solid var(--ink); }
  .open strong { font-size: 20px; }
  .open:hover, .open.dragging { background: var(--lilac-soft); }
  .open.dragging { outline: 3px solid var(--aqua); }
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
