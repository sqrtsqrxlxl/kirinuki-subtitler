<script lang="ts">
  import type { Session } from "../lib/session.svelte";
  import { formatShort } from "../lib/time";
  import Icon from "./Icon.svelte";

  let { session }: { session: Session } = $props();
  // The clip being marked, else the selected one.
  const clip = $derived(session.doc.clips.find((c) => c.id === session.clipId));
  const start = $derived(session.markIn ?? clip?.start);
  const end = $derived(session.markIn === null ? clip?.end : undefined);
  const show = (t: number | undefined) => (t === undefined ? "--:--:--" : formatShort(t, session.fps));
</script>

<section class="panel" aria-label="Mark a clip">
  <div class="marks">
    <button class={["btn", { set: start !== undefined }]} onclick={() => session.markClip("in")} title="I"><span class="name"><Icon name="in" />In</span><span class="time">{show(start)}</span></button>
    <button class={["btn", { set: end !== undefined }]} disabled={session.markIn === null} onclick={() => session.markClip("out")} title="O"><span class="name"><Icon name="out" />Out</span><span class="time">{show(end)}</span></button>
  </div>
</section>

<style>
  .marks { flex: 1; display: flex; align-items: center; gap: 6px; padding: 7px; }
  .btn { flex: 1; flex-direction: column; gap: 4px; height: 70px; }
  .btn:disabled { opacity: 1; }
  .btn.set { border-color: var(--aqua); }
  .name { display: flex; align-items: center; gap: 6px; font-weight: 500; color: var(--ink-2); }
  .time { font-size: 17px; font-weight: 700; color: var(--ink-3); }
  .set .time { color: var(--ink); }
</style>
