import { describe, expect, it, vi } from "vitest";
import { Recovery, type Frame } from "./recovery";

const frame = (seq: number, data = String(seq), generation = "one"): Frame => ({
  generation,
  seq,
  data,
  exited: false,
  cols: 80,
  rows: 24,
});

describe("snapshot recovery", () => {
  it("buffers subscription events until the snapshot, dropping already included bytes", () => {
    const render = vi.fn();
    const recovery = new Recovery(render, vi.fn());
    recovery.begin();
    recovery.event(frame(1));
    recovery.event(frame(3));
    recovery.snapshot(frame(2, "screen"));
    expect(render.mock.calls).toEqual([
      [frame(2, "screen"), true],
      [frame(3), false],
    ]);
  });

  it("requests a snapshot on a gap instead of painting corrupt deltas", () => {
    const render = vi.fn();
    const resync = vi.fn();
    const recovery = new Recovery(render, resync);
    recovery.snapshot(frame(1));
    recovery.event(frame(3));
    expect(resync).toHaveBeenCalledOnce();
    expect(render).toHaveBeenCalledTimes(1);
  });

  it("does not accept a late event from the process replaced by a snapshot", () => {
    const render = vi.fn();
    const recovery = new Recovery(render, vi.fn());
    recovery.snapshot(frame(20));
    recovery.begin();
    recovery.event(frame(21));
    recovery.event(frame(1, "new", "two"));
    recovery.snapshot(frame(0, "fresh", "two"));
    expect(render.mock.calls).toEqual([
      [frame(20), true],
      [frame(0, "fresh", "two"), true],
      [frame(1, "new", "two"), false],
    ]);
  });

  it("bounds the recovery buffer and requests another snapshot after overflow", () => {
    const resync = vi.fn();
    const recovery = new Recovery(vi.fn(), resync);
    recovery.begin();
    for (let seq = 1; seq <= 65; seq++) recovery.event(frame(seq));
    recovery.snapshot(frame(0));
    expect(resync).toHaveBeenCalledOnce();
  });
});
