import { spawnSync } from "node:child_process";
import { fileURLToPath } from "node:url";
import { resolve } from "node:path";

const root = fileURLToPath(new URL("../", import.meta.url));
const env = { ...process.env, CARGO_TARGET_DIR: resolve(root, "target"), CARGO_INCREMENTAL: "0" };
delete env.RUSTC_WRAPPER;
delete env.RUSTC_WORKSPACE_WRAPPER;
for (const key of Object.keys(env)) if (key.startsWith("SCCACHE_")) delete env[key];
const args = process.argv.slice(2);
if (args[0] === "--") args.shift();
const result = spawnSync("cargo", args, { cwd: root, env, stdio: "inherit" });
if (result.error) console.error(result.error.message);
process.exit(result.status ?? 1);
