<script lang="ts">
  import { app } from "../lib/app.svelte";
  import { lineAt } from "../lib/edit";
  import { emShare } from "../lib/fonts";
  import type { Session } from "../lib/session.svelte";
  import { formatTime } from "../lib/time";
  import type { Media } from "../lib/types";

  let { session, media }: { session: Session; media: Media } = $props();
  let video: HTMLVideoElement;
  let boxW = $state(0);
  let boxH = $state(0);
  let volume = $state(1);

  const src = $derived(`${app.settings!.mediaUrl}/${session.id}/preview?v=${session.previewVersion}`);
  // The picture's size inside the available space.
  const fit = $derived(Math.min(boxW / media.width, boxH / media.height));
  const w = $derived(media.width * fit);
  const h = $derived(media.height * fit);

  // Same layout units as the exported file: the short side is 1080.
  const unit = $derived(Math.min(w, h) / 1080);
  const style = $derived(session.doc.style);
  const line = $derived(lineAt(session.doc.lines, session.time));
  const main = $derived(line?.target.trim() || (style.bilingual ? line?.source.trim() : ""));
  const second = $derived(style.bilingual && line?.target.trim() ? line.source.trim() : "");
  const share = $derived(emShare(style.font, style.bold));

  $effect(() => {
    session.video = video;
    return () => (session.video = null);
  });

  // Follow playback frame by frame; the browser's own event fires only 4 times a second.
  $effect(() => {
    if (!session.playing) return;
    let frame = requestAnimationFrame(function next() {
      session.tick();
      frame = requestAnimationFrame(next);
    });
    return () => cancelAnimationFrame(frame);
  });

  let converted = false;
  async function unplayable() {
    if (converted || !video.error) return;
    converted = true;
    session.playing = false;
    // The player can't show this file after all: make a copy that it can.
    await session.prepare(true);
  }

  const css = (size: number) =>
    `font-size:${size * unit * share}px;line-height:${size * unit}px;-webkit-text-stroke:${style.outlineWidth * 2 * unit}px ${style.outlineColor}`;
</script>

<section class="pane">
  <div class="stage" bind:clientWidth={boxW} bind:clientHeight={boxH}>
    <div class="picture" style:width="{w}px" style:height="{h}px">
      <!-- svelte-ignore a11y_media_has_caption -->
      <video
        bind:this={video}
        {src}
        bind:volume
        preload="auto"
        onclick={() => session.toggle()}
        onplay={() => (session.playing = true)}
        onpause={() => (session.playing = false)}
        onloadedmetadata={() => (video.currentTime = session.time)}
        onerror={unplayable}
      ></video>
      {#if main}
        <div
          class="subtitle"
          style:color={style.color}
          style:font-family={JSON.stringify(style.font)}
          style:font-weight={style.bold ? "bold" : "normal"}
          style:left="{w / 20}px"
          style:right="{w / 20}px"
          style:top={style.top ? `${style.margin * unit}px` : "auto"}
          style:bottom={style.top ? "auto" : `${style.margin * unit}px`}
        >
          <div style={css(style.size)}>{main}</div>
          {#if second}<div style={css(Math.round(style.size * 0.6))}>{second}</div>{/if}
        </div>
      {/if}
    </div>
  </div>
  <div class="controls">
    <button class="btn play" onclick={() => session.toggle()}>{session.playing ? "Pause" : "Play"}</button>
    <span class="mono">{formatTime(session.time)} / {formatTime(media.duration, 0)}</span>
    <span class="grow"></span>
    <label class="check quiet">Volume <input type="range" min="0" max="1" step="0.05" bind:value={volume} /></label>
  </div>
</section>

<style>
  .pane { display: flex; flex-direction: column; min-height: 0; min-width: 0; }
  .stage { flex: 1; min-height: 0; background: var(--well); display: grid; place-items: center; overflow: hidden; }
  .picture { position: relative; overflow: hidden; }
  video { width: 100%; height: 100%; display: block; object-fit: fill; }
  .subtitle { position: absolute; text-align: center; pointer-events: none; text-wrap: balance; paint-order: stroke fill; -webkit-text-stroke-linejoin: round; stroke-linejoin: round; }
  .subtitle div { white-space: pre-wrap; }
  .controls { display: flex; align-items: center; gap: 14px; padding: 8px 12px; background: var(--surface); border-top: 1px solid var(--hair); }
  .play { width: 76px; }
  input[type="range"] { width: 90px; accent-color: var(--violet); }
</style>
