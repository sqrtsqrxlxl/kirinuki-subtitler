// The parts of the sound the timeline is looking at, fetched in tiles as needed.
import { api } from "./api";

export const SAMPLE_RATE = 16_000;
/** Samples in one tile of raw sound. */
export const SAMPLE_TILE = SAMPLE_RATE * 4;
/** Spectrogram tiles are this many columns wide and rows high. */
export const COLUMNS = 256, ROWS = 256;
const FASTEST = 512, SLOWEST = 1 / 16;

/** Keeps the most recently used tiles and fetches only what the latest view still wants. */
class Tiles<T> {
  private have = new Map<string, T>();
  private wanted = new Map<string, () => Promise<T>>();
  private running = 0;
  constructor(private limit: number, private arrived: () => void) {}

  get(key: string): T | undefined {
    const tile = this.have.get(key);
    if (tile !== undefined) {
      this.have.delete(key);
      this.have.set(key, tile);
    }
    return tile;
  }

  /** Replace the list of tiles to fetch. */
  want(tiles: Map<string, () => Promise<T>>) {
    this.wanted = tiles;
    while (this.running < 2 && this.wanted.size) void this.next();
  }

  private async next() {
    const [key, load] = this.wanted.entries().next().value!;
    this.wanted.delete(key);
    if (this.have.has(key)) return;
    this.running++;
    try {
      this.have.set(key, await load());
      if (this.have.size > this.limit) this.have.delete(this.have.keys().next().value!);
      this.arrived();
    } catch {
      // The view asks again when it moves.
    } finally {
      this.running--;
      this.want(this.wanted);
    }
  }
}

/** Colours from silent to loud as a table of 256. */
export function ramp(colours: readonly string[]): Uint8ClampedArray {
  // The build shortens #000000 to #000.
  const long = (c: string) => (c.length === 4 ? c.replace(/[^#]/g, "$&$&") : c);
  const rgb = colours.map(long).map((c) => [1, 3, 5].map((i) => parseInt(c.slice(i, i + 2), 16)));
  const out = new Uint8ClampedArray(256 * 4);
  for (let v = 0; v < 256; v++) {
    const at = (v / 255) * (rgb.length - 1), i = Math.min(Math.floor(at), rgb.length - 2);
    for (let c = 0; c < 3; c++) out[v * 4 + c] = rgb[i]![c]! + (rgb[i + 1]![c]! - rgb[i]![c]!) * (at - i);
    out[v * 4 + 3] = 255;
  }
  return out;
}

export class Sound {
  private pictures: Tiles<HTMLCanvasElement>;
  private samples: Tiles<Int16Array>;

  constructor(private id: string, private colours: Uint8ClampedArray, arrived: () => void) {
    this.pictures = new Tiles(160, arrived);
    this.samples = new Tiles(30, arrived);
  }

  /** Draw the spectrogram from `start` seconds at `zoom` pixels a second into a strip. */
  drawSpectrogram(g: CanvasRenderingContext2D, start: number, zoom: number, duration: number, y: number, width: number, height: number) {
    // One column per pixel or finer, in steps of two so that zooming reuses tiles.
    const rate = Math.min(FASTEST, Math.max(SLOWEST, 2 ** Math.ceil(Math.log2(zoom * devicePixelRatio))));
    const end = Math.min(duration, start + width / zoom);
    // On whole pixels of the screen, so that no seams show between tiles.
    const edge = (t: number) => Math.round((t - start) * zoom * devicePixelRatio) / devicePixelRatio;
    const wanted = new Map<string, () => Promise<HTMLCanvasElement>>();
    // Coarser tiles from an earlier zoom stand in until the sharp ones arrive.
    for (const r of [rate / 8, rate / 4, rate / 2, rate]) {
      const span = COLUMNS / r;
      for (let i = Math.floor(start / span); i * span < end; i++) {
        const key = `${r}:${i}`;
        const tile = this.pictures.get(key);
        const [from, to] = [edge(i * span), edge((i + 1) * span)];
        if (tile) g.drawImage(tile, from, y, to - from, height);
        else if (r === rate) wanted.set(key, () => this.loadPicture(i, r));
      }
    }
    this.pictures.want(wanted);
  }

  private async loadPicture(i: number, rate: number) {
    const loud = await api.loadSpectrogram(this.id, i * COLUMNS, COLUMNS, rate);
    const canvas = document.createElement("canvas");
    [canvas.width, canvas.height] = [COLUMNS, ROWS];
    const g = canvas.getContext("2d")!;
    const image = g.createImageData(COLUMNS, ROWS);
    for (let c = 0; c < COLUMNS; c++) {
      for (let r = 0; r < ROWS; r++) {
        const v = loud[c * ROWS + r]! * 4;
        // Low sounds at the bottom.
        image.data.set(this.colours.subarray(v, v + 4), ((ROWS - 1 - r) * COLUMNS + c) * 4);
      }
    }
    g.putImageData(image, 0, 0);
    return canvas;
  }

  /** Raw samples between two times, by tile; null where they are still on their way. */
  samplesBetween(start: number, end: number): (index: number) => number | null {
    const wanted = new Map<string, () => Promise<Int16Array>>();
    const tiles = new Map<number, Int16Array>();
    for (let i = Math.floor((start * SAMPLE_RATE) / SAMPLE_TILE); i * SAMPLE_TILE < end * SAMPLE_RATE; i++) {
      const tile = this.samples.get(String(i));
      if (tile) tiles.set(i, tile);
      else wanted.set(String(i), () => api.loadSamples(this.id, i * SAMPLE_TILE, SAMPLE_TILE));
    }
    this.samples.want(wanted);
    return (n) => tiles.get(Math.floor(n / SAMPLE_TILE))?.[n % SAMPLE_TILE] ?? null;
  }
}
