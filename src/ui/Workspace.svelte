<script lang="ts">
  import { api } from "../lib/api";
  import { app } from "../lib/app.svelte";
  import { pickProjectTarget, pickVideo } from "../lib/project-file";
  import type { Session, Tab } from "../lib/session.svelte";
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
    const path = await pickVideo("Find the video");
    if (!path) return;
    try {
      await api.relinkProject(session.id, path);
      app.notice = null;
      await session.prepare();
    } catch (e) {
      app.fail(e);
    }
  }

  async function saveAs() {
    try {
      const file = await pickProjectTarget("Save project as", session.name);
      if (!file) return;
      await session.saveAs(file);
      app.tell(`Saved as ${file}`);
    } catch (e) {
      app.fail(e);
    }
  }

  // ---- the divider between video and panel

  const VIDEO_WIDTH = 460, SMALLEST = 260, PANEL = 400;
  let main: HTMLElement | undefined = $state();
  let videoWidth = $state(Number(localStorage.videoWidth) || VIDEO_WIDTH);
  function setVideoWidth(px: number) {
    videoWidth = Math.round(Math.max(SMALLEST, Math.min(px, (main?.clientWidth ?? 1200) - PANEL)));
    localStorage.videoWidth = videoWidth;
  }
  function dividerKey(e: KeyboardEvent) {
    const by = { ArrowLeft: -20, ArrowRight: 20 }[e.key];
    if (!by) return;
    e.preventDefault();
    e.stopPropagation();
    setVideoWidth(videoWidth + by);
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
      if (key === "s") return done(() => void (e.shiftKey ? saveAs() : session.save().catch(() => {})));
      // Speakers also while typing.
      const digit = /^(?:Digit|Numpad)(\d)$/.exec(e.code)?.[1];
      if (digit) return done(() => session.assign(Number(digit)));
      if (key === "enter") return done(() => session.splitLine());
      return;
    }
    if (e.key === "F8" && session.line) return done(() => session.playRange(session.line!));
    if (typing) {
      if (e.key === "Escape") el.blur();
      return;
    }
    if (e.altKey) return;
    if (/^\d$/.test(key)) return done(() => session.assign(Number(key)));
    switch (key) {
      case " ": return done(() => (e.shiftKey ? session.togglePause() : session.toggle()));
      case "k": return done(() => session.togglePause());
      case "r": return done(() => session.line && session.playRange(session.line));
      case "q": return done(() => session.playAround("before"));
      case "w": return done(() => session.playAround("after"));
      case "e": return done(() => session.playAround("first"));
      case "d": return done(() => session.playAround("last"));
      case "i": return done(() => session.markClip("in"));
      case "o": return done(() => session.markClip("out"));
      case "[": return done(() => session.setLineEdge("start"));
      case "]": return done(() => session.setLineEdge("end"));
      case "n": return done(() => session.addLine());
      case "m": return done(() => session.mergeLine());
      case "delete": return done(() => (session.tab === "clips" ? undefined : session.deleteLine()));
      case "arrowup": return done(() => session.stepLine(-1));
      case "arrowdown": return done(() => session.stepLine(1));
      case "arrowleft": return done(() => session.seek(session.time - (e.shiftKey ? 1 : 5)));
      case "arrowright": return done(() => session.seek(session.time + (e.shiftKey ? 1 : 5)));
      case ",": return done(() => session.stepFrame(-1));
      case ".": return done(() => session.stepFrame(1));
    }
  }
</script>

<svelte:window onkeydown={keydown} />

<div class="shell">
  <header>
    <button class="btn bare home" onclick={onhome}>← Projects</button>
    <h1 title={session.name}>{session.name}</h1>
    <span class={["quiet state", { failed: session.saveState === "failed" }]}>
      {session.saveState === "saved" ? "Saved" : session.saveState === "saving" ? "Saving" : "Not saved"}
    </span>
    <button class="btn bare" onclick={saveAs} title="Ctrl+Shift+S">Save as</button>
    <span class="grow"></span>
    <button class="btn" disabled={!session.canUndo} onclick={() => session.undo()} title="Ctrl+Z">Undo</button>
    <button class="btn" disabled={!session.canRedo} onclick={() => session.redo()} title="Ctrl+Y">Redo</button>
    <button class="btn" onclick={() => (help = true)}>Keys</button>
    <button class="btn" onclick={() => (app.settingsOpen = true)}>Settings</button>
  </header>

  {#if session.media}
    <div class="main" bind:this={main} style:--video="{videoWidth}px">
      <VideoPane {session} media={session.media} />
      <!-- A separator that can be moved is a control. -->
      <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
      <div
        class="divider" role="separator" aria-label="Size of the video" aria-orientation="vertical" aria-valuenow={videoWidth} tabindex="0"
        onpointerdown={(e) => e.currentTarget.setPointerCapture(e.pointerId)}
        onpointermove={(e) => e.currentTarget.hasPointerCapture(e.pointerId) && setVideoWidth(e.clientX - main!.getBoundingClientRect().left)}
        ondblclick={() => setVideoWidth(VIDEO_WIDTH)}
        onkeydown={dividerKey}
      ></div>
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
  .main { flex: 1; min-height: 0; display: grid; grid-template-columns: min(var(--video), 100vw - 407px) 7px minmax(400px, 1fr); }
  .divider { cursor: col-resize; background: var(--surface); border: solid var(--hair); border-width: 0 1px; touch-action: none; }
  .divider:hover, .divider:active { background: var(--lilac); }
  .side { display: flex; flex-direction: column; min-height: 0; background: var(--surface); }
  .tabs { display: flex; border-bottom: 1px solid var(--hair); }
  .tabs button { flex: 1; padding: 10px 4px; background: none; border: 0; border-bottom: 3px solid transparent; font-size: 13px; font-weight: 600; color: var(--ink-2); }
  .tabs button:hover { background: var(--lilac-soft); }
  .tabs button[aria-selected="true"] { color: var(--ink); border-bottom-color: var(--orange); }
  .tab-body { flex: 1; min-height: 0; }
  .waiting { flex: 1; display: grid; gap: 14px; place-content: center; justify-items: center; }
  .row { display: flex; gap: 8px; }
</style>
