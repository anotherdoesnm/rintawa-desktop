# Rintawa desktop shell

A native window around the interface the Host already serves. The shell starts
`rintawa --home <dir> run`, reads the private launch URL from its output and opens
it in a webview; closing the window stops the Host. Nothing about Worlds or
rendering lives here — the UI is still supplied by RTW packages, so updating
`web-ui` does not require rebuilding the shell.

## Pieces

- `crates/supervisor` — process supervision with tests, no toolkit dependency;
- `app/` — Tauri 2 shell (Linux, macOS, Windows and Android targets).

## Build on Linux

```sh
pkg install libwebkit2gtk-4.1-dev libgtk-3-dev librsvg2-dev   # or the distro equivalents
cargo build --release -p rintawa-supervisor
cd app && cargo tauri build          # needs the tauri CLI
```

Place the core binary next to the shell as the sidecar `binaries/rintawa` (or set
`RINTAWA_BINARY`), and choose the data directory with `RINTAWA_HOME`.

## Nix

`flake.nix` builds both halves and wires them together:

```sh
nix build                 # -> result/bin/rintawa-desktop
nix run                   # start it
nix develop               # GTK/WebKitGTK shell for manual cargo work
```

The desktop package depends on `rintawa-core`, built from the revision in
`coreRevision`, and the generated wrapper sets `RINTAWA_BINARY` to that store
path, so the shell never has to guess where the Host lives. Data stays in
`$RINTAWA_HOME` (default `~/.rintawa`).

First build: `fetchFromGitHub` carries `lib.fakeHash` on purpose — run
`nix build` once, copy the reported hash into `flake.nix`, then build again.
`nix flake lock` must be run once to create `flake.lock`.

## Status

The supervisor is tested (`cargo test -p rintawa-supervisor`, four cases: launch
URL parsing, start and stop, early exit, missing URL). The Tauri layer is a
skeleton: it compiles only where WebKitGTK is installed, so it has not been built
in this workspace.
