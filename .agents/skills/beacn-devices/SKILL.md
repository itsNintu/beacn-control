---
name: beacn-devices
description: Develop or debug BEACN Control’s Rust service, Mic processing, Mix encoder events, app assignments, audio routing, device reconnects or client protocol. Use the isolated simulator for control tests.
---

# BEACN devices and audio

## Trace a request

Start at `core/model.rs`. The tagged `Command` enum accepts camelCase JSON and rejects unknown fields. Both `Model::physical` and clients reach `Model::apply`. Keep the four knob indices zero-based in requests and one-based in labels. Inspect the resulting `snapshot` and errors in both clients after a schema change.

- **Audio** goes through `core/audio.rs` via libpulse. Distinguish following the default device from a fixed endpoint or an app group. Test disappearing streams, muted channels and inactive targets. An app mute must leave microphone input alone. Output switching depends on an explicitly chosen alternate.
- **Mic** writes use the firmware-specific field table in `core/mic.rs`. Validate finite values, encoding, range and response address before accepting readback. A new field needs evidence for the supported firmware, a demo value and a rejected-value test. Device gain and monitor levels have different units from Linux input percentages.
- **Mix** reports in `core/mix.rs` establish a baseline on connection. Preserve the distinction between a click and a long press, including a button already down during reconnect. Check that one gesture produces one action.
- **Connection and persistence** live in `core/usb.rs`, `core/service.rs` and `core/settings.rs`. Restrict claims to verified vendor interfaces so ALSA retains audio. Keep routing and screen preferences compatible with older profiles. Mic edits can persist on the hardware and stay out of `mix.json`.

## Test without touching the live service

For USB lifecycle changes, test cold plug, both unplug orders and rapid replug. `share/beacn.path` watches the udev seat directory. The service condition checks exact USB IDs before starting. While attached, `usb::watch` queues libusb events and the service coalesces them. Keep USB discovery event-driven and error retries bounded. The connected Mix’s input reports and display keepalive are separate from discovery. Last removal sends an `unplugged` event to watching clients and closes the socket.

Run from the repo root. The demo prints an initial snapshot, then one reply per request. The last request below should return an error and leave gain at 13.

```sh
bin/build
printf '%s\n' '{"op":"bind","knob":2,"targets":["app:discord","app:spotify"]}' \
  '{"op":"mute","knob":2}' '{"op":"mic","id":"gain","value":13}' \
  '{"op":"mic","id":"gain","value":21}' close | build/beacnctl demo
cargo test --locked
ctest --test-dir build -R '^client_session$' --output-on-failure
```

`tests/session.py` creates private runtime and config directories for a simulated socket service. It tests status, watch, invalid requests and shutdown. A normal `beacnctl send` talks to the logged-in user’s service. Use live edits only for an intended hardware change. Keep app names and audio device details out of shared logs.
