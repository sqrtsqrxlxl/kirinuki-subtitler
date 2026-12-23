<script lang="ts">
  import { MAX_SPEAKERS, speakerIndex, speakerName } from "../lib/edit";
  import type { Session } from "../lib/session.svelte";
  import Chip from "./Chip.svelte";
  import Icon from "./Icon.svelte";

  let { session }: { session: Session } = $props();
  // Nobody is on the list only while there are lines nobody says.
  const who = $derived.by(() => {
    const { speakers, lines } = session.doc;
    const nobody = !speakers.length || lines.some((l) => speakerIndex(session.doc, l) < 0);
    return [...speakers.keys(), ...(nobody ? [-1] : [])];
  });

  /** On Style it chooses whose style to change; elsewhere, who says the selected line. */
  function choose(i: number) {
    const id = session.doc.speakers[i]?.id;
    if (session.tab !== "style" && session.line) session.giveLine(session.line.id, id);
    session.styleFor = id;
  }
</script>

<section class="panel">
  <header>
    <h2>Speakers</h2>
    <span class="grow"></span>
    {#if session.doc.speakers.length < MAX_SPEAKERS}
      <button class="btn icon small" onclick={() => (session.styleFor = session.addSpeaker())} aria-label="Add speaker" title="Add speaker"><Icon name="plus" /></button>
    {/if}
  </header>
  <div class="list" role="radiogroup" aria-label="Speakers">
    {#each who as i (i)}
      {const chosen = $derived(session.doc.speakers[i]?.id === session.styleFor)}
      <button class={["btn speaker", { selected: chosen }]} role="radio" aria-checked={chosen} onclick={() => choose(i)} title={i < 0 ? "0" : `${i + 1}`}>
        <Chip doc={session.doc} index={i} /><span class="cut grow">{speakerName(session.doc, i)}</span>
        {#if chosen}<Icon name="check" />{/if}
      </button>
    {/each}
  </div>
</section>

<style>
  .list { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 6px; padding: var(--inset-body); align-content: start; }
  .speaker { justify-content: start; padding: 0 8px; text-align: left; }
  .speaker :global(svg) { color: var(--violet); }
</style>
