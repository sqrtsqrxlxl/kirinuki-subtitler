<script lang="ts">
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { ask } from "@tauri-apps/plugin-dialog";
  import { onMount } from "svelte";
  import { api } from "../lib/api";
  import { app } from "../lib/app.svelte";
  import { Session } from "../lib/session.svelte";
  import Home from "./Home.svelte";
  import SettingsDialog from "./SettingsDialog.svelte";
  import Workspace from "./Workspace.svelte";

  let session = $state.raw<Session | null>(null);
  const win = getCurrentWindow();

  async function open(id: string) {
    try {
      const s = new Session(await api.loadProject(id));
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
    <button class="btn bare" onclick={() => (app.notice = null)}>Close</button>
  </div>
{/if}

<style>
  .notice {
    position: fixed; left: 50%; top: 3px; transform: translateX(-50%); z-index: 30; max-width: min(720px, 90vw);
    display: flex; align-items: center; gap: 16px; padding: 3px 6px 3px 16px;
    background: var(--surface); border: 1px solid var(--ink); border-left: 6px solid var(--aqua);
  }
  .notice.bad { border-left-color: var(--orange); }
  .notice span { white-space: pre-wrap; user-select: text; overflow-wrap: anywhere; }
</style>
