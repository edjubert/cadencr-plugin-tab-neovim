export const platforms = {
  "darwin-aarch64": { target: "aarch64-apple-darwin", runner: "macos-14" },
  "darwin-x86_64": { target: "x86_64-apple-darwin", runner: "macos-15-intel" },
  "linux-x86_64": { target: "x86_64-unknown-linux-gnu", runner: "ubuntu-24.04" },
};

export function currentPlatform(system = process.platform, arch = process.arch) {
  const name = `${system}-${arch === "arm64" ? "aarch64" : arch === "x64" ? "x86_64" : arch}`;
  if (!(name in platforms)) throw new Error(`Unsupported native platform: ${name}`);
  return name;
}
