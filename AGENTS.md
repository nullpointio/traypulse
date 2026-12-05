# AGENTS.md

Guidance for AI coding agents and contributors working in this repository.
Read [README.md](README.md) first for what the app does.

## The project

- One small Windows tray app: memory and CPU usage as two tray icons.
- One source file for the app, [src/main.rs](src/main.rs). Keep it that way
  until it clearly stops being readable.
- [src/preview.rs](src/preview.rs) is a developer-only icon preview window,
  compiled only with `--features preview`. It reuses the drawing code and the
  `LEVELS` table from `main.rs`; when those change, check the preview still
  builds.
- [build.rs](build.rs) embeds the static app icon
  [assets/traypulse.ico](assets/traypulse.ico) and version info (name
  "TrayPulse", publisher "nullpointio") into the exe. It needs a resource
  compiler: RC.EXE on MSVC, which CI and releases use, or `windres` on GNU.
  Without one the build still succeeds, with a warning and no icon.
- Goal above all: smallest binary, lowest memory, near-zero idle CPU.

## Rules

- **No new runtime dependencies.** The exe uses only `windows-sys`; the one
  build dependency, `embed-resource`, runs at build time and adds nothing to
  the exe. Add a Win32 feature to
  [Cargo.toml](Cargo.toml) when a new API needs it (for example
  `Win32_Security` for `CreateMutexW`, `Win32_Graphics_Gdi` for `WNDCLASSW`).
- **No GUI frameworks, async runtimes or allocations in the timer path** beyond
  what an icon redraw needs.
- **Redraw only on change.** The timer fires every 250 ms; an icon is rebuilt
  only when its percentage changes.
- **Free what you create.** Every `CreateIcon` has a `DestroyIcon`, every
  `CreatePopupMenu` a `DestroyMenu`.
- **Keep the icon GUIDs** (`MEM_GUID`, `CPU_GUID`). Changing them resets the
  tray order users have set.
- Match the existing style: 2-space indent ([rustfmt.toml](rustfmt.toml)), short
  doc comments that say why.

## Build and check

```powershell
cargo build --release
```

CI runs these on every push and pull request:

```powershell
cargo fmt --check
```

```powershell
cargo clippy --release -- -D warnings
```

The pre-commit hook in [.githooks/pre-commit](.githooks/pre-commit) runs both
before each commit and stops the commit when one fails. It needs the `rustfmt`
and `clippy` components. Turn it on once per clone:

```powershell
git config core.hooksPath .githooks
```

- Either Rust toolchain works. Local builds may use GNU
  (`x86_64-pc-windows-gnu`); CI uses MSVC.
- `windows-sys` stays on 0.59: newer Microsoft `windows-*` crates need
  `dlltool` on the GNU toolchain.
- To try a build, quit the running copy first (right-click → Quit). One copy
  runs at a time, so a second start exits at once and the exe stays locked.

## Icon preview

A developer-only window for checking the icons by eye: every colour level at
real icon size on light and dark backgrounds, and one percentage slider that
drives both icons, in the window and in the tray. Not documented in the README.

```powershell
cargo run --release --features preview --target-dir target\preview
```

The separate target folder lets it build while the normal app is running.

## Git and GitHub

- The repository uses **SHA-256 object IDs**. A SHA-1 clone cannot push to it.
- `actions/checkout` cannot fetch SHA-256 repositories, so the workflows check
  out with plain `git`. Keep that step until checkout supports SHA-256.
- Commit messages follow Conventional Commits: `feat:`, `fix:`, `docs:`,
  `ci:`, `style:`, `chore:`.
- Every user-facing change adds a line under `Unreleased` in
  [CHANGELOG.md](CHANGELOG.md).

## Releasing

Follow the steps in the README's "Releasing" section. In short: move the
`Unreleased` notes to a version heading, set the same `version` in
`Cargo.toml`, commit, then push a `vX.Y.Z` tag. The release workflow checks the
tag against `Cargo.toml` and publishes the installer, the exe, a zip and
SHA-256 sums.

## Installer

- [installer/traypulse.iss](installer/traypulse.iss) is an Inno Setup 6 script.
  CI and the release workflow build it after `cargo build --release`, passing
  the version as `/DAppVersion=X.Y.Z`.
- It installs per user (no admin), shows no wizard pages, adds a Startup folder
  and Start menu shortcut, and starts the app. Keep it that minimal.
- Never change its `AppId`: upgrades and the uninstaller find the install by it.
- The install path must stay fixed: the tray icon GUIDs are tied to the exe path.
- It finds a running TrayPulse by its window class `TrayPulse` to close it. If
  the class name in `main.rs` changes, change it in the script too.

## Microsoft Store package

- [installer/msix/AppxManifest.xml](installer/msix/AppxManifest.xml) and its
  logos make the MSIX package; [installer/pack-msix.ps1](installer/pack-msix.ps1)
  stages it in `target\msix` and packs it with the Windows SDK's `makeappx`. CI
  builds it on every push, and the release workflow attaches it to the release.
- The Store name is "TrayPulse Monitor". Never change the `Identity` values or
  the display names: they must match Partner Center → Product Identity.
- The manifest keeps `Version="0.0.0.0"`; the script sets the real version.
- Tested on 2026-12-05: the tray icons and their order survive an MSIX upgrade
  to a new install folder, so the fixed GUIDs work for the Store version too.
- The release workflow publishes the MSIX to the Store (Store ID
  `9NM7PD5J2PQT`) with `msstore` when the `PARTNER_CENTER_*` secrets exist, and
  skips that step otherwise. The Store only accepts API updates after the first
  submission was published by hand.
- [assets/store](assets/store) holds the listing images; they are uploaded in
  Partner Center by hand, not by the workflow.
