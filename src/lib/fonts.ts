// Subtitle files measure a font by its full height (ascent + descent), web pages by
// its em size. This is the difference, so the preview matches the exported video.
const cache = new Map<string, number>();
const canvas = document.createElement("canvas").getContext("2d")!;

export function emShare(font: string, bold: boolean): number {
  const key = `${bold}|${font}`;
  let share = cache.get(key);
  if (share === undefined) {
    canvas.font = `${bold ? "bold " : ""}100px ${JSON.stringify(font)}`;
    const m = canvas.measureText("字");
    share = 100 / (m.fontBoundingBoxAscent + m.fontBoundingBoxDescent || 100);
    cache.set(key, share);
  }
  return share;
}
