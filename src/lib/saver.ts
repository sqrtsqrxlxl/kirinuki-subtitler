export type SaveState = "saved" | "saving" | "failed";

/**
 * The only thing that writes a project to disk. Saves run one at a time and always
 * write the newest document, so an older one can never land on top of it.
 */
export class Saver<T> {
  private waiting: { doc: T } | null = null;
  private running: Promise<void> | null = null;
  private timer: ReturnType<typeof setTimeout> | undefined;

  constructor(
    private write: (doc: T) => Promise<void>,
    private onState: (state: SaveState, error?: unknown) => void,
    private delay = 400,
  ) {}

  queue(doc: T): void {
    this.waiting = { doc };
    this.onState("saving");
    clearTimeout(this.timer);
    this.timer = setTimeout(() => void this.flush().catch(() => {}), this.delay);
  }

  /** Save now, and resolve once everything queued is on disk. Rejects if it could not be. */
  async flush(): Promise<void> {
    clearTimeout(this.timer);
    while (this.running || this.waiting) {
      if (this.running) {
        await this.running.catch(() => {});
        continue;
      }
      const { doc } = this.waiting!;
      this.waiting = null;
      this.running = this.write(doc);
      try {
        await this.running;
      } catch (error) {
        this.waiting ??= { doc }; // still unsaved; the next edit or flush tries again
        this.onState("failed", error);
        throw error;
      } finally {
        this.running = null;
      }
    }
    this.onState("saved");
  }
}
