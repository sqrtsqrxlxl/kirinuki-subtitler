<script lang="ts">
  import { open as pickFolder } from "@tauri-apps/plugin-dialog";
  import type { Session } from "../lib/session.svelte";
  import Icon from "./Icon.svelte";

  let { session }: { session: Session } = $props();

  async function choose() {
    const dir = await pickFolder({ directory: true, title: "Save to", defaultPath: session.exportFolder || undefined });
    if (dir) session.exportFolder = dir;
  }
</script>

<section class="panel">
  <header><h2>Save to</h2></header>
  <div class="body">
    <div class="field folder"><Icon name="folder" /><span class="cut" title={session.exportFolder}>{session.exportFolder}</span></div>
    <button class="btn" onclick={choose}>Choose</button>
  </div>
</section>

<style>
  .body { flex: 1; display: flex; align-items: center; gap: 6px; padding: 0 8px; }
  .folder { flex: 1; min-width: 0; height: 34px; display: flex; align-items: center; gap: 8px; }
  .btn { height: 34px; }
</style>
