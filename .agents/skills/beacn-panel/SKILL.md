---
name: beacn-panel
description: Edit BEACN Control’s Qt Quick desktop or Omarchy dropdown, including sliders, channel assignment, EQ, microphone editors, shortcuts, layout selection, translations and client startup.
---

# BEACN desktop and bar

Start at `src/ui/Board.qml`. Both `src/Main.qml` and `share/beacn.control/Panel.qml` host that same component. Keep navigation, controls and editing inside the panel. The physical Mix graphics live in `core/display.rs`.

## Change a control

- Use `board.u` for scaled spacing, `Rule.qml` for symmetric separators and `Glyph.qml` for Pixelarticons. Keep strings in `src/i18n/{en,da,ar}.json` and show external app and device names as plain text. Check keyboard focus, scrolling and right-to-left layout at compact widths.
- Use `Track.qml` for interactive values. Preserve local drag feedback, throttled continuous changes where enabled and the final release value while snapshots catch up. Check bounds, step size, keyboard nudges and a quick second drag.
- Route edits through the board and the typed operations in `core/model.rs`. Distinguish a missing Mic field from a valid zero. Check what happens when a device disconnects while its editor is open. Keep shortcuts out of active text entry.
- `src/backend.cpp` launches the adjacent `beacnctl` binary. `share/beacn.control/Session.qml` resolves it from the shell’s PATH. Both read newline-delimited snapshots. Keep one client per open panel, send `close` on exit and handle a rapid reopen. Preserve explicit line flushing in `core/main.rs`.
- Never let the shell hold what a helper writes without a limit. `share/beacn.control/Lines.qml` gives up on a line over 1 MiB or one not finished within 5 s. `Session.qml` gives a closing helper 2 s, then stops it, and kills it 4 s later. `tests/bar-session.sh` runs the panel against helpers that flood, stall and ignore both `close` and the signal.
- `share/beacn.control/UsbPresence.qml` tracks seat changes without polling. Keep the icon available until both the Mic and Mix are gone. Handle transient model resets without closing the panel. The desktop client watches for socket creation after a failed connection and exits on a confirmed final unplug.

## Verify both hosts

Run from the repository root. The Qt test drives the shared controls. The client test connects a real window to an isolated simulated service.

```sh
bin/test -R 'beacn_tests|client_session|usb_presence'
```

On Omarchy, check the demo EQ editor and staged bar icon. The plugin preview needs an active Hyprland session. If the preview reports a dark display alongside a JSON parse error, check `hyprctl monitors -j` and match `HYPRLAND_INSTANCE_SIGNATURE` to the current Wayland socket in `hyprctl instances -j`.

```sh
omarchy agent look app --size 470x790 --keys E -- ./build/beacn --demo --window
omarchy plugin validate "$PWD/build/beacn.control"
omarchy agent look plugin "$PWD/build/beacn.control"
```

The bar screenshot checks the icon only. For a stale dropdown, compare `entryPoints.barWidget` in the built and installed manifests. `bin/stage-panel` hashes the shared UI, translations and shell files. Rebuild after edits and deploy from source when requested. Check the active plugin link and service binary if desktop and bar results diverge.
