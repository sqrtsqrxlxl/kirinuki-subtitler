<script lang="ts">
  import { getCurrentWebview } from "@tauri-apps/api/webview";
  import { ask } from "@tauri-apps/plugin-dialog";
  import { onMount } from "svelte";
  import { api } from "../lib/api";
  import { app } from "../lib/app.svelte";
  import { createFor, isProjectFile, openFile } from "../lib/project-file";
  import { formatLength } from "../lib/time";
  import type { ProjectSummary } from "../lib/types";
  import type { Pick } from "./App.svelte";
  import DarkButton from "./DarkButton.svelte";
  import Icon from "./Icon.svelte";

  let { onopen, onpick, onnew, onfile }: { onopen: (id: string) => void; onpick: (pick: Pick) => void; onnew: () => void; onfile: () => void } = $props();
  let projects = $state.raw<ProjectSummary[]>([]);
  let dragging = $state(false);

  const load = async () => {
    try {
      projects = await api.listProjects();
    } catch (e) {
      app.fail(e);
    }
  };

  const drop = (path: string) => onpick(() => (isProjectFile(path) ? openFile(path) : createFor(path)));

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
      if (payload.type === "drop" && payload.paths[0]) drop(payload.paths[0]);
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
      <button class="btn" onclick={onfile} title="Open project (Ctrl+O)"><Icon name="folder" />Open project</button>
      <button class="btn primary" onclick={onnew} title="New project (Ctrl+N)"><Icon name="plus" />New project</button>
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
  .shell > header { flex: none; display: flex; align-items: center; gap: 6px; height: 47px; padding: 0 8px 0 18px; }
  h1 { font-size: 14px; font-weight: 700; }
  main { flex: 1; margin: 0 var(--gap) var(--gap); }
  .dragging { box-shadow: var(--panel-shadow), 0 0 0 3px var(--aqua); }
  ul { flex: 1; min-height: 0; overflow: hidden auto; list-style: none; margin: 0; padding: var(--inset-body); display: grid; grid-template-columns: repeat(auto-fill, minmax(230px, 1fr)); align-content: start; gap: 12px; }
  li { position: relative; min-width: 0; }
  .project {
    width: 100%; display: block; padding: 0; text-align: left; overflow: hidden; background: var(--panel-2); border: 1px solid var(--line); border-radius: var(--radius); transition: border-color 0.1s;
  }
  .project:hover { border-color: var(--violet); }
  .picture { position: relative; display: grid; place-items: center; aspect-ratio: 16 / 9; background: var(--stage); color: var(--tag-line); }
  img { position: absolute; inset: 0; width: 100%; height: 100%; object-fit: contain; }
  .length { position: absolute; right: 6px; bottom: 6px; padding: 1px 6px; border-radius: var(--radius-small); background: var(--tag); color: var(--tag-ink); font-size: 12px; font-weight: 600; }
  .text { display: grid; gap: 2px; padding: 8px 12px; }
  .name { font-size: 14px; font-weight: 600; }
  .date { display: flex; justify-content: space-between; gap: 12px; }
  .date, .moved { font-size: 12px; color: var(--ink-3); }
  .moved { display: flex; align-items: center; gap: 6px; color: var(--warning); font-weight: 600; }
  .remove { position: absolute; right: 6px; top: 6px; opacity: 0; }
  li:hover .remove, .remove:focus-visible { opacity: 1; }
</style>
