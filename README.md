# TrayPulse

Memory and CPU usage as two small icons in the Windows taskbar tray.
Hover an icon to see the percentage. That is all it does, and it does it on
about 2.5 MB of memory.

- **Memory**: a pie that fills clockwise from 12 o'clock.
- **CPU**: an outlined bar that fills from the bottom.
- **Colour**: each icon takes the colour of its current level.
- **Tooltip**: `Memory 61%` or `CPU 23%`.
- **Left-click**: opens Task Manager, or brings it to the front if it is
  already open, hidden or minimized.
- **Right-click**: Quit TrayPulse.

## Install

Download `traypulse-setup-vX.Y.Z.exe` from the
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

CPU usually idles at a few percent, so its levels are fine-grained at the low
end. Memory rarely drops below a quarter, so its levels are fine-grained at the
high end. The same colour means the same kind of load on both icons.

| Colour    | CPU      | Memory   |
| --------- | -------- | -------- |
| Grey-blue | under 2% |          |
| Blue      | 2–5%     |          |
| Teal      | 5–10%    | under 25% |
| Green     | 10–25%   | 25–50%   |
| Lime      | 25–50%   | 50–60%   |
| Yellow    | 50–75%   | 60–70%   |
| Amber     |          | 70–80%   |
| Orange    | 75–90%   | 80–90%   |
| Red       | 90% and up | 90% and up |

The tables are `CPU_LEVELS` and `MEM_LEVELS` in [src/main.rs](src/main.rs).

## Resource use

Measured on Windows 11 next to a .NET tray monitor showing the same data, with
TrayPulse at its earlier 1-second refresh; at 250 ms it wakes four times as
often, so expect more CPU time but the same memory. The program file is the
release build (MSVC toolchain); a GNU build is about 245 KB.

| Measure                       | TrayPulse | .NET tray monitor |
| ----------------------------- | --------- | ----------------- |
| CPU time over 30 seconds      | 0.016 s   | 0.109 s           |
| Private memory                | 2.5 MB    | 40.8 MB           |
| Handles                       | about 250 | 634               |
| GDI objects                   | 11        | 999               |
| Program file                  | 110 KB    | 168 KB + .NET runtime |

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

To build the installer too, install [Inno Setup 6](https://jrsoftware.org/isinfo.php)
and run:

```powershell
& "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe" /DAppVersion=0.1.0 installer\traypulse.iss
```

It writes `target\installer\traypulse-setup-v0.1.0.exe`.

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

## License

[MIT](LICENSE)
