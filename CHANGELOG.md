# Changelog

All notable changes to TrayPulse are listed here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow
[Semantic Versioning](https://semver.org/).

## [Unreleased]

## [0.5.0] - 2026-12-05

### Added

- MSIX package for the Microsoft Store, where the app is called TrayPulse
  Monitor. Each release carries it next to the installer.

## [0.4.0] - 2026-12-04

### Added

- The right-click menu shows the running version.

## [0.3.1] - 2026-12-04

### Fixed

- After an upgrade, Task Manager, Start and Explorer show the new app icon at
  once instead of a cached blank one: the installer tells Windows icons changed.

## [0.3.0] - 2026-12-04

### Added

- App icon and version info in the exe and the installer, so Explorer, Start
  and Task Manager's Startup apps show "TrayPulse", its publisher and its icon.

## [0.2.0] - 2026-12-04

### Added

- MIT license.
- Installer: one progress bar, no admin prompt. Installs per user, starts with
  Windows from the Startup folder, adds a Start menu shortcut, then starts
  TrayPulse. Upgrades close the running copy first.

### Changed

- Icons refresh every 250 ms instead of every second.
- CPU uses the same colour levels as memory; the grey-blue and blue levels
  under 5% are gone.
- Low usage is easier to read: below 25%, both icons stretch their fill on a
  log curve, so 1% and 5% look different. From 25% up the fill is true to
  scale. The bar's top row blends partly filled pixels.

## [0.1.0] - 2026-12-04

### Added

- Memory and CPU usage as two tray icons, with the percentage in each tooltip.
- Memory as a smooth pie that fills clockwise from 12 o'clock.
- CPU as an outlined bar with a transparent empty part.
- Colour levels per icon: fine-grained at the low end for CPU, at the high end
  for memory.
- Fixed icon GUIDs, so Windows keeps the tray order you set by dragging.
- Left-click brings Task Manager to the front, or starts it when it is not open.
- Right-click menu with Quit.
- One copy at a time per signed-in user.
- Icons come back by themselves after Explorer restarts.
- CI build and tagged GitHub releases with the exe, a zip and SHA-256 sums.

[Unreleased]: https://github.com/nullpointio/traypulse/compare/v0.5.0...HEAD
[0.5.0]: https://github.com/nullpointio/traypulse/compare/v0.4.0...v0.5.0
[0.4.0]: https://github.com/nullpointio/traypulse/compare/v0.3.1...v0.4.0
[0.3.1]: https://github.com/nullpointio/traypulse/compare/v0.3.0...v0.3.1
[0.3.0]: https://github.com/nullpointio/traypulse/compare/v0.2.0...v0.3.0
[0.2.0]: https://github.com/nullpointio/traypulse/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/nullpointio/traypulse/releases/tag/v0.1.0
