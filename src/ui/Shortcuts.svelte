<script lang="ts">
  import { onMount } from "svelte";
  import Icon from "./Icon.svelte";
  let { onclose }: { onclose: () => void } = $props();
  let dialog: HTMLDialogElement;
  onMount(() => dialog.showModal());

  const groups: [string, [string, string][]][] = [
    ["Playing", [["Space", "Play; again to stop and go back to where it started"], ["Shift+Space", "Play or pause right here (also K)"], ["R", "Play the selected line (F8 also while typing)"], ["Q W", "Half a second before or after the line"], ["E D", "First or last half second of the line"], ["← →", "One frame back or forward (also , and .)"], ["Shift+← →", "Back or forward 5 seconds"]]],
    ["Clips", [["I", "Clip starts here"], ["O", "Clip ends here"], ["Enter", "Change its name (or double-click)"], ["Delete", "Remove the clip"]]],
    ["Subtitles", [["↑ ↓", "Previous or next line"], ["Enter", "Edit the Chinese (or double-click); again for the next line"], ["Shift+Enter", "While typing: line break"], ["Esc", "Stop typing"], ["[ ]", "Line starts or ends here"], ["N", "New line here"], ["Ctrl+Enter", "Split the line"], ["M", "Merge with the next line"], ["Delete", "Delete the line"]]],
    ["Speakers", [["1 to 9", "Give the line to that speaker"], ["0", "Take the speaker away"], ["Ctrl+1 to 9", "The same while typing"], ["Drag", "On the video: move that speaker's subtitles, with Shift only this line. The corners change the size"]]],
    ["Everywhere", [["Ctrl+Z", "Undo"], ["Ctrl+Y", "Redo"], ["Ctrl+N", "New project"], ["Ctrl+O", "Open a project"], ["Ctrl+S", "Save the project"], ["Ctrl+Shift+S", "Save the project as another file"], ["Ctrl+Wheel", "Zoom the timeline, down to single frames"]]],
  ];
</script>

<dialog bind:this={dialog} {onclose}>
  <header><h2>Keys</h2><span class="grow"></span><button class="btn icon small" onclick={() => dialog.close()} aria-label="Close" title="Close"><Icon name="close" /></button></header>
  <div class="cols">
    {#each groups as [name, keys] (name)}
      <section>
        <h3>{name}</h3>
        <dl>{#each keys as [k, what] (k)}<dt><kbd>{k}</kbd></dt><dd>{what}</dd>{/each}</dl>
      </section>
    {/each}
  </div>
</dialog>

<style>
  dialog { width: 800px; }
  .cols { columns: 2; column-gap: 24px; padding: var(--inset-body); }
  section { break-inside: avoid; margin-bottom: 12px; }
  h3 { margin-bottom: 6px; }
  dl { display: grid; grid-template-columns: 112px 1fr; margin: 0; border-top: 1px solid var(--line-2); }
  dt, dd { margin: 0; padding: 5px 0; border-bottom: 1px solid var(--line-2); }
  dd { align-self: stretch; display: flex; align-items: center; color: var(--ink-2); }
</style>
