/** Bounded FIFO for effects; failed or cancelled entries are never replayed. */
export class EffectQueue {
  private pending = 0;
  private epoch = 0;
  private tail: Promise<void> = Promise.resolve();

  constructor(private readonly activity: (busy: boolean) => void) {}

  cancel(): void {
    this.epoch++;
  }

  async push(effect: () => Promise<unknown>): Promise<void> {
    if (this.pending >= 64) throw new Error("Neovim input queue is full. Input was not sent.");
    const epoch = this.epoch;
    this.pending++;
    this.activity(true);
    const task = this.tail.then(async () => {
      if (epoch !== this.epoch) throw new DOMException("Pending input was cancelled", "AbortError");
      await effect();
    });
    this.tail = task.then(
      () => undefined,
      () => {
        this.cancel();
      },
    );
    try {
      await task;
    } finally {
      this.pending--;
      this.activity(this.pending > 0);
    }
  }
}
