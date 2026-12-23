<script lang="ts">
  import { app } from "../lib/app.svelte";
  import Icon from "./Icon.svelte";
</script>

{#if app.job}
  <div class="job" role="status">
    <span class="cut">{app.job.cancelling ? "Stopping" : app.job.message}</span>
    <progress max="1" value={app.job.fraction}></progress>
    <span class="share">{Math.floor(app.job.fraction * 100)}%</span>
    <button class="bare" disabled={app.job.cancelling} onclick={() => app.cancel()} aria-label="Cancel" title="Cancel"><Icon name="close" size={14} /></button>
  </div>
{/if}

<style>
  .job { display: flex; align-items: center; gap: 12px; min-width: 0; color: var(--ink); font-weight: 600; }
  progress { flex: none; width: 220px; height: 6px; appearance: none; border: 0; border-radius: 3px; overflow: hidden; background: var(--line); }
  progress::-webkit-progress-bar { background: var(--line); }
  progress::-webkit-progress-value { background: var(--orange); border-radius: 3px; }
  .share { width: 4ch; text-align: right; }
</style>
