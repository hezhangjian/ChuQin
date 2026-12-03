# Local macOS installation

Run from the worktree (`ChuQin-dev` or `ChuQin-main`) whose version you want to install and pin to the Dock:

```bash
pnpm macos:install
```

The command packages the native NSH release app (`target/nsh/ChuQin.app`), atomically installs it to `~/Applications/ChuQin.app`, refreshes its Dock bookmark in place (keeping your existing Dock slot), and opens the installed app. Run it as your logged-in user without `sudo`.

## Options

```bash
# Inspect the destination and proposed Dock slot without building or changing anything.
pnpm macos:install --dry-run

# Install the existing target/nsh/ChuQin.app bundle without rebuilding.
pnpm macos:install --skip-build

# Install and refresh Dock, without opening ChuQin afterwards.
pnpm macos:install --no-open

pnpm macos:install --help
```
