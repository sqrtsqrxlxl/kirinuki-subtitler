<script lang="ts">
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { ask } from "@tauri-apps/plugin-dialog";
  import { onMount } from "svelte";
  import { api } from "../lib/api";
  import { app } from "../lib/app.svelte";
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

  onMount(() => {
    app.start().catch((e) => app.fail(e));
    const off = win.onCloseRequested(async (e) => {
      e.preventDefault();
      if (await mayLeave()) await win.destroy();
    });
    return () => void off.then((f) => f());
  });
</script>

{#if app.settings}
  {#if session}
    {#key session}<Workspace {session} onhome={goHome} />{/key}
  {:else}
    <Home onopen={open} />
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
    display: flex; align-items: center; gap: 8px; padding: 4px 5px 4px 13px;
    background: var(--panel); border: 1px solid var(--aqua-line); border-radius: var(--radius); box-shadow: var(--panel-shadow), inset 4px 0 0 var(--aqua);
  }
  .notice.bad { border-color: var(--orange-line); box-shadow: var(--panel-shadow), inset 4px 0 0 var(--orange); }
  .notice span { flex: 1; white-space: pre-wrap; user-select: text; overflow-wrap: anywhere; font-weight: 500; }
</style>
