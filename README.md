# CadencR Neovim editor plugin

An independent custom-tab plugin with an editor contribution. It runs the
`nvim` installed in your login shell's `PATH`, using your normal Neovim
configuration. It requires the CadencR host changes that introduce native
backend events and editor surfaces; **released CadencR v0.16.0 does not yet
provide these contracts**.

## Behaviour

- One Neovim PTY and private RPC socket per conversation, shared by its tab
  and editor surfaces. Only the focused surface can resize or send input.
- File navigation uses literal RPC arguments and 1-based line/column
  positions. Unsaved-buffer errors are reported by Neovim.
- Register native events before attachment. Recovery uses an ANSI screen
  snapshot with a process generation and sequence; input is never replayed.
- Hidden/recreated guests keep their backend session. `:qa` ends Neovim;
  **Restart Neovim** or opening another file starts a fresh process.
- CeleriTTY renders the terminal with WebGPU. Initialization/device errors
  are visible. Editor font and theme come from the public SDK.
- Native code runs with your OS rights, including your Neovim configuration.
  Consent is managed by CadencR. No CadencR API permissions are requested.

## Develop

Requires Node ≥22.19, pnpm 11, Rust and Neovim on macOS or Linux.

```bash
pnpm install --frozen-lockfile
pnpm rust -- build
pnpm test
pnpm rust -- test
pnpm ts-check
pnpm lint
pnpm format:check
pnpm build
```

Use the `rust` wrapper to keep build artifacts local and remove external
compiler wrappers. The backend's `--clean` switch is for repeatable tests;
the plugin manifest starts it without that switch.

## SDK development snapshots

The public npm/crates.io releases do not yet include the necessary v2
contracts. As explicitly approved during development, this repository
temporarily includes packaged snapshots of **public SDK APIs**, from CadencR
commit `7bcb090b2`:

| SDK                   | Temporary dependency                                                                    |
| --------------------- | --------------------------------------------------------------------------------------- |
| `@cadencr/tab-sdk`    | `vendor/archives/cadencr-tab-sdk-0.1.3.tgz`                                             |
| `cadencr-tab-backend` | Packaged source in `vendor/cadencr-tab-backend`, from the accompanying `.crate` archive |

The original package versions are preserved; these snapshots are **not
the registry releases with the same versions**. There is no path dependency
on a CadencR checkout and no import of its internal Neovim implementation.
Replace both snapshots with newly released SDK versions before publication.
`vendor/provenance.json` records archive hashes and the source revision.

## Native archives

```bash
pnpm exec vite build
pnpm rust -- build --release --target aarch64-apple-darwin
pnpm package darwin-aarch64
```

The archive has a `neovim/` root with `tab.json`, `dist/`, the icon and a native
binary. Each archive declares only its own platform. macOS binaries are
ad-hoc signed. SHA-256 files accompany the archives.

| Platform         | Rust target                | CI runner        |
| ---------------- | -------------------------- | ---------------- |
| `darwin-aarch64` | `aarch64-apple-darwin`     | `macos-14`       |
| `darwin-x86_64`  | `x86_64-apple-darwin`      | `macos-15-intel` |
| `linux-x86_64`   | `x86_64-unknown-linux-gnu` | `ubuntu-24.04`   |

The workflow prepares and tests archives; it does not publish releases.
Validate the unpacked `build/<platform>/neovim` with the CadencR CLI, then
install through CadencR's custom-tab flow, grant native-code consent and
choose **Neovim** in the editor settings.

## Boundaries

Electron only. Remote web/mobile editor routing stays with the host's
CodeMirror fallback. Buffer state belongs to Neovim and is not restored
after a native backend process restart. Save before ending a conversation.

Screen recovery preserves the visible VT100 grid, colours, cursor,
alternate screen and supported input modes; it does not restore scrollback.
Optional terminal extensions outside that parser's coverage may need a
Neovim redraw after reconnecting.

## License

Apache-2.0. Included SDK snapshots retain their upstream license.
