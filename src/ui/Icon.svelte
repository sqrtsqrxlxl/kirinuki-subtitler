<script module lang="ts">
  /** 16 by 16, drawn with a 1.5 line unless solid. */
  const LINES = {
    back: "M10 3L5 8l5 5",
    undo: "M4 7h6a3 3 0 010 6H7M6.5 4.5L4 7l2.5 2.5",
    redo: "M12 7H6a3 3 0 000 6h3M9.5 4.5L12 7 9.5 9.5",
    settings: "M2 5h6M12.5 5H14M2 11h1.5M8 11h6M12 5a1.8 1.8 0 11-3.6 0 1.8 1.8 0 013.6 0zM7.6 11A1.8 1.8 0 114 11a1.8 1.8 0 013.6 0z",
    keys: "M1.5 4h13v8.5h-13zM4 6.8h.01M6.7 6.8h.01M9.4 6.8h.01M12 6.8h.01M5 9.9h6",
    save: "M2.5 2.5h8.5l2.5 2.5v8.5h-11zM5 2.5V6h5V2.5M5 13.5V9.5h6v4",
    saveAs: "M7 13.5H2.5v-11H11L13.5 5v1.5M5 2.5V6h5V2.5M9 13.8l.5-2.1 4-4 1.6 1.6-4 4z",
    new: "M8 13.5H3.5v-12H9L12.5 5v2.5M9 1.5V5h3.5M12 9.8v4.4M9.8 12h4.4",
    plus: "M8 3v10M3 8h10",
    minus: "M3 8h10",
    replay: "M3.2 8.6A4.9 4.9 0 108 3.2H4.6M6.6 1.2l-2 2 2 2",
    select: "M4 2.5l8.5 5.2-3.9.9-1.7 3.9z",
    split: "M2 5h12v6H2zM8 2v12",
    merge: "M2 5h4.5v6H2zM9.5 5H14v6H9.5zM6.5 8h3",
    snap: "M4 2.5v5.5a4 4 0 008 0V2.5M2.6 5h2.8M10.6 5h2.8",
    trash: "M3 4.5h10M6 4.5V3h4v1.5M4.5 4.5l.5 8.5h6l.5-8.5",
    eye: "M1.5 8S4 3.5 8 3.5 14.5 8 14.5 8 12 12.5 8 12.5 1.5 8 1.5 8zM10 8a2 2 0 11-4 0 2 2 0 014 0z",
    hidden: "M1.5 8S4 3.5 8 3.5 14.5 8 14.5 8 12 12.5 8 12.5 1.5 8 1.5 8zM3 13.5L13 2.5",
    wave: "M2.5 6.5v3M5.25 4v8M8 2.5v11M10.75 5v6M13.5 6.5v3",
    spectrogram: "M2 4.5c2-2 3.5 2 6 0s4-2 6 0M2 8.5c2-2 3.5 2 6 0s4-2 6 0M2 12.5c2-2 3.5 2 6 0s4-2 6 0",
    sun: "M8 5a3 3 0 100 6 3 3 0 000-6zM8 1.2v1.3M8 13.5v1.3M1.2 8h1.3M13.5 8h1.3M3.2 3.2l.9.9M11.9 11.9l.9.9M12.8 3.2l-.9.9M4.1 11.9l-.9.9",
    moon: "M13.5 9.6A6 6 0 016.4 2.5a6 6 0 107.1 7.1z",
    folder: "M2 4h4l1.5 1.8H14V12.5H2z",
    film: "M2 3h12v10H2zM5 3v10M11 3v10M2 6.3h3M2 9.7h3M11 6.3h3M11 9.7h3",
    check: "M3.5 8.5l3 3 6-7",
    close: "M4 4l8 8M12 4l-8 8",
    in: "M6 2.5H3.5v11H6M8 8h5M10.5 5.5L8 8l2.5 2.5",
    out: "M10 2.5h2.5v11H10M3 8h5M5.5 5.5L8 8l-2.5 2.5",
    left: "M2 4h12M2 8h8M2 12h10",
    center: "M2 4h12M4 8h8M3 12h10",
    right: "M2 4h12M6 8h8M4 12h10",
    sound: "M2 6v4h2.5L8 13V3L4.5 6zM10.5 5.8a3 3 0 010 4.4M12.3 4a5.6 5.6 0 010 8",
    muted: "M2 6v4h2.5L8 13V3L4.5 6zM11 6l4 4M15 6l-4 4",
  };
  const SOLID = {
    play: "M4.5 2.5l9 5.5-9 5.5z",
    pause: "M4 3h3v10H4zM9 3h3v10H9z",
    previous: "M12.5 3L6 8l6.5 5zM3.5 3h1.6v10H3.5z",
    next: "M3.5 3L10 8l-6.5 5zM10.9 3h1.6v10h-1.6z",
    warning: "M8 1.5l7 12.5H1zM7.2 6v4h1.6V6zM7.2 11.2v1.6h1.6v-1.6z",
  };
  export type IconName = keyof typeof LINES | keyof typeof SOLID;
</script>

<script lang="ts">
  let { name, size = 16 }: { name: IconName; size?: number } = $props();
</script>

{#if name in SOLID}
  <svg aria-hidden="true" width={size} height={size} viewBox="0 0 16 16" fill="currentColor" fill-rule="evenodd"><path d={SOLID[name as keyof typeof SOLID]} /></svg>
{:else}
  <svg aria-hidden="true" width={size} height={size} viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><path d={LINES[name as keyof typeof LINES]} /></svg>
{/if}

<style>
  svg { flex: none; display: block; }
</style>
