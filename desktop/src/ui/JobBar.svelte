<script lang="ts">
  import { app } from "../lib/app.svelte";
</script>

{#if app.job}
  <div class="job" role="status">
    <span class="text">{app.job.cancelling ? "Stopping" : app.job.message}</span>
    <progress max="1" value={app.job.fraction}></progress>
    <span class="mono">{Math.floor(app.job.fraction * 100)}%</span>
    <button class="btn" disabled={app.job.cancelling} onclick={() => app.cancel()}>Cancel</button>
  </div>
{/if}

<style>
  .job { display: flex; align-items: center; gap: 14px; padding: 8px 12px; background: var(--lilac-soft); border-top: 1px solid var(--hair); min-width: 520px; }
  .text { font-weight: 600; min-width: 200px; }
  progress { flex: 1; height: 8px; appearance: none; border: 0; background: var(--surface); }
  progress::-webkit-progress-bar { background: var(--surface); }
  progress::-webkit-progress-value { background: var(--violet); }
  .mono { width: 4ch; text-align: right; }
</style>
