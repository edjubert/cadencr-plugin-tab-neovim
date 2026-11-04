import { readFileSync, readdirSync } from "node:fs";
import { defineConfig } from "vitest/config";

// The host forbids network fetches, including CeleriTTY's default data: URL.
// Pass the published bundle's WASM bytes to its public loadEngine(input) API.
function wasmModule(): string {
  const directory = new URL("./node_modules/celeritty/dist/", import.meta.url);
  const bundle = readdirSync(directory).find((name) => /^terminal-.*\.js$/.test(name));
  if (!bundle) throw new Error("CeleriTTY's published engine bundle is missing");
  const source = readFileSync(new URL(bundle, directory), "utf8");
  const encoded = /data:application\/wasm;base64,([A-Za-z0-9+/=]+)/.exec(source)?.[1];
  if (!encoded) throw new Error("CeleriTTY's bundled WASM bytes are missing");
  return `export default Uint8Array.from(atob(${JSON.stringify(encoded)}), c => c.charCodeAt(0));`;
}

export default defineConfig({
  base: "./",
  // scripts/*.test.mjs run under node --test; vitest only covers the UI sources.
  test: { include: ["src/**/*.test.ts"] },
  plugins: [
    {
      name: "inline-celeritty-engine",
      resolveId(id) {
        return id === "virtual:celeritty-engine" ? "\0" + id : null;
      },
      load(id) {
        return id === "\0virtual:celeritty-engine" ? wasmModule() : null;
      },
    },
  ],
});
