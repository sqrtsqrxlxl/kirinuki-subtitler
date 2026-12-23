<script lang="ts">
  import type { Session } from "../lib/session.svelte";
  import Icon from "./Icon.svelte";

  // The translator reads what is written here, so names come out right.
  let { session }: { session: Session } = $props();
  let open = $state(false);
</script>

<button class="btn" onclick={() => (open = true)} title="Show and names">Names</button>

{#if open}
  <dialog {@attach (el) => el.showModal()} onclose={() => { open = false; session.seal(); }}>
    <header>
      <h2>Show and names</h2>
      <span class="grow"></span>
      <button class="btn icon small" onclick={(e) => e.currentTarget.closest("dialog")!.close()} aria-label="Close" title="Close"><Icon name="close" /></button>
    </header>
    <textarea
      autofocus class="field" rows="8" value={session.doc.about ?? ""} aria-label="Show and names" spellcheck="false"
      oninput={(e) => session.edit({ ...session.doc, about: e.currentTarget.value }, "about")}
    ></textarea>
  </dialog>
{/if}

<style>
  dialog { width: 460px; }
  textarea { display: block; width: calc(100% - 2 * var(--inset-body)); height: auto; margin: var(--inset-body); padding: 8px; resize: none; line-height: 20px; user-select: text; }
</style>
