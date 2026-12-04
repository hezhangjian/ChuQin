# Local macOS installation

Run from the worktree (`ChuQin-dev` or `ChuQin-main`) whose version you want to install and pin to the Dock:

```bash
cargo dock
# or equivalently:
cargo macos-install
```

The command packages the native NSH release app (`target/nsh/ChuQin.app`), atomically installs it to `~/Applications/ChuQin.app`, refreshes its Dock bookmark in place (preserving your existing Dock slot), and opens the installed app. Run it as your logged-in user without `sudo`.

## Options

```bash
# Inspect the destination and proposed Dock slot without building or changing anything.
cargo dock --dry-run

# Install the existing target/nsh/ChuQin.app bundle without rebuilding.
cargo dock --skip-build

# Install and refresh Dock, without opening ChuQin afterwards.
cargo dock --no-open

cargo dock --help
```
