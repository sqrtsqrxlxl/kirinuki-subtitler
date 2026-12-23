<script lang="ts">
  import { app } from "../lib/app.svelte";
  import Icon from "./Icon.svelte";
  const name = $derived(app.dark ? "Light colours" : "Dark colours");
</script>

<button class="btn icon" onclick={() => app.toggleDark()} aria-label={name} title={name}><Icon name={app.dark ? "sun" : "moon"} /></button>
