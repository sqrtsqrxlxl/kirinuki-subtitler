<script lang="ts">
  // One value in a table: plain text until it is double-clicked, so that a click followed by a key changes nothing.
  import type { HTMLInputAttributes } from "svelte/elements";

  let { id, field, label, value, editing = $bindable(), look = "", placeholder, lang, ...handlers }: {
    id: string; field: string; label: string; value: string;
    /** The one value being edited in this table, as `id:field`. */
    editing: string | null;
    look?: string; placeholder?: string; lang?: string;
  } & Pick<HTMLInputAttributes, "oninput" | "onchange" | "onkeydown"> = $props();
  const me = $derived(`${id}:${field}`);

  function focus(el: HTMLInputElement) {
    el.focus();
    if (look.includes("time")) el.select();
    else el.setSelectionRange(el.value.length, el.value.length);
  }
  // Going to another window for a moment is not the end of it.
  const done = () => document.hasFocus() && editing === me && (editing = null);
</script>

{#if editing === me}
  <input class={["inline", look]} data-field={field} {lang} {value} {placeholder} aria-label={label} spellcheck="false" onblur={done} {...handlers} {@attach focus} />
{:else}
  <!-- By keyboard, Enter on the selected row does the same. -->
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <span class={["cut", look, { empty: !value }]} data-text={field} {lang} ondblclick={() => (editing = me)}>{value || placeholder || "\u00a0"}</span>
{/if}

<style>
  span { line-height: 28px; }
  .name { font-size: 14px; font-weight: 600; }
  .notes { color: var(--ink-2); }
  .source:not(:focus) { color: var(--ink-3); }
  .empty { color: var(--ink-3); }
  input.time { width: calc(100% + 14px); padding: 0 6px; margin: 0 -7px; font-size: 12px; color: var(--ink); }
</style>
