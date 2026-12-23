<script lang="ts">
  import { tick } from "svelte";
  import { api } from "../lib/api";
  import { app } from "../lib/app.svelte";
  import { pickProjectTarget, pickVideo } from "../lib/project-file";
  import { translatorOf } from "../lib/services";
  import type { Session, Tab } from "../lib/session.svelte";
  import ClipsPanel from "./ClipsPanel.svelte";
  import DarkButton from "./DarkButton.svelte";
  import ExportPanel from "./ExportPanel.svelte";
  import Icon from "./Icon.svelte";
  import JobBar from "./JobBar.svelte";
  import MarkPanel from "./MarkPanel.svelte";
  import SavePanel from "./SavePanel.svelte";
  import Shortcuts from "./Shortcuts.svelte";
  import SpeakersPanel from "./SpeakersPanel.svelte";
  import StylePanel from "./StylePanel.svelte";
  import SubtitlesPanel from "./SubtitlesPanel.svelte";
  import Timeline from "./Timeline.svelte";
  import VideoPane from "./VideoPane.svelte";

  let { session, onhome, onnew, onfile }: { session: Session; onhome: () => void; onnew: () => void; onfile: () => void } = $props();
  let help = $state(false);

  const tabs: [Tab, string][] = [["clips", "Clips"], ["subtitles", "Subtitles"], ["style", "Style"], ["export", "Export"]];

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
      const file = await pickProjectTarget("Save project as", session.file ?? session.name);
      if (!file) return;
      await session.saveAs(file);
      app.tell(`Saved as ${file}`);
    } catch (e) {
      app.fail(e);
    }
  }

  /** Everything is saved as it is made; this is for being sure. */
  async function save() {
    if (!session.file) return saveAs();
    // The session itself says when saving fails.
    await session.save().then(() => app.tell("Saved"), () => {});
  }

  // ---- the panel being worked in: the last one clicked, or reached with the keyboard

  let shell: HTMLElement;
  let active: HTMLElement | null = null;
  function activate(panel: HTMLElement | null | undefined) {
    if (!panel || panel === active) return;
    active?.removeAttribute("data-active");
    active = panel;
    panel.setAttribute("data-active", "");
  }
  const activateAt = (e: Event) => activate((e.target as Element).closest<HTMLElement>(".panel"));
  /** Every screen starts in its main panel. */
  const activateMain = () => activate(shell.querySelector<HTMLElement>(".panel.main"));
  $effect(() => {
    void session.tab;
    if (session.media && !active?.isConnected) activateMain();
  });
  async function show(tab: Tab) {
    session.tab = tab;
    await tick();
    activateMain();
  }

  // ---- the divider between video and panel

  const VIDEO_WIDTH = 432, SMALLEST = 340, PANEL = 560;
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
    if (e.isComposing || e.keyCode === 229 || document.querySelector("dialog[open]") || !session.media) return;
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
      if (key === "s") return done(() => void (e.shiftKey ? saveAs() : save()));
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
      case "escape": return done(() => (session.markIn = null));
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
      case "delete": return done(() => (session.tab === "clips" ? session.removeClip() : session.deleteLine()));
      case "arrowup": return done(() => session.stepLine(-1));
      case "arrowdown": return done(() => session.stepLine(1));
      case "arrowleft": return done(() => (e.shiftKey ? session.seek(session.time - 5) : session.stepFrame(-1)));
      case "arrowright": return done(() => (e.shiftKey ? session.seek(session.time + 5) : session.stepFrame(1)));
      case ",": return done(() => session.stepFrame(-1));
      case ".": return done(() => session.stepFrame(1));
    }
  }
</script>

<svelte:window onkeydown={keydown} />

<div class="shell" bind:this={shell} onpointerdowncapture={activateAt} onfocusincapture={activateAt}>
  <div class="band"></div>
  <header>
    <div class="left">
      <button class="btn icon" onclick={onhome} aria-label="Projects" title="Projects"><Icon name="back" /></button>
      <button class="btn icon" onclick={onnew} aria-label="New project" title="New project (Ctrl+N)"><Icon name="new" /></button>
      <button class="btn icon" onclick={onfile} aria-label="Open project" title="Open project (Ctrl+O)"><Icon name="folder" /></button>
      {#if session.file}
        <button class="btn icon" onclick={save} aria-label="Save" title="Save (Ctrl+S)"><Icon name="save" /></button>
        <button class="btn icon" onclick={saveAs} aria-label="Save as" title="Save as (Ctrl+Shift+S)"><Icon name="saveAs" /></button>
      {:else}<button class="btn" onclick={saveAs} title="Save project (Ctrl+S)"><Icon name="save" />Save project</button>{/if}
      <h1 class="cut" title={session.name}>{session.name}</h1>
    </div>
    <div class="tabs" role="tablist">
      {#each tabs as [id, name] (id)}
        <button role="tab" aria-selected={session.tab === id} onclick={() => show(id)}>{name}</button>
      {/each}
    </div>
    <div class="right">
      <button class="btn icon" disabled={!session.canUndo} onclick={() => session.undo()} aria-label="Undo" title="Undo (Ctrl+Z)"><Icon name="undo" /></button>
      <button class="btn icon" disabled={!session.canRedo} onclick={() => session.redo()} aria-label="Redo" title="Redo (Ctrl+Y)"><Icon name="redo" /></button>
      <button class="btn icon" onclick={() => (help = true)} aria-label="Keys" title="Keys"><Icon name="keys" /></button>
      <DarkButton />
      <button class="btn icon" onclick={() => (app.settingsOpen = true)} aria-label="Settings" title="Settings"><Icon name="settings" /></button>
    </div>
  </header>

  {#if session.media}
    <div class="main" bind:this={main} style:--video="{videoWidth}px">
      <div class="column">
        <VideoPane {session} media={session.media} />
        {#if session.tab === "clips"}<MarkPanel {session} />
        {:else if session.tab === "export"}<SavePanel {session} />
        {:else}<SpeakersPanel {session} />{/if}
      </div>
      <!-- The gap between the panels: a separator that can be moved is a control. -->
      <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
      <div
        class="divider" role="separator" aria-label="Size of the video" aria-orientation="vertical" aria-valuenow={videoWidth} tabindex="0"
        onpointerdown={(e) => e.currentTarget.setPointerCapture(e.pointerId)}
        onpointermove={(e) => e.currentTarget.hasPointerCapture(e.pointerId) && setVideoWidth(e.clientX - main!.getBoundingClientRect().left)}
        ondblclick={() => setVideoWidth(VIDEO_WIDTH)}
        onkeydown={dividerKey}
      ></div>
      {#if session.tab === "clips"}<ClipsPanel {session} />
      {:else if session.tab === "subtitles"}<SubtitlesPanel {session} />
      {:else if session.tab === "style"}<StylePanel {session} />
      {:else}<ExportPanel {session} />{/if}
    </div>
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

  <footer>
    {#if session.media}
      <span>{Number(session.fps.toFixed(3))} fps</span>
      <span>{session.media.width} × {session.media.height}</span>
      {#if session.media.sampleRate}<span>{session.media.sampleRate / 1000} kHz</span>{/if}
      <span class="using">Speech: Haas, this computer</span>
      <button class="using" onclick={() => (app.settingsOpen = true)} title="Settings">Translation: {translatorOf(app.settings!)}</button>
      <span class="grow"></span>
      <JobBar />
    {/if}
    <span class="grow"></span>
    <span class="cut file" title={session.file}><bdi>{session.file ?? "No project file"}</bdi></span>
    <span class={["state", { failed: session.saveState === "failed" }]}>
      {session.saveState === "saved" ? "Saved" : session.saveState === "saving" ? "Saving" : "Not saved"}
    </span>
  </footer>
</div>

{#if help}<Shortcuts onclose={() => (help = false)} />{/if}

<style>
  .shell { height: 100%; display: flex; flex-direction: column; }
  header { flex: none; display: grid; grid-template-columns: minmax(0, 1fr) auto minmax(0, 1fr); align-items: center; gap: 12px; height: 47px; padding: 0 8px; }
  .left, .right { display: flex; align-items: center; gap: 6px; min-width: 0; }
  .right { justify-content: end; }
  h1 { font-size: 14px; font-weight: 700; margin-left: 6px; }
  .tabs { display: flex; gap: 2px; padding: 2px; border-radius: var(--radius); background: var(--well); border: 1px solid var(--line); box-shadow: var(--inset); }
  .tabs button { height: 30px; padding: 0 20px; border: 0; border-radius: var(--radius-small); background: none; font-weight: 600; color: var(--ink-2); }
  .tabs button:hover:not([aria-selected="true"]) { color: var(--ink); }
  .tabs button[aria-selected="true"] { color: var(--on-violet); background: var(--violet); }
  .main { flex: 1; min-height: 0; display: grid; grid-template-columns: min(var(--video), 100vw - 580px) var(--gap) minmax(0, 1fr); padding: 0 var(--gap); }
  /* The video keeps its shape; the panel under it takes what is left. */
  .column { display: grid; grid-template-rows: minmax(150px, calc(min(var(--video), 100vw - 580px) * 9 / 16 + 57px)) minmax(134px, 1fr); gap: var(--gap); min-height: 0; overflow: clip; overflow-clip-margin: 20px; }
  .divider { cursor: col-resize; touch-action: none; border-radius: var(--radius-small); }
  .divider:hover, .divider:active { background: var(--violet); }
  .waiting { flex: 1; display: grid; gap: 12px; place-content: center; justify-items: center; }
  .row { display: flex; gap: 6px; }
  footer { flex: none; display: flex; align-items: center; gap: 20px; height: 26px; padding: 0 12px; background: var(--head); border-top: 1px solid var(--line); font-size: 12px; color: var(--ink-2); }
  footer > span:not(.file), footer > button { flex: none; }
  footer > span.grow:not(.file) { flex: 1 0 0; }
  footer button { height: 20px; padding: 0 6px; margin: 0 -6px; border: 0; border-radius: var(--radius-small); background: none; }
  footer button:hover { background: var(--line); color: var(--ink); }
  .file { flex: 0 1 auto; direction: rtl; text-align: left; }
  .state.failed { color: var(--warning); font-weight: 700; }
</style>
