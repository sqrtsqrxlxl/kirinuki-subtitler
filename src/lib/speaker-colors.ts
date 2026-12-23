// How a speaker's colour looks in the app: bright on dark, pastel on light. The colour in the
// document stays what it is, because it also outlines their subtitles.
import { SPEAKER_COLORS } from "./edit";

export interface Shades { readonly fill: string; readonly edge: string }

const DARK: Record<string, Shades> = {}, LIGHT: Record<string, Shades> = {};
// In the order of SPEAKER_COLORS: violet, aqua, yellow, pink, orange, green, orchid, red, grey.
const LOOKS = [
  ["#a78bfa", "#6d4fd6", "#bfadf6", "#7656dd"], ["#3be0cb", "#12a594", "#97e6d9", "#1fa896"], ["#f5d547", "#c29f0a", "#fbdf8c", "#c99e12"],
  ["#f78fb3", "#d0527f", "#f8b7d0", "#d9638f"], ["#ffa56e", "#d4652a", "#ffcba8", "#d9773f"], ["#a6d97c", "#61992f", "#cbe8ad", "#74a844"],
  ["#dda3f5", "#9d57c2", "#e8ccf7", "#a868cb"], ["#f28b7d", "#c04a3a", "#f8c0b7", "#cf6a5b"], ["#bab3cd", "#7d7495", "#d8d3e6", "#8a81a5"],
] as const;
LOOKS.forEach(([fill, edge, lightFill, lightEdge], i) => {
  DARK[SPEAKER_COLORS[i]!] = { fill, edge };
  LIGHT[SPEAKER_COLORS[i]!] = { fill: lightFill, edge: lightEdge };
});

const NOBODY = { dark: { fill: "#8f86a9", edge: "#5d5478" }, light: { fill: "#d3cde2", edge: "#8a81a5" } };

/** Part of the way from one colour to another. */
function mix(from: string, to: string, share: number): string {
  const channel = (c: string, i: number) => parseInt(c.slice(i, i + 2), 16);
  return "#" + [1, 3, 5].map((i) => Math.round(channel(from, i) * (1 - share) + channel(to, i) * share).toString(16).padStart(2, "0")).join("");
}

/** `color` is a speaker's, or nothing for lines nobody says. */
export function shades(color: string | undefined, dark: boolean): Shades {
  if (!color) return NOBODY[dark ? "dark" : "light"];
  const known = (dark ? DARK : LIGHT)[color.toLowerCase()];
  return known ?? { fill: mix(color, "#ffffff", dark ? 0.4 : 0.6), edge: mix(color, "#ffffff", 0.1) };
}
