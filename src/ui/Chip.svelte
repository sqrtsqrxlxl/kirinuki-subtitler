<script lang="ts">
  import { app } from "../lib/app.svelte";
  import { shades } from "../lib/speaker-colors";
  import type { Doc } from "../lib/types";

  /** `index` of the speaker, -1 for nobody. */
  let { doc, index }: { doc: Doc; index: number } = $props();
  const look = $derived(shades(doc.speakers[index]?.color, app.dark));
</script>

<span class="chip" style:--fill={look.fill} style:--edge-color={look.edge}>{index + 1}</span>
