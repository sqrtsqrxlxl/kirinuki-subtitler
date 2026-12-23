<script lang="ts">
  import { formatTime, parseTime } from "../lib/time";
  let { value, label, onset }: { value: number; label: string; onset: (t: number) => void } = $props();

  function commit(e: Event & { currentTarget: HTMLInputElement }) {
    const el = e.currentTarget;
    const t = parseTime(el.value);
    if (t !== null && formatTime(t) !== formatTime(value)) onset(t);
    el.value = formatTime(value); // what was accepted, or the old time when it was not a time
  }
</script>

<input
  class="time mono" value={formatTime(value)} aria-label={label} title={label} spellcheck="false"
  onchange={commit}
  onkeydown={(e) => e.key === "Enter" && e.currentTarget.blur()}
/>

<style>
  .time { width: 11ch; padding: 3px 5px; background: transparent; border: 1px solid transparent; user-select: text; }
  .time:hover { border-color: var(--hair); }
  .time:focus { background: var(--surface); }
</style>
