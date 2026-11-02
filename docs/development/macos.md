# Local macOS installation

Run from the worktree whose version you want to use:

```bash
pnpm macos:install
```

The command builds a native release app, installs it to `~/Applications/ChuQin.app`, refreshes its Dock entry,
and opens the installed app. It uses Node.js and the Swift compiler supplied by Xcode Command Line Tools,
alongside the existing pnpm and Rust development dependencies. Run it as your logged-in user without sudo.

The build explicitly selects the host Rust target and uses a local ad-hoc signature. It creates an app bundle
without a DMG or updater artifacts. This signing override only applies to this command; it is not a distribution
or notarization workflow.

## Installation and Dock behavior

- The new app is built, staged, and signature-checked before the installed app is changed.
- Running ChuQin instances receive a normal quit request. If they do not exit within 15 seconds, installation
  stops; close them and retry with `--skip-build`. Processes are never force-quit.
- An existing installation must be a real directory with the expected bundle identifier. Unrelated apps and
  symlinks at the destination are rejected.
- An existing app is exchanged atomically with the staged app. If Dock integration fails, the installer
  attempts to restore the previous app and Dock entries.
- The first pinned ChuQin or legacy Launcher entry is replaced in its current position. Additional matching
  entries are removed, including matching entries in the recent-apps section. Other apps retain their order.
  Matching uses bundle identifiers and app paths, not display labels alone.
- If neither ChuQin nor its Launcher is pinned, the installer adds ChuQin to the end of pinned apps.
- Each installation creates a new bookmark for the installed app, then restarts Dock once. Dock briefly
  disappears and returns. The installed app supplies both the pinned icon and the running indicator.

Installation staging and the Swift module cache live in the system temporary directory. `TMPDIR` and
`~/Applications` must be on the same filesystem for atomic replacement. Recovery files are retained and their
location printed if restoring the old application fails.

The previous `macos_launcher` helper is retired. Existing generated Launcher bundles are left on disk, but their
Dock entries are migrated automatically. Both `main` and `dev` install to the same destination: the worktree in
which you run this command determines the installed version. Stop a running `tauri dev` session before installing,
since its watcher may restart the development app.

## Options

```bash
# Inspect the destination and proposed Dock position without building or changing them.
pnpm macos:install --dry-run

# Reinstall the signed native bundle produced by a previous macos:install build.
pnpm macos:install --skip-build

# Install and refresh Dock, but leave ChuQin closed.
pnpm macos:install --no-open

pnpm macos:install --help
```

The source bundle is located using `cargo metadata` and the native Rust target:
`<target_directory>/<host-target>/release/bundle/macos/chuqin.app`. `--skip-build` intentionally does not fall
back to a different worktree, an older non-target build, or a debug bundle.
