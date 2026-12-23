<script lang="ts">
  import { open as pickFile } from "@tauri-apps/plugin-dialog";
  import { api } from "../lib/api";
  import { app } from "../lib/app.svelte";
  import type { Session, Tab } from "../lib/session.svelte";
  import { VIDEO_EXTENSIONS } from "../lib/video";
  import ClipsPanel from "./ClipsPanel.svelte";
  import ExportPanel from "./ExportPanel.svelte";
  import JobBar from "./JobBar.svelte";
  import Shortcuts from "./Shortcuts.svelte";
  import StylePanel from "./StylePanel.svelte";
  import SubtitlesPanel from "./SubtitlesPanel.svelte";
  import Timeline from "./Timeline.svelte";
  import VideoPane from "./VideoPane.svelte";

  let { session, onhome }: { session: Session; onhome: () => void } = $props();
  let help = $state(false);

  const tabs: [Tab, string][] = [["clips", "1 Clips"], ["subtitles", "2 Subtitles"], ["style", "3 Style"], ["export", "4 Export"]];

  async function relink() {
    const path = await pickFile({ title: "Find the video", filters: [{ name: "Video", extensions: VIDEO_EXTENSIONS }] });
    if (!path) return;
    try {
      await api.relinkProject(session.id, path);
      app.notice = null;
      await session.prepare();
    } catch (e) {
      app.fail(e);
    }
  }

  function keydown(e: KeyboardEvent) {
    // Enter and arrows belong to the Chinese input method while it is composing.
    if (e.isComposing || e.keyCode === 229 || app.settingsOpen || help || !session.media) return;
    const el = e.target as HTMLElement;
    const typing = el.matches("textarea, select, input:not([type=checkbox], [type=radio], [type=range], [type=color])");
    const key = e.key.toLowerCase();

    const done = (action: () => void) => {
      e.preventDefault();
      action();
    };
    if (e.ctrlKey || e.metaKey) {
      if (key === "z") return done(() => (e.shiftKey ? session.redo() : session.undo()));
      if (key === "y") return done(() => session.redo());
      if (key === "s") return done(() => void session.save().catch(() => {}));
      if (key === "enter") return done(() => session.splitLine());
      return;
    }
    if (e.key === "F8" && session.line) return done(() => session.playRange(session.line!));
    if (typing) {
      if (e.key === "Escape") el.blur();
      return;
    }
    if (e.altKey) return;
    switch (key) {
      case " ": return done(() => session.toggle());
      case "i": return done(() => session.markClip("in"));
      case "o": return done(() => session.markClip("out"));
      case "[": return done(() => session.setLineEdge("start"));
      case "]": return done(() => session.setLineEdge("end"));
      case "n": return done(() => session.addLine());
      case "m": return done(() => session.mergeLine());
      case "delete": return done(() => (session.tab === "clips" ? undefined : session.deleteLine()));
      case "arrowup": return done(() => session.stepLine(-1));
      case "arrowdown": return done(() => session.stepLine(1));
      case "arrowleft": return done(() => session.seek(session.time - (e.shiftKey ? 5 : 1)));
      case "arrowright": return done(() => session.seek(session.time + (e.shiftKey ? 5 : 1)));
      case ",": return done(() => session.seek(session.time - 1 / session.media!.fps));
      case ".": return done(() => session.seek(session.time + 1 / session.media!.fps));
    }
  }
</script>

<svelte:window onkeydown={keydown} />

<div class="shell">
  <header>
    <button class="btn bare home" onclick={onhome}>← Videos</button>
    <h1 title={session.name}>{session.name}</h1>
    <span class={["quiet state", { failed: session.saveState === "failed" }]}>
      {session.saveState === "saved" ? "Saved" : session.saveState === "saving" ? "Saving" : "Not saved"}
    </span>
    <span class="grow"></span>
    <button class="btn" disabled={!session.canUndo} onclick={() => session.undo()} title="Ctrl+Z">Undo</button>
    <button class="btn" disabled={!session.canRedo} onclick={() => session.redo()} title="Ctrl+Y">Redo</button>
    <button class="btn" onclick={() => (help = true)}>Keys</button>
    <button class="btn" onclick={() => (app.settingsOpen = true)}>Settings</button>
  </header>

  {#if session.media}
    <div class="main">
      <VideoPane {session} media={session.media} />
      <section class="side">
        <div class="tabs" role="tablist">
          {#each tabs as [id, name] (id)}
            <button role="tab" aria-selected={session.tab === id} onclick={() => (session.tab = id)}>{name}</button>
          {/each}
        </div>
        <div class="tab-body">
          {#if session.tab === "clips"}<ClipsPanel {session} />
          {:else if session.tab === "subtitles"}<SubtitlesPanel {session} />
          {:else if session.tab === "style"}<StylePanel {session} />
          {:else}<ExportPanel {session} />{/if}
        </div>
      </section>
    </div>
    <JobBar />
    <Timeline {session} />
  {:else}
    <div class="waiting">
      {#if app.job}
        <JobBar />
        <p class="quiet">This is only needed the first time you open a video.</p>
      {:else}
        <p>This video could not be opened.</p>
        <div class="row">
          <button class="btn" onclick={relink}>Find the video file</button>
          <button class="btn" onclick={() => session.prepare()}>Try again</button>
        </div>
      {/if}
    </div>
  {/if}
</div>

{#if help}<Shortcuts onclose={() => (help = false)} />{/if}

<style>
  .shell { height: 100%; display: flex; flex-direction: column; }
  header { display: flex; align-items: center; gap: 8px; padding: 8px 12px; border-bottom: 1px solid var(--ink); background: var(--surface); }
  h1 { font-size: 14px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; min-width: 0; }
  .state { font-size: 12px; margin-left: 8px; white-space: nowrap; }
  .state.failed { color: var(--orange-ink); font-weight: 700; }
  .main { flex: 1; min-height: 0; display: grid; grid-template-columns: minmax(0, 1fr) clamp(400px, 38vw, 620px); }
  .side { display: flex; flex-direction: column; min-height: 0; border-left: 1px solid var(--ink); background: var(--surface); }
  .tabs { display: flex; border-bottom: 1px solid var(--hair); }
  .tabs button { flex: 1; padding: 10px 4px; background: none; border: 0; border-bottom: 3px solid transparent; font-size: 13px; font-weight: 600; color: var(--ink-2); }
  .tabs button:hover { background: var(--lilac-soft); }
  .tabs button[aria-selected="true"] { color: var(--ink); border-bottom-color: var(--orange); }
  .tab-body { flex: 1; min-height: 0; }
  .waiting { flex: 1; display: grid; gap: 14px; place-content: center; justify-items: center; }
  .row { display: flex; gap: 8px; }
</style>
