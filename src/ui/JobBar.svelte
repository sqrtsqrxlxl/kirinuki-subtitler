<script lang="ts">
  import { app } from "../lib/app.svelte";
  import Icon from "./Icon.svelte";
</script>

{#if app.job}
  <div class="job" role="status">
    <span class="cut">{app.job.cancelling ? "Stopping" : app.job.message}</span>
    <progress max="1" value={app.job.fraction}></progress>
    <span class="share">{Math.floor(app.job.fraction * 100)}%</span>
    <button disabled={app.job.cancelling} onclick={() => app.cancel()} aria-label="Cancel" title="Cancel"><Icon name="close" size={14} /></button>
  </div>
{/if}

<style>
  .job { display: flex; align-items: center; gap: 10px; min-width: 0; color: var(--ink); font-weight: 600; }
  progress { flex: none; width: 220px; height: 6px; appearance: none; border: 0; border-radius: 3px; overflow: hidden; background: var(--line); }
  progress::-webkit-progress-bar { background: var(--line); }
  progress::-webkit-progress-value { background: var(--orange); border-radius: 3px; }
  .share { width: 4ch; text-align: right; }
  button { display: grid; place-items: center; width: 20px; height: 20px; padding: 0; border: 0; border-radius: 3px; background: none; color: var(--ink-2); }
  button:hover { background: var(--line); color: var(--ink); }
</style>
