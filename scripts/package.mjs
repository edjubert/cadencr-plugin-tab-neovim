import { copyFileSync, cpSync, mkdirSync, readFileSync, writeFileSync, chmodSync } from "node:fs";
import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { fileURLToPath } from "node:url";
import { resolve } from "node:path";
import { currentPlatform, platforms } from "./platform.mjs";

const root = fileURLToPath(new URL("../", import.meta.url));
const platform = process.argv[2] ?? currentPlatform();
if (!(platform in platforms)) throw new Error(`Unsupported platform ${platform}`);
const target = platforms[platform].target;
const output = resolve(root, "build", platform, "neovim");
const binary = resolve(root, "target", target, "release", "cadencr-neovim-backend");
mkdirSync(resolve(output, "bin", platform), { recursive: true });
cpSync(resolve(root, "dist"), resolve(output, "dist"), { recursive: true });
for (const name of ["icon.svg", "LICENSE", "README.md"]) {
  copyFileSync(resolve(root, name), resolve(output, name));
}
const manifest = JSON.parse(readFileSync(resolve(root, "tab.json"), "utf8"));
manifest.backend.binary = { [platform]: manifest.backend.binary[platform] };
writeFileSync(resolve(output, "tab.json"), JSON.stringify(manifest, null, 2) + "\n");
const destination = resolve(output, "bin", platform, "cadencr-neovim-backend");
copyFileSync(binary, destination);
chmodSync(destination, 0o755);
if (platform.startsWith("darwin")) {
  const sign = spawnSync("codesign", ["--force", "--sign", "-", destination], { stdio: "inherit" });
  if (sign.error || sign.status !== 0) throw new Error("Failed to sign macOS backend");
}
const archive = resolve(root, "build", `neovim-${manifest.version}-${platform}.tar.gz`);
const tar = spawnSync("tar", ["-czf", archive, "-C", resolve(output, ".."), "neovim"], {
  stdio: "inherit",
});
if (tar.error || tar.status !== 0) throw new Error("Failed to create plugin archive");
const digest = createHash("sha256").update(readFileSync(archive)).digest("hex");
writeFileSync(archive + ".sha256", `${digest}  ${archive.split("/").at(-1)}\n`);
console.log(archive);
