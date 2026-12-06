# TrayPulse

Memory and CPU usage as two small icons in the Windows taskbar tray.
Hover an icon to see the percentage. That is all it does, and it does it on
under 1.5 MB of memory.

- **Memory**: a pie that fills clockwise from 12 o'clock.
- **CPU**: an outlined bar that fills from the bottom.
- **Scale**: true from 25% up, so 50% fills half. Below 25%, the fill is
  stretched on a log curve inside the same quarter, so 1% and 5% look
  different.
- **Colour**: each icon takes the colour of its current level.
- **Tooltip**: `Memory 61%` or `CPU 23%`.
- **Left-click**: opens Task Manager, or brings it to the front if it is
  already open, hidden or minimized.
- **Right-click**: Quit TrayPulse.

## Install

Get it from the Microsoft Store as
[TrayPulse Monitor](https://apps.microsoft.com/detail/9NM7PD5J2PQT). The Store
keeps it up to date and starts it with Windows (turn that off in Task Manager →
Startup apps).

Or download `traypulse-setup-vX.Y.Z.exe` from the
[latest release](https://github.com/nullpointio/traypulse/releases/latest) and
run it. There are no pages to click through: a progress bar shows for a moment,
then TrayPulse is in the tray. The setup:

- installs to `%LOCALAPPDATA%\Programs\TrayPulse`, for your user only, with no
  admin prompt;
- adds TrayPulse to your Startup folder, so it starts with Windows (turn it off
  in Task Manager → Startup apps);
- adds a Start menu shortcut;
- quits a running TrayPulse before an upgrade, then starts the new one.

Uninstall from Settings → Apps. For scripts, `/VERYSILENT` installs with no
window at all:

```powershell
.\traypulse-setup-vX.Y.Z.exe /VERYSILENT
```

Prefer a portable copy? Each release also has the bare `traypulse.exe` and a
zip. `SHA256SUMS.txt` lists the hashes to check a download:

```powershell
Get-FileHash .\traypulse-setup-vX.Y.Z.exe -Algorithm SHA256
```

The files are not code-signed, so Windows SmartScreen may warn on first run.
Choose **More info**, then **Run anyway**. Changes per version are in
[CHANGELOG.md](CHANGELOG.md).

## Colour levels

Both icons use the same levels, so a colour means the same percentage on each.

| Colour | Usage      |
| ------ | ---------- |
| Teal   | under 25%  |
| Green  | 25–50%     |
| Lime   | 50–60%     |
| Yellow | 60–70%     |
| Amber  | 70–80%     |
| Orange | 80–90%     |
| Red    | 90% and up |

The table is `LEVELS` in [src/main.rs](src/main.rs).

## Resource use

Measured over 3 minutes on Windows 11 next to a .NET tray monitor showing the
same data, with TrayPulse refreshing every 250 ms. Memory, handles and GDI
objects stayed flat for the whole run. The program file is the release build
(MSVC toolchain), including its 23 KB app icon; a GNU build is about 250 KB.

| Measure                       | TrayPulse | .NET tray monitor |
| ----------------------------- | --------- | ----------------- |
| CPU time over 3 minutes       | 0.19 s    | 0.62 s            |
| Private memory                | 1.4 MB    | 41.5 MB           |
| Handles                       | 130       | 634               |
| GDI objects                   | 0         | 2082              |
| Threads                       | 1         | 8                 |
| Program file                  | 135 KB    | 168 KB + .NET runtime |

How it stays small:

- Plain Win32 calls through `windows-sys`, no GUI framework and no runtime.
- One timer wakes it every 250 ms. An icon is redrawn only when its
  percentage changes.
- CPU comes from `GetSystemTimes`, memory from `GlobalMemoryStatusEx`.
- The release build is size-optimized, with link-time optimization, abort on
  panic and stripped symbols.

## Requirements

- Windows 10 or 11, 64-bit.
- To build: Rust (stable) with either toolchain:
  - **GNU** (`x86_64-pc-windows-gnu`): small install, nothing else needed.
  - **MSVC** (`x86_64-pc-windows-msvc`): needs Visual Studio Build Tools with
    the C++ workload.

## Build and run

```powershell
cargo build --release
```

```powershell
.\target\release\traypulse.exe
```

The program is the single file `target\release\traypulse.exe`. Copy it
anywhere you like before first use (see [Tray order](#tray-order) for why
before first use).

To contribute, turn on the pre-commit hook once. It runs the same formatting
and lint checks as CI before each commit:

```powershell
git config core.hooksPath .githooks
```

To build the installer too, install [Inno Setup 6](https://jrsoftware.org/isinfo.php)
and run:

```powershell
& "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe" /DAppVersion=0.5.0 installer\traypulse.iss
```

It writes `target\installer\traypulse-setup-v0.5.0.exe`.

## Start with Windows

The installer does this for you. For a portable copy, put a shortcut to
`traypulse.exe` in your Startup folder. Open it with:

```powershell
explorer shell:startup
```

## Behaviour notes

- **One copy at a time**: a second start exits at once. The lock is per
  signed-in user, so two users on one PC each get their own.
- **Explorer restarts**: the icons come back by themselves.
- **No console window**: it runs as a Windows GUI program.

## Tray order

Windows 11 decides where tray icons sit, and new icons start in the hidden
area behind the `^` arrow. Drag both icons onto the taskbar in the order you
want, once. Each icon has a fixed GUID, so Windows treats it as the same icon
on every start and keeps your order.

Windows ties those GUIDs to the path of the exe it first saw them from. If you
move `traypulse.exe` afterwards, its icons may stop appearing. Move it back,
or change `MEM_GUID` and `CPU_GUID` in [src/main.rs](src/main.rs) and rebuild.

## Privacy

TrayPulse collects no data. It reads your PC's total CPU and memory usage to
draw its icons, keeps nothing, writes no files and never connects to the
internet. This applies to every version: the installer, the portable exe and
TrayPulse Monitor from the Microsoft Store.

## Releasing

Every push and pull request runs CI: formatting, lint and a release build.
A pushed `v*` tag builds and publishes a GitHub release.

1. In [CHANGELOG.md](CHANGELOG.md), move the `Unreleased` notes under a new
   `## [x.y.z] - YYYY-MM-DD` heading and update the links at the bottom.
2. Set the same `version` in [Cargo.toml](Cargo.toml), then run
   `cargo build` so `Cargo.lock` follows.
3. Commit, tag and push:

   ```powershell
   git tag vX.Y.Z
   ```

   ```powershell
   git push origin main vX.Y.Z
   ```

The release workflow stops if the tag does not match the `Cargo.toml`
version. The release notes are that version's section of the changelog.

### Microsoft Store

In the Store the app is called **TrayPulse Monitor** (the name TrayPulse was
taken). Each release also carries an unsigned `traypulse-vX.Y.Z.msix`; the
Store signs it on upload.

The release workflow uploads it to the Store and sends it for certification
when these repository secrets are set (Settings → Secrets and variables →
Actions); without them that step is skipped:

- `PARTNER_CENTER_TENANT_ID`, `PARTNER_CENTER_CLIENT_ID` and
  `PARTNER_CENTER_CLIENT_SECRET`: a Microsoft Entra application added in
  Partner Center → Account settings → User management → Microsoft Entra
  applications, with the Manager role;
- `PARTNER_CENTER_SELLER_ID`: Partner Center → Account settings → Legal info.

Without the secrets, open the app in Partner Center, start a new submission and
upload the file under **Packages**. The listing images (screenshot, tile, box
and poster art) are in [assets/store](assets/store).

The package is defined in [installer/msix](installer/msix): its identity must
match Partner Center → Product Identity. In the Store version, starting with
Windows is a startup task that users turn off in Task Manager → Startup apps.
To build the package locally, install the Windows SDK and run, after
`cargo build --release`:

```powershell
.\installer\pack-msix.ps1 -Version 0.5.0
```

## License

[MIT](LICENSE)
