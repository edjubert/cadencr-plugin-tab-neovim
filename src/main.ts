import { connect } from "@cadencr/tab-sdk";
import { loadEngine, Terminal } from "celeritty";
import wasm from "virtual:celeritty-engine";
import { appearance } from "./appearance";
import { EditorController } from "./controller";
import { decode } from "./protocol";
import "./style.css";

const host = document.querySelector<HTMLElement>("#terminal");
const notice = document.querySelector<HTMLElement>("#notice");
const message = document.querySelector<HTMLElement>("#message");
const restart = document.querySelector<HTMLButtonElement>("#restart");
const activity = document.querySelector<HTMLElement>("#activity");
if (!host || !notice || !message || !restart || !activity) throw new Error("Missing editor UI");

function status(text: string | null, canRestart = false): void {
  if (!notice || !message || !restart) return;
  notice.hidden = text === null;
  message.textContent = text ?? "";
  restart.hidden = !canRestart;
  restart.disabled = !canRestart;
}

async function main(): Promise<void> {
  if (!host || !restart || !activity) return;
  const client = await connect();
  if (!client.capabilities.isSupported("backend.subscribe")) {
    client.close();
    throw new Error(
      "This Neovim plugin needs a CadencR host with native backend events and editor surfaces.",
    );
  }
  await loadEngine(wasm);
  const terminal = new Terminal(host, appearance(client.theme, client.editorAppearance));
  let controller: EditorController | null = null;
  let grid = { columns: 80, lines: 24 };
  terminal.on("resize", (size) => {
    grid = size;
    controller?.resize(size.columns, size.lines);
  });
  terminal.on("error", (error) => {
    controller?.close();
    terminal.dispose();
    status(`CeleriTTY could not render Neovim: ${error.message}. Check WebGPU support.`, false);
  });
  terminal.on("diagnostic", (error) => status(`Terminal renderer: ${error.message}`, false));
  await terminal.ready;
  controller = new EditorController(client, {
    render: (frame, replay) => terminal.feed(decode(frame.data), { replyToQueries: !replay }),
    status,
    activity: (busy) => {
      activity.hidden = !busy;
    },
    focus: () => terminal.focus(),
  });
  const editor = controller;
  editor.resize(grid.columns, grid.lines);
  terminal.on("data", (bytes) => editor.input(bytes));
  const updateAppearance = (): void => {
    const options = appearance(client.theme, client.editorAppearance);
    terminal.setOptions(options);
    editor.colors(options.colors.foreground, options.colors.background);
  };
  const cleanupTheme = client.onThemeChange(updateAppearance);
  const cleanupFont = client.onEditorAppearanceChange(updateAppearance);
  restart.addEventListener("click", () => void editor.restart());
  window.addEventListener(
    "pagehide",
    () => {
      cleanupTheme();
      cleanupFont();
      editor.close();
      terminal.dispose();
      client.close();
    },
    { once: true },
  );
  await editor.start();
  updateAppearance();
}

void main().catch((error: unknown) =>
  status(error instanceof Error ? error.message : String(error)),
);
