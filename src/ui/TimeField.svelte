<script lang="ts">
  import { formatFrames, parseFrames } from "../lib/time";
  let { value, fps, label, onset }: { value: number; fps: number; label: string; onset: (t: number) => void } = $props();

  function commit(e: Event & { currentTarget: HTMLInputElement }) {
    const el = e.currentTarget;
    const t = parseFrames(el.value, fps);
    if (t !== null && formatFrames(t, fps) !== formatFrames(value, fps)) onset(t);
    el.value = formatFrames(value, fps); // what was accepted, or the old time when it was not a time
  }
</script>

<input
  class="time mono" value={formatFrames(value, fps)} aria-label={label} title={label} spellcheck="false"
  onchange={commit}
  onkeydown={(e) => e.key === "Enter" && e.currentTarget.blur()}
/>

<style>
  .time { width: 13ch; padding: 3px 5px; background: transparent; border: 1px solid transparent; user-select: text; }
  .time:hover { border-color: var(--hair); }
  .time:focus { background: var(--surface); }
</style>
