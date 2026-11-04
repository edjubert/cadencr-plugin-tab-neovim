import type { CadencrClient } from "@cadencr/tab-sdk";
import type { JsonValue } from "@cadencr/tab-sdk/protocol";
import { EffectQueue } from "./effect-queue";
import { decodeFrame, encode, type TerminalFrame } from "./protocol";
import { Recovery } from "./recovery";

export interface View {
  render(frame: TerminalFrame, replay: boolean): void;
  status(message: string | null, restart?: boolean): void;
  activity(busy: boolean): void;
  focus(): void;
}

export class EditorController {
  private readonly effects: EffectQueue;
  private readonly recovery: Recovery;
  private readonly cleanups: (() => void)[] = [];
  private cols = 80;
  private rows = 24;
  private ready = false;
  private disposed = false;
  private synchronizing: Promise<void> | null = null;
  private resyncAgain = false;
  private attached = false;
  private snapshotEpoch = 0;

  constructor(
    private readonly client: CadencrClient,
    private readonly view: View,
  ) {
    this.effects = new EffectQueue((busy) => view.activity(busy));
    this.recovery = new Recovery(
      (frame, replay) => {
        view.render(frame, replay);
        this.ready = !frame.exited;
        if (frame.exited)
          view.status(frame.error ?? "Neovim exited. Restart to open a new session.", true);
      },
      () => this.resync(),
    );
  }

  async start(): Promise<void> {
    const subscription = await this.client.backend.subscribe(
      "neovim.output",
      (event) => {
        try {
          this.recovery.event(decodeFrame(event.payload));
        } catch (error) {
          this.fail(error);
        }
      },
      { onResync: () => this.resync(), onError: (error) => this.fail(error) },
    );
    this.cleanups.push(() => subscription.unsubscribe());
    this.cleanups.push(this.client.onFocusChange(() => this.focusChanged()));
    this.cleanups.push(this.client.onVisibilityChange(() => this.focusChanged()));
    this.cleanups.push(
      this.client.onConnectionChange((connected) => {
        if (!connected) {
          this.ready = false;
          this.effects.cancel();
          this.view.status("Disconnected from CadencR. Waiting for reconnection…");
        }
      }),
    );
    this.cleanups.push(this.client.onError((error) => this.fail(error)));
    await this.restart();
  }

  async restart(): Promise<void> {
    const epoch = ++this.snapshotEpoch;
    this.ready = false;
    this.effects.cancel();
    this.view.status("Starting Neovim…");
    this.recovery.begin();
    try {
      const value = await this.client.backend.request("editor.attach", {
        surfaceId: this.client.instanceId,
        focused: this.client.focused && this.client.visible,
        cols: this.cols,
        rows: this.rows,
      });
      if (this.disposed || epoch !== this.snapshotEpoch) return;
      this.attached = true;
      this.recovery.snapshot(decodeFrame(value));
      if (this.ready) {
        this.view.status(null);
        this.focusChanged();
      }
    } catch (error) {
      this.fail(error);
    }
  }

  resize(cols: number, rows: number): void {
    this.cols = Math.min(300, Math.max(2, cols));
    this.rows = Math.min(200, Math.max(2, rows));
    if (this.attached && this.client.focused && this.client.visible) {
      this.effect("editor.resize", { cols: this.cols, rows: this.rows });
    }
  }

  input(bytes: Uint8Array): void {
    if (!this.ready || !this.client.focused || !this.client.visible) return;
    for (let offset = 0; offset < bytes.length; offset += 4096) {
      this.effect("editor.input", { data: encode(bytes.subarray(offset, offset + 4096)) });
    }
  }

  colors(foreground: string, background: string): void {
    if (this.attached) this.effect("editor.colors", { foreground, background });
  }

  close(): void {
    this.disposed = true;
    this.ready = false;
    this.effects.cancel();
    for (const cleanup of this.cleanups.splice(0)) cleanup();
  }

  private focusChanged(): void {
    const focused = this.client.focused && this.client.visible;
    this.effect("editor.focus", { focused });
    if (focused && this.ready) {
      this.resize(this.cols, this.rows);
      this.view.focus();
    }
  }

  private effect(method: string, params: Record<string, JsonValue>): void {
    if (this.disposed) return;
    const value =
      method === "editor.colors" ? params : { ...params, surfaceId: this.client.instanceId };
    void this.effects
      .push(() => this.client.backend.request(method, value))
      .catch((error: unknown) => {
        if (error instanceof DOMException && error.name === "AbortError") return;
        this.fail(error);
      });
  }

  private resync(): void {
    if (!this.attached || this.disposed) return;
    if (this.synchronizing) {
      this.resyncAgain = true;
      return;
    }
    this.ready = false;
    this.view.status("Recovering Neovim screen…");
    this.recovery.begin();
    this.synchronizing = this.readSnapshot(++this.snapshotEpoch).finally(() => {
      this.synchronizing = null;
      if (this.resyncAgain) {
        this.resyncAgain = false;
        this.resync();
      }
    });
  }

  private async readSnapshot(epoch: number): Promise<void> {
    try {
      const value = await this.client.backend.request("editor.snapshot");
      if (this.disposed || epoch !== this.snapshotEpoch) return;
      this.recovery.snapshot(decodeFrame(value));
      if (this.ready) {
        this.view.status(null);
        this.focusChanged();
      }
    } catch (error) {
      this.fail(error);
    }
  }

  private fail(error: unknown): void {
    if (this.disposed) return;
    this.ready = false;
    this.effects.cancel();
    this.view.status(error instanceof Error ? error.message : String(error), true);
  }
}
