# BEACN Control

**Use your BEACN Mic and Mix on Linux.** Put Discord on one knob, your browser on another, and keep the other two for your mic and speakers. Tune your voice, change the screen on the Mix, and switch outputs from a native Qt panel or the Omarchy bar.

[Download v0.2.2](https://github.com/itsNintu/beacn-control/releases/latest) · [Install](#install) · [Screenshots](#screenshots) · [Mix layouts](#mix-display) · [Shortcuts](#shortcuts) · [MIT license](LICENSE)

![BEACN Control showing four assigned channels and mic controls alongside the matching monochrome faders on an illustrated Mix](docs/beacn-control.png)

**[Try the interactive Mix preview](https://github.com/itsNintu/beacn-control/releases/download/v0.2.2/mix-preview.html)** · Download the HTML file and open it locally. Drag a fader, click a channel to mute it, or choose **Hybrid** and turn a simulated knob. The preview runs offline without hardware.

## Supported hardware

| Device | USB ID | Firmware tested | Controls |
| --- | --- | --- | --- |
| **BEACN Mix** | `33ae:0004` | `1.2.0.83` | Four knobs, press to mute, hold to switch outputs, app groups, five screen layouts and idle dimming |
| **BEACN Mic** | `33ae:0001` | `1.2.0.188` | Gain, monitoring, voice processing, nine-band EQ, headphone output and EQ, light ring |

Use either device on its own or one of each together. **Mix Create and Studio are currently unsupported.** [Request another model](https://github.com/itsNintu/beacn-control/issues/new?template=device-support.md).

**Automatic USB detection** starts the controller when either device connects, including at login. It stops and closes its controls when you unplug the last supported device. On Omarchy the mixer icon follows the same rule. The system watches device events without periodic USB scans or opening a window over your work.

This is an independent, experimental project tested on Omarchy. USB communication, knob polling and display transfers have been tested with the devices above. Hands-on reports about encoder direction, button behavior and mic settings are welcome. The app leaves firmware and USB audio mode alone.

## Install

Start with a Linux desktop running a systemd user session and PipeWire with `pipewire-pulse`, or a compatible PulseAudio server. Omarchy is optional. Choose one installation method.

### Arch Linux and Omarchy

Download the [x86-64 package](https://github.com/itsNintu/beacn-control/releases/download/v0.2.2/beacn-control-0.2.2-1-x86_64.pkg.tar.zst) and [SHA256SUMS](https://github.com/itsNintu/beacn-control/releases/download/v0.2.2/SHA256SUMS) into the same directory. Open a terminal there and run

```sh
sha256sum --check --ignore-missing SHA256SUMS
sudo pacman -U ./beacn-control-0.2.2-1-x86_64.pkg.tar.zst
beacn-setup
beacn
```

Run `beacn-setup` as your desktop user after installing or upgrading. It enables automatic USB detection, restarts the controller if a device is connected and registers the mixer icon beside the Omarchy audio control. Use `beacn-setup --no-bar` to skip the widget. The package includes a USB access rule for the two supported device IDs. If a device was already plugged in and reports an access error, reconnect it when convenient.

### Build from source

You need current stable Rust with Cargo, a C++17 compiler, CMake 3.21 or newer, pkg-config, libusb, libpulse, fontconfig, a monospace font, Python 3 and Qt 6. The Qt build uses Core, GUI, Network, DBus, QML, Quick, Quick Controls, SVG and Test. Install the Qt Wayland plugin for Wayland sessions. The release was built with Qt 6.12.

On Arch, install the build dependencies. If you already manage Rust with rustup or mise, omit `rust` from the package list.

```sh
sudo pacman -S --needed git base-devel cmake rust libusb libpulse fontconfig ttf-liberation \
  qt6-base qt6-declarative qt6-svg qt6-wayland python
```

Build the release and run its tests, then try the native app with simulated hardware. For the latest development source, leave out `--branch v0.2.2`.

```sh
git clone --branch v0.2.2 https://github.com/itsNintu/beacn-control.git
cd beacn-control
bin/test
build/beacn --demo
```

To use your devices, close the demo and run `bin/install` as your desktop user. It installs under `~/.local`, enables the user service and sets up the Omarchy widget when available. Keep `~/.local/bin` on your desktop session’s `PATH`. Use `bin/install --no-bar` for just the desktop app and service.

## First mix

1. **Pick a source.** Click a channel name. Choose a device, an app group or individual apps. If a program is missing, start playing audio in it. Pick several apps to move their volume together.
2. **Set levels.** Turn a knob or drag its slider. Press the knob or click its icon to mute. Adjusting a muted channel keeps it muted. An idle app becomes active when it starts playing again.
3. **Set up output switching.** Open **Audio & display** and choose a second output. Hold any knob to switch between your speakers and headphones.
4. **Tune the mic.** Choose **Use as input** to make the BEACN Mic the default recording device. Start with gain and monitoring, then try **Voice processing** or **Microphone EQ**. Device edits take effect immediately and can persist on the mic.

The desktop app and Omarchy dropdown share the same controls, with English, Danish and Arabic translations. Linux input volume and mute affect the audio server. Mic gain, monitoring, processing, headphone settings and lighting go to the microphone.

## Screenshots

| Knob assignment | Voice processing | Microphone EQ |
| :---: | :---: | :---: |
| [![Knob assignment with source list and panel colors](docs/assignment.png)](docs/assignment.png) | [![Noise suppression, expander and compressor controls](docs/voice.png)](docs/voice.png) | [![Nine-band microphone EQ and frequency response graph](docs/equalizer.png)](docs/equalizer.png) |

<details>
<summary>Audio routing, headphones and light ring</summary>

| Audio & display | Headphones | Light ring |
| :---: | :---: | :---: |
| [![Layout picker, display brightness and audio devices](docs/audio-display.png)](docs/audio-display.png) | [![Headphone levels, output mode and EQ](docs/headphones.png)](docs/headphones.png) | [![Light patterns and separate mute and sleep states](docs/lighting.png)](docs/lighting.png) |

</details>

The [overview](docs/overview.png) and screenshots use the app’s demo data. The opening illustration pairs the desktop panel with the same 800 × 480 renderer used on the Mix. The EQ curve estimates the filter response at 48 kHz. The app never records or analyzes audio samples.

## Mix display

Select **Audio & display → Mix display**. The choice is saved immediately. Every layout uses monochrome icons and compact labels. The four positions line up with the physical knobs. Colors chosen in the assignment editor apply to the desktop and bar controls.

| Faders · default | Dials |
| :---: | :---: |
| ![Vertical faders with level ticks](docs/mix.jpg) | ![Four rings showing knob positions](docs/mix-dials.jpg) |
| **Big type** | **Focus** |
| ![Large percentages with horizontal tracks](docs/mix-big-type.jpg) | ![Active output enlarged above four small channel levels](docs/mix-focus.jpg) |

**Hybrid** starts with Dials, switches to Focus while you adjust a knob and returns 1.6 seconds after the last adjustment. The displays show volume settings. You can also change brightness, dim time and volume per step.

## Shortcuts

| Key | Action | Key | Action |
| --- | --- | --- | --- |
| `1`–`4` | Mute or unmute a channel | `Ctrl` + `1`–`4` | Assign a channel |
| `M` | Mute or unmute BEACN Mic | `D` | Audio & display |
| `V` | Voice processing | `E` | Microphone EQ |
| `H` | Headphones | `L` | Light ring |
| `R` | Read device settings | `?` | Show shortcuts |
| `Esc` | Back | `Q` | Close the panel |

## Terminal

```sh
beacn --window                       # Resizable desktop window
beacn --demo                         # Simulated devices and audio
beacnctl connected                   # Exit 0 for a supported device, 1 when absent (current source)
beacnctl status                      # Current devices and levels as JSON
beacnctl preview /tmp/mix.jpg dials  # Render a sample display without USB
```

Preview layouts are `faders`, `dials`, `bigType`, `focus` and `hybrid`. To try the command protocol without changing live audio, use the simulated service. Knob numbers in JSON start at zero.

```sh
printf '%s\n' '{"op":"level","knob":0,"value":32}' '{"op":"mute","knob":2}' close | beacnctl demo
```

`mute` turns a knob’s sound off or back on. Add `"muted":true` or `"muted":false` to say which.

## Troubleshooting

<details>
<summary>The service is offline or a device is missing</summary>

An inactive service is normal with both devices unplugged. The user unit `beacn.path` waits for udev changes without a running controller. Once connected, libusb reports arrivals and removals. The physical Mix still needs regular input reads while attached. Check the watcher and controller with the following commands. Run `beacnctl status` with at least one device connected.

```sh
systemctl --user status beacn.path beacn.service
journalctl --user -u beacn.service -b
beacnctl status
```

Close any other controller that owns the device. If the watcher is missing, rerun `beacn-setup` for the Arch package or `bin/install` for a source installation. Use **Audio & display → Read device settings** to read the mic again.

</details>

<details>
<summary>USB access denied after a source install</summary>

From the project directory, install the optional rule for the active local user.

```sh
sudo install -Dm644 share/70-beacn.rules /etc/udev/rules.d/70-beacn.rules
sudo udevadm control --reload-rules
```

Unplug and reconnect the affected device when you can interrupt its audio. The service claims only the vendor interfaces and leaves USB audio with ALSA.

</details>

<details>
<summary>Settings, updates and removal</summary>

Knob assignments, panel colors and display preferences live in `~/.config/beacn/mix.json` or the equivalent XDG config directory. The service shares state over a private Unix socket under `$XDG_RUNTIME_DIR` and makes no network requests.

To update a source installation, pull the new code and rerun `bin/install`. For the Arch package, install the new package and rerun `beacn-setup`. Both installers activate the new controller in your current session.

To stop automatic activation, run `systemctl --user disable --now beacn.path beacn.service`. On Omarchy, disable the widget with `omarchy plugin disable beacn.control`. For a package installation, remove it with `sudo pacman -R beacn-control`. Your preferences stay in place.

</details>

## Contributing

[Report a bug](https://github.com/itsNintu/beacn-control/issues/new?template=bug-report.md) or [request device support](https://github.com/itsNintu/beacn-control/issues/new?template=device-support.md). Include your Linux distribution, BEACN model, firmware and the steps to reproduce. Remove serial numbers, personal paths and unrelated app names from logs.

The [development guide](AGENTS.md) covers the Rust service, Qt panel, Omarchy plugin and local protocol. Run `cargo fmt --check`, `cargo clippy --locked --all-targets -- -D warnings` and `bin/test` before opening a pull request. Tests use simulated devices.

## Credits and license

[BEACN Utility](https://github.com/beacn-on-linux/beacn-utility) and the [community USB protocol reference](https://github.com/beacn-on-linux/beacn-lib/tree/v0.4.6) helped identify device messages. BEACN Control implements its own Rust protocol and UI. The [Mix guide](https://support.beacn.com/en-US/beacn-mix-setup-guide-282019) and [Mic guide](https://support.beacn.com/en-US/beacn-mic-setup-guide-282017) informed the controls.

The EQ preview uses the [W3C Audio EQ Cookbook](https://www.w3.org/TR/audio-eq-cookbook/). The desktop uses the Omarchy app templates by David Heinemeier Hansson and theme integration developed for [Venus Control](https://github.com/itsNintu/venus-control). [Pixelarticons](https://github.com/halfmage/pixelarticons) are by Gerrit Halfmann under the [MIT license](share/Pixelarticons.LICENSE). This software is based in part on the work of the Independent JPEG Group.

[MIT licensed](LICENSE). BEACN Control is unaffiliated with BEACN.
