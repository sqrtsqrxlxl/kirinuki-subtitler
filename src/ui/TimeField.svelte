<script lang="ts">
  import { formatFrames, formatShort, parseFrames } from "../lib/time";
  let { value, fps, label, onset }: { value: number; fps: number; label: string; onset: (t: number) => void } = $props();

  function commit(e: Event & { currentTarget: HTMLInputElement }) {
    const el = e.currentTarget;
    const t = parseFrames(el.value, fps);
    if (t !== null && formatFrames(t, fps) !== formatFrames(value, fps)) onset(t);
    el.value = formatShort(value, fps); // what was accepted, or the old time when it was not a time
  }
</script>

<input
  class="inline" value={formatShort(value, fps)} aria-label={label} title={label} spellcheck="false"
  onchange={commit}
  onkeydown={(e) => e.key === "Enter" && e.currentTarget.blur()}
/>

<style>
  .inline { width: calc(100% + 14px); padding: 0 6px; margin: 0 -7px; font-size: 12px; }
</style>
