<script lang="ts">
  import { onMount } from "svelte";
  let { onclose }: { onclose: () => void } = $props();
  let dialog: HTMLDialogElement;
  onMount(() => dialog.showModal());

  const groups: [string, [string, string][]][] = [
    ["Playing", [["Space", "Play; again to stop and go back to where it started"], ["Shift+Space", "Play or pause right here (also K)"], ["R", "Play the selected line (F8 also while typing)"], ["Q W", "Half a second before or after the line"], ["E D", "First or last half second of the line"], ["← →", "Back or forward 5 seconds, with Shift 1"], [", .", "One frame back or forward"]]],
    ["Clips", [["I", "Clip starts here"], ["O", "Clip ends here"]]],
    ["Subtitles", [["↑ ↓", "Previous or next line"], ["Enter", "While typing: go to the next line"], ["Shift+Enter", "While typing: line break"], ["Esc", "Stop typing"], ["[ ]", "Line starts or ends here"], ["N", "New line here"], ["Ctrl+Enter", "Split the line"], ["M", "Merge with the next line"], ["Delete", "Delete the line"]]],
    ["Speakers", [["1 to 9", "Give the line to that speaker"], ["0", "Take the speaker away"], ["Ctrl+1 to 9", "The same while typing"], ["Drag", "On the video: move that speaker's subtitles, with Shift only this line"]]],
    ["Everywhere", [["Ctrl+Z", "Undo"], ["Ctrl+Y", "Redo"], ["Ctrl+Shift+S", "Save the project as another file"], ["Ctrl+Wheel", "Zoom the timeline, down to single frames"]]],
  ];
</script>

<dialog bind:this={dialog} {onclose}>
  <header><h2>Keys</h2><span class="grow"></span><button class="btn bare" onclick={() => dialog.close()}>Close</button></header>
  <div class="cols">
    {#each groups as [name, keys] (name)}
      <section>
        <h3 class="eyebrow">{name}</h3>
        <dl>{#each keys as [k, what] (k)}<dt><kbd>{k}</kbd></dt><dd>{what}</dd>{/each}</dl>
      </section>
    {/each}
  </div>
</dialog>

<style>
  dialog { width: 780px; padding: 24px; border: 1px solid var(--ink); background: var(--surface); color: var(--ink); }
  dialog::backdrop { background: rgb(13 9 24 / 0.55); }
  header { display: flex; align-items: center; margin-bottom: 16px; }
  h2 { font-size: 18px; }
  h3 { margin: 0 0 8px; }
  .cols { columns: 2; column-gap: 32px; }
  section { break-inside: avoid; margin-bottom: 20px; }
  dl { display: grid; grid-template-columns: 96px 1fr; margin: 0; border-top: 1px solid var(--hair); }
  dt, dd { margin: 0; padding: 6px 0; border-bottom: 1px solid var(--hair); }
</style>
