import { z } from "zod";
import type { Frame } from "./recovery";

export const frameSchema = z.object({
  generation: z.string().min(1).max(128),
  seq: z.number().int().nonnegative(),
  data: z.string().max(4 * 1024 * 1024),
  cols: z.number().int().min(2).max(300),
  rows: z.number().int().min(2).max(200),
  exited: z.boolean(),
  error: z.string().nullable().optional(),
});

export type TerminalFrame = Frame & { error?: string | null };

export function decodeFrame(value: unknown): TerminalFrame {
  return frameSchema.parse(value);
}

export function encode(bytes: Uint8Array): string {
  let text = "";
  for (const byte of bytes) text += String.fromCharCode(byte);
  return btoa(text);
}

export function decode(data: string): Uint8Array {
  return Uint8Array.from(atob(data), (char) => char.charCodeAt(0));
}
