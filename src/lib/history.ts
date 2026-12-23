/** Undo and redo. Keeps whole old documents, which share all unchanged parts. */
export class History<T> {
  private past: T[] = [];
  private future: T[] = [];
  private group: string | null = null;
  private groupTime = 0;

  constructor(private limit = 500, private now: () => number = () => Date.now()) {}

  /** Remember `before`, unless this edit continues the previous one (typing, dragging). */
  record(before: T, group: string | null): void {
    const t = this.now();
    const continues = group !== null && group === this.group && t - this.groupTime < 1500;
    this.group = group;
    this.groupTime = t;
    if (continues) return;
    this.past.push(before);
    if (this.past.length > this.limit) this.past.shift();
    this.future = [];
  }

  undo(current: T): T | null {
    return this.move(this.past, this.future, current);
  }

  redo(current: T): T | null {
    return this.move(this.future, this.past, current);
  }

  /** The next edit starts a new undo step even if it looks like a continuation. */
  seal(): void {
    this.group = null;
  }

  get canUndo() { return this.past.length > 0; }
  get canRedo() { return this.future.length > 0; }

  private move(from: T[], to: T[], current: T): T | null {
    const state = from.pop();
    if (state === undefined) return null;
    to.push(current);
    this.group = null;
    return state;
  }
}
