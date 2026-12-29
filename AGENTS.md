# Working on BEACN Control

This repository is the independent sibling of Venus Control. It uses the same compact Omarchy interaction patterns. It has no dependency on the camera project. Treat the linked BEACN community projects as protocol research only. Keep application design, packet handling and UI code independent.

## Pick the relevant guide

- [Devices and audio](.agents/skills/beacn-devices/SKILL.md) covers the Rust service, Mic settings, physical knob events, audio routing and isolated tests. Use `$beacn-devices`.
- [Mix screen](.agents/skills/beacn-mix-display/SKILL.md) covers the monochrome renderer, five layouts, USB updates and offline preview. Use `$beacn-mix-display` for the physical display.
- [Desktop and bar](.agents/skills/beacn-panel/SKILL.md) covers the shared Qt panel, Omarchy dropdown, localization and client lifecycle. Use `$beacn-panel` for on-screen controls.

The supported hardware is the original Mix (`33ae:0004`) and Mic (`33ae:0001`). Either can be absent. Mix Create and Studio need separate protocol verification. Use [the README](README.md) for dependencies and user-facing behavior.

## Code map

- `core/usb.rs` checks the USB model, interface and endpoint descriptors. Only the vendor interfaces are claimed.
- `core/mic.rs` lists allowed, typed Mic keys. `core/mix.rs` owns encoder reports and finishes every screen transaction before switching columns or shutting down. `core/display.rs` renders the 800 × 480 display in four independently updated columns.
- `core/audio.rs` subscribes to PipeWire through libpulse. `core/model.rs` maps device and UI actions to the same live graph. `core/service.rs` owns the local socket and reconnection logic. `share/beacn.path` wakes the service on device changes. Keep detection event-driven and exit when the last supported device leaves.
- `src/ui/` is shared by both hosts. `src/backend.cpp` and `share/beacn.control/Session.qml` each run one line-oriented client while the panel is open. `share/beacn.control/Lines.qml` reads it within a size and time limit, so a broken helper cannot fill the shell's memory. Venus Control has the same file. Keep interactive controls in the dropdown. Preserve generous equal gaps around separators, plain text for external labels, the native palette, and sliders that retain the last pointer position until readback.
- `bin/stage-panel` generates a versioned QML import path. Rebuild and install from the repository so Quickshell sees the new path. Editing files in the installed plugin will not change the source.

## Development loop

The project uses Rust stable, CMake, Qt 6, Python 3 for tests and a local systemd user service. The project mise config activates Rust if installed. Run commands in this repository.

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
bin/test
build/beacn --demo
omarchy plugin validate "$PWD/build/beacn.control"
omarchy agent look plugin "$PWD/build/beacn.control"
omarchy agent look app --size 470x790 --keys E -- ./build/beacn --demo --window
```

The Qt tests drive the real controls with a simulated backend. The client integration test creates a private runtime directory and starts a simulated service. `build/beacnctl preview /tmp/beacn-mix.jpg` produces a display preview from synthetic values. For new icons, run `bin/icons /path/to/unpacked/pixelarticons` with the free 2.4.2 npm package, librsvg and ImageMagick installed.

For an intended local deployment, `bin/install` updates the desktop and bar UI and enables the user service. It can restart the service when the binary or unit changes. Keep hardware tests scoped to the intended device. Prefer the demo for edits and an isolated silent stream for audio checks. Avoid changing someone’s default routes, Mic processing or monitoring level during verification. The service has no firmware or arbitrary USB command API.

## Public demos and Arch packages

Capture screenshots with `beacn --demo --window`. Keep personal device lists, audio sources and account details out of public images. The four still layouts can be rendered with `build/beacnctl preview /tmp/mix.jpg faders`, substituting `dials`, `bigType` or `focus`. Check the standalone `docs/mix-preview.html` against the Rust output after layout changes.

`packaging/arch/prepare` exports the current commit to `dist/` and generates a matching PKGBUILD. Run `makepkg` in that directory as a regular user to build and test the package. The source archive and package version come from the committed tree. The Arch package provides the service and path units under `/usr/lib/systemd/user`. The source installer puts them under `~/.config/systemd/user`.

## IPC

`beacnctl status` returns a JSON snapshot. `beacnctl watch` bridges newline-delimited JSON for interactive hosts. `beacnctl demo` uses the same line format with synthetic state. Send `close` on its own line to close a client. The `Command` enum in `core/model.rs` defines request fields. Knobs are indexed from zero in the API.

```sh
printf '%s\n' '{"op":"level","knob":0,"value":32}' '{"op":"mute","knob":2}' close | build/beacnctl demo
```

Application volume values are percentages. Mic parameter units are defined by the field and the corresponding editor. The service rejects out-of-range and unknown keys. Display labels and app names may contain markup characters, so always render them with plain-text controls.
