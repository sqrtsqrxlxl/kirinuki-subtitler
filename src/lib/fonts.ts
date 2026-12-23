// Subtitle files measure a font by its full height (ascent + descent), web pages by
// its em size. This is the difference, so the preview matches the exported video.
const cache = new Map<string, number>();
const canvas = document.createElement("canvas").getContext("2d")!;

export function emShare(font: string, weight: number): number {
  const key = `${weight}|${font}`;
  let share = cache.get(key);
  if (share === undefined) {
    canvas.font = `${weight} 100px ${JSON.stringify(font)}`;
    const m = canvas.measureText("字");
    share = 100 / (m.fontBoundingBoxAscent + m.fontBoundingBoxDescent || 100);
    cache.set(key, share);
  }
  return share;
}

const NAMES: Record<number, string> = { 100: "Thin", 200: "Extra light", 300: "Light", 350: "Semilight", 400: "Regular", 500: "Medium", 600: "Semibold", 700: "Bold", 800: "Extra bold", 900: "Black" };
export const weightName = (weight: number) => NAMES[weight] ?? String(weight);
/** The weight of a font that comes closest to the one asked for. */
export const nearestWeight = (weights: readonly number[], wanted: number) =>
  weights.reduce((best, w) => (Math.abs(w - wanted) < Math.abs(best - wanted) ? w : best), weights[0] ?? wanted);
