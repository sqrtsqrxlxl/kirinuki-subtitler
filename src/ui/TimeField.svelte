<script lang="ts">
  import { formatFrames, formatShort, parseFrames } from "../lib/time";
  import Cell from "./Cell.svelte";

  let { value, fps, label, field, editing = $bindable(), id, onset }: {
    value: number; fps: number; label: string; field: string; editing: string | null; id: string; onset: (t: number) => void;
  } = $props();

  function commit(e: Event & { currentTarget: HTMLInputElement }) {
    const t = parseFrames(e.currentTarget.value, fps);
    if (t !== null && formatFrames(t, fps) !== formatFrames(value, fps)) onset(t);
  }

  function key(e: KeyboardEvent & { currentTarget: HTMLInputElement }) {
    if (e.key === "Escape") e.currentTarget.value = formatShort(value, fps);
    if (e.key === "Enter" || e.key === "Escape") e.currentTarget.blur();
  }
</script>

<Cell {id} {field} {label} bind:editing look="dim time" value={formatShort(value, fps)} onchange={commit} onkeydown={key} />
