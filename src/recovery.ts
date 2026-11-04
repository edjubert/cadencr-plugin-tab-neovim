export interface Frame {
  generation: string;
  seq: number;
  data: string;
  exited: boolean;
  cols: number;
  rows: number;
  error?: string | null;
}

export class Recovery {
  private current: Frame | null = null;
  private pending: Frame[] | null = [];
  private overflow = false;

  constructor(
    private readonly render: (frame: Frame, replay: boolean) => void,
    private readonly resync: () => void,
  ) {}

  begin(): void {
    this.pending = [];
    this.overflow = false;
  }

  snapshot(frame: Frame): void {
    const pending = this.pending ?? [];
    this.pending = null;
    this.current = frame;
    this.render(frame, true);
    if (this.overflow) {
      this.begin();
      this.resync();
      return;
    }
    for (const event of pending) {
      if (event.generation === frame.generation && event.seq > frame.seq) this.event(event);
    }
  }

  event(frame: Frame): void {
    if (this.pending) {
      if (this.pending.length < 64 && !this.overflow) this.pending.push(frame);
      else {
        this.pending = [];
        this.overflow = true;
      }
      return;
    }
    if (
      !this.current ||
      frame.generation !== this.current.generation ||
      frame.seq > this.current.seq + 1
    ) {
      this.begin();
      this.event(frame);
      this.resync();
      return;
    }
    if (frame.seq <= this.current.seq) return;
    this.current = frame;
    this.render(frame, false);
  }
}
