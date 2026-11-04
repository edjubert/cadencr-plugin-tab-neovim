import type { EditorAppearance, ThemeSnapshot } from "@cadencr/tab-sdk/protocol";
import type { TerminalOptions } from "celeritty";

const hex = (value: string | undefined, fallback: string): string =>
  value && /^#[\da-f]{6}$/i.test(value) ? value : fallback;

export function appearance(theme: ThemeSnapshot, font: EditorAppearance | null): TerminalOptions {
  const light = theme.appearance === "light";
  const foreground = hex(theme.tokens.foreground, light ? "#222429" : "#eff0f2");
  return {
    font: { family: font?.fontFamily ?? "monospace", size: font?.fontSize ?? 13 },
    cursor: { style: "block", blink: false },
    scrollback: 0,
    colors: {
      background: hex(theme.tokens.background, light ? "#fafafb" : "#131416"),
      foreground,
      cursor: foreground,
      black: "#131416",
      red: "#ec707b",
      green: "#8bcf67",
      yellow: "#e2b64d",
      blue: "#6d9bec",
      magenta: "#de7ca7",
      cyan: "#52bfd0",
      white: "#eff0f2",
      brightBlack: "#6e7176",
      brightRed: "#ff8b96",
      brightGreen: "#a5e481",
      brightYellow: "#f9cd67",
      brightBlue: "#87b4ff",
      brightMagenta: "#f894c1",
      brightCyan: "#6bd9ea",
      brightWhite: "#ffffff",
    },
  };
}
