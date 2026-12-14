---
name: beacn-mix-display
description: Change or verify the physical BEACN Mix screen, including faders, dials, Big type, Focus, Hybrid timing, monochrome icons, per-column refresh and the offline HTML preview.
---

# BEACN Mix display

## Preserve the hardware layout

Start with `core/display.rs`. The 800 × 480 screen is made of four 200 × 480 JPEG columns, each centered over a physical knob. Use global coordinates for artwork that crosses a boundary. The renderer clips to the current column.

- Keep hardware output monochrome. Channel colors belong to the desktop and dropdown. Use compact uppercase labels, 18 px Pixelarticons and space between the icon, label, level and percentage.
- Faders use long square-ended tracks. The default centers travel between rows 112 and 402. Preserve flat rail ends, clear ticks and distinct states for 0%, 100%, muted and idle. Test a long Unicode label.
- `core/settings.rs` stores `faders`, `dials`, `bigType`, `focus` or `hybrid`. Keep older profiles loading with the default Faders layout. Hybrid shows Dials until an adjustment, then Focus for 1.6 seconds from the last adjustment. Test the return even with no more audio events.
- `core/mix.rs` selects the view and tracks dirty columns. A view change or change to the focused readout affects the entire screen. A single background channel usually needs one column. Finish each JPEG transfer before changing columns or shutting down.

## Check without a mixer

Run from the repo root with fontconfig and a monospace font installed.

```sh
bin/build
cargo test --locked display::tests
cargo test --locked mix::tests
out=$(mktemp -d)
for layout in faders dials bigType focus hybrid; do
  build/beacnctl preview "$out/$layout.jpg" "$layout"
done
printf 'Mix previews saved in %s\n' "$out"
```

Inspect the images at native size. A still Hybrid preview starts in Dials. Exercise its transition in [the standalone demo](../../../docs/mix-preview.html) and the Rust timing tests. The HTML draws its own illustration. For visual revisions, compare it with the native renderer and update the affected demo and README images together. Use only synthetic channel data.
