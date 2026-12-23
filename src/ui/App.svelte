<script module lang="ts">
  /** Asks for a project: its id, or null when the user changed their mind. */
  export type Pick = () => Promise<string | null>;
</script>

<script lang="ts">
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { ask } from "@tauri-apps/plugin-dialog";
  import { onMount } from "svelte";
  import { api } from "../lib/api";
  import { app } from "../lib/app.svelte";
  import { chooseNew, chooseOpen } from "../lib/project-file";
  import { Session } from "../lib/session.svelte";
  import Home from "./Home.svelte";
  import Icon from "./Icon.svelte";
  import SettingsDialog from "./SettingsDialog.svelte";
  import Workspace from "./Workspace.svelte";

  let session = $state.raw<Session | null>(null);
  const win = getCurrentWindow();

  async function open(id: string) {
    try {
      const s = new Session(await api.loadProject(id), await api.projectFile(id));
      session = s;
      await s.prepare();
    } catch (e) {
      app.fail(e);
    }
  }

  /** True when it is fine to leave: nothing running, everything saved. */
  async function mayLeave(): Promise<boolean> {
    if (app.job && app.job.kind !== "prepare") {
      if (!(await ask("Work is still running. Stop it?", { title: "Subtitler", kind: "warning", okLabel: "Stop it", cancelLabel: "Keep going" }))) return false;
    }
    app.cancel();
    try {
      await session?.save();
      return true;
    } catch (e) {
      return ask(`Your last changes could not be saved.\n\n${e}\n\nLeave anyway and lose them?`, {
        title: "Subtitler", kind: "error", okLabel: "Leave anyway", cancelLabel: "Stay",
      });
    }
  }

  $effect(() => void win.setTitle(session ? `${session.name} - Subtitler` : "Subtitler"));

  // Good news goes away by itself; problems stay until closed.
  $effect(() => {
    const shown = app.notice;
    if (!shown || shown.bad) return;
    const timer = setTimeout(() => app.notice === shown && (app.notice = null), 5000);
    return () => clearTimeout(timer);
  });

  async function goHome() {
    if (!(await mayLeave())) return;
    session = null;
    app.notice = null;
  }

  let picking = false;
  /** Go to another project, from the list or from inside one. What is open is saved first. */
  async function goTo(pick: Pick) {
    if (picking) return;
    picking = true;
    try {
      if (session && !(await mayLeave())) return;
      const id = await pick();
      if (!id) return;
      // Changes made meanwhile, and a stopped job that is still winding down.
      await session?.save();
      for (let i = 0; app.job && i < 100; i++) await new Promise((r) => setTimeout(r, 50));
      app.notice = null;
      void open(id);
    } catch (e) {
      app.fail(e);
    } finally {
      picking = false;
    }
  }
  const newProject = () => goTo(chooseNew);
  const openProject = () => goTo(chooseOpen);

  function keydown(e: KeyboardEvent) {
    if (!(e.ctrlKey || e.metaKey) || e.shiftKey || e.altKey || e.isComposing || document.querySelector("dialog[open]")) return;
    const go = { n: newProject, o: openProject }[e.key.toLowerCase()];
    if (!go) return;
    e.preventDefault();
    void go();
  }

  onMount(() => {
    app.start().catch((e) => app.fail(e));
    const off = win.onCloseRequested(async (e) => {
      e.preventDefault();
      if (await mayLeave()) await win.destroy();
    });
    return () => void off.then((f) => f());
  });
</script>

<svelte:window onkeydown={keydown} />

{#if app.settings}
  {#if session}
    {#key session}<Workspace {session} onhome={goHome} onnew={newProject} onfile={openProject} />{/key}
  {:else}
    <Home onopen={open} onpick={goTo} onnew={newProject} onfile={openProject} />
  {/if}
{/if}

{#if app.settingsOpen && app.settings}<SettingsDialog />{/if}

{#if app.notice}
  <div class={["notice", { bad: app.notice.bad }]} role={app.notice.bad ? "alert" : "status"}>
    <span>{app.notice.text}</span>
    {#if app.notice.action}<button class="btn small" onclick={app.notice.action.run}>{app.notice.action.name}</button>{/if}
    <button class="btn icon small" onclick={() => (app.notice = null)} aria-label="Close" title="Close"><Icon name="close" /></button>
  </div>
{/if}

<style>
  /* Over the empty middle of the main panel's header, clear of the tabs and the buttons. */
  .notice {
    position: fixed; left: 58%; top: 54px; transform: translateX(-50%); z-index: 30; max-width: min(600px, 90vw);
    display: flex; align-items: center; gap: 6px; padding: 4px 6px 4px 16px;
    background: var(--panel); border: 1px solid var(--aqua-line); border-radius: var(--radius); box-shadow: var(--panel-shadow), inset 4px 0 0 var(--aqua);
  }
  .notice.bad { border-color: var(--orange-line); box-shadow: var(--panel-shadow), inset 4px 0 0 var(--orange); }
  .notice span { flex: 1; white-space: pre-wrap; user-select: text; overflow-wrap: anywhere; }
</style>
