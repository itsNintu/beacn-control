# BEACN Control

A native Linux panel for BEACN Mix and BEACN Mic. Set up four physical knobs, mix applications, and adjust the microphone directly from the Omarchy bar. The desktop launcher opens the same controls on other Linux desktops.

<p>
  <img src="docs/overview.png" width="31%" alt="Four mixer channels and microphone controls">
  <img src="docs/assignment.png" width="31%" alt="Naming a knob and assigning audio sources">
  <img src="docs/equalizer.png" width="31%" alt="Microphone EQ with a frequency response preview">
</p>

## Start here

Open the mixer icon in the Omarchy bar or launch **BEACN Control**. The initial layout is system output, BEACN Mic, Chromium and Discord, from left to right.

- Turn a knob or drag its slider to change volume. Press the knob or click its icon to mute. Turning a muted knob keeps it muted.
- Click a channel name to assign a device, group several applications, set a label or pick a panel color. If an app is missing, play audio in it. An idle assignment becomes active when the app plays again.
- Open **Audio & display** using the settings icon or **D**. Choose the Mix layout, brightness, idle dim time and volume step. Choose an alternate output to enable press-and-hold switching.
- Select **Use as input** to make the BEACN Mic the default recording device. Input volume and mute act on Linux audio. Mic gain, direct monitoring, processing, EQ, headphone settings and lighting go to the hardware.
- Press **?** for shortcuts. **1** through **4** mute the corresponding channels, **Ctrl+1** through **Ctrl+4** edit their assignments, and **Esc** returns to the overview.

## Mix display

<img src="docs/mix.jpg" width="660" alt="Four monochrome faders with channel icons, names and levels on the BEACN Mix">

Choose a layout under **Audio & display → Mix display**. The selection takes effect immediately and is saved for the next session. All layouts use monochrome Pixelarticons and compact uppercase labels. Each channel stays aligned with its physical knob.

| Layout | What you see |
| --- | --- |
| Faders | Four vertical faders with square-ended tracks. This is the default. |
| Dials | A ring around each channel icon and a marker at the current level. |
| Big type | Large percentages and thin horizontal tracks. |
| Focus | The last channel you adjusted fills the screen. All four levels remain visible below. |
| Hybrid | Dials at rest. Adjusting a channel brings up Focus until 1.6 seconds after the last change. |

The screenshots and display preview use simulated settings. The faders show volume settings. The EQ graph estimates the filter response at 48 kHz. The app never records or analyzes audio samples.

## Supported hardware

| Device | USB ID | Firmware used for development | Functions |
| --- | --- | --- | --- |
| BEACN Mix | `33ae:0004` | `1.2.0.83` | Four encoders, mute presses, hold to switch outputs, 800 × 480 display |
| BEACN Mic | `33ae:0001` | `1.2.0.188` | Input gain, monitor, output gain, noise suppression, expander, compressor, de-esser, exciter, bass enhancement, nine-band mic EQ, headphone level and EQ, light ring |

The two devices can be used independently. Support targets one of each. Mix Create and Studio are outside the current device list. The app leaves device firmware and USB audio mode alone. Older light patterns with unknown names keep their value until you choose a different pattern.

This is independent, experimental software. USB reads, knob polling and screen transfers have been exercised on the devices above. Physical turn direction, button feel and individual Mic changes need hands-on verification. Hardware edits can persist on the microphone. Only explicit edits write Mic parameters, and each write is read back. Startup reads the existing settings.

## Build and install

The local installer expects a Linux desktop with systemd user services, PipeWire with `pipewire-pulse` or a compatible PulseAudio server, and `~/.local/bin` on the desktop's PATH. Omarchy integration is optional.

On Arch Linux, install missing packages with the following command. Omit `rust` if you already use a recent stable Rust toolchain through mise or rustup.

```sh
sudo pacman -S --needed base-devel cmake rust libusb libpulse qt6-base qt6-declarative qt6-svg qt6-wayland fontconfig ttf-dejavu python
bin/test
bin/install
```

The installer builds a release binary, installs under `~/.local`, enables `beacn.service` for the graphical session and adds the Omarchy widget when the shell is running. Use `bin/install --no-bar` to skip bar setup. Rerun the installer after updating the source.

```sh
beacn                 # Compact desktop panel
beacn --window        # Resizable window
beacn --demo          # Simulated controls, independent of the service
beacnctl status       # Live JSON snapshot
beacnctl preview /tmp/mix.jpg dials  # Render a sample layout without USB
```

You can try the simulated version before installing by running `bin/build` and then `build/beacn --demo`.

### USB access

First try the app as your regular desktop user. On desktops without permission to open the vendor interfaces, the optional rule grants the active seat access to the two USB product IDs above.

```sh
sudo install -Dm644 share/70-beacn.rules /etc/udev/rules.d/70-beacn.rules
sudo udevadm control --reload-rules
```

Reconnect the devices when it is convenient to interrupt USB audio. Close any other controller that already owns the vendor interfaces. The app never takes the Mic's USB audio interfaces away from ALSA.

### Settings and troubleshooting

Knob assignments, colors and display preferences are stored in `~/.config/beacn/mix.json` or the equivalent XDG configuration directory. The service sends state to local clients over a private Unix socket under `$XDG_RUNTIME_DIR`. It makes no network requests.

```sh
systemctl --user status beacn.service
journalctl --user -u beacn.service -b
systemctl --user restart beacn.service
```

Use **Audio & display → Read device settings** to re-read the Mic. Let the service shut down normally so it can finish the current image transfer. To stop using the controller, run `systemctl --user disable --now beacn.service` and, on Omarchy, `omarchy plugin disable beacn.control`. This keeps preferences for later.

## Implementation and credits

Rust handles USB, audio subscriptions, the physical display and settings. Qt Quick supplies one shared UI for the desktop and the Omarchy plugin. See [development notes](AGENTS.md) for the code map and hardware-free test commands.

[BEACN Utility](https://github.com/beacn-on-linux/beacn-utility) and [the community USB protocol reference](https://github.com/beacn-on-linux/beacn-lib/tree/v0.4.6) helped identify device messages. This implementation uses its own Rust protocol code and depends on neither project. The product interaction references were the [Mix guide](https://support.beacn.com/en-US/beacn-mix-setup-guide-282019) and [Mic guide](https://support.beacn.com/en-US/beacn-mic-setup-guide-282017).

The EQ preview uses the [W3C Audio EQ Cookbook](https://www.w3.org/TR/audio-eq-cookbook/). The desktop host uses the Omarchy app templates and the shell theme integration developed for Venus Control. Icons are from [Pixelarticons](https://github.com/halfmage/pixelarticons) under the [MIT license](share/Pixelarticons.LICENSE).

[MIT](LICENSE). This project is unaffiliated with BEACN.
