# Lawn Toolkit

The UI toolkit for Lawn, the desktop shell of Medusa OS. A Rust port of
[Cutefish Toolkit](https://github.com/cutefishos/cutefish-toolkit) using
[GPUI Fast](https://github.com/longbridge/gpui-fast) as the rendering and windowing foundation.

## Port status

Foundation and first set of controls are ported. This is not yet a complete replacement for Cutefish Toolkit.
The port follows upstream file boundaries, names (in Rust style) and behavior.
Reference revision: [b7f50cfaec9c6a78c5591e34afbeadcead5c2765](https://github.com/cutefishos/cutefish-toolkit/tree/b7f50cfaec9c6a78c5591e34afbeadcead5c2765).

| Upstream | Rust status |
| --- | --- |
| ui/geometry | Ported, including HSV color math |
| ui/theme | Palette, metrics and GPUI-backed current theme |
| ui/color_id, color_mixer, color_provider | Ported color recipes, references, provider cache |
| ui/toolkit_colors | All 75 recipes, unchanged |
| ui/button, label | Native GPUI views; text shaping is GPUI rather than Skia (see module notes) |
| ui/toggle_control, check_box, switch | Checkbox, radio button/group and switch; native events, original check icon |
| ui/slider, progress_bar | Native views, original range/snap and progress animation logic |
| ui/segmented_control | Native segmented and Tabs variants |
| ui/window_tab_bar | State, metrics and layout core only; no rendered document tabs, drag/rename or inter-window transfer |
| ui/editable_text, text_field, search_field | Single-line text editing models and native GPUI input handling; TextArea not ported |
| ui/scroll_bar, scroll_view | Native ScrollHandle with original overlay scrollbar geometry/behavior; no custom elasticity/kinetics |
| Other views and controls (menus, dialogs, etc.), shell surfaces and compositor protocols | Not ported yet |
| Font reload, settings and cross-thread icon theme access | Not ported yet |

GPUI's window and rendering APIs will replace the old Skia/Wayland rendering
internals wherever equivalent capabilities already exist. No new blur engine
or custom compositor effect is included.

## Tests

```sh
cargo test --no-default-features
cargo test
cargo test --features gpui-test-support
```

The original C++ color calculations and provider produced the 150 ARGB values
(light and dark) in `tests/data/upstream_palette.argb` using the pinned source.
The Rust regression test compares every value exactly, including alpha.
The default feature enables GPUI Fast's native color conversion and application
theme state and controls; no-default-features runs model/geometry tests without GPUI.
The optional gpui-test-support feature enables actual GPUI test-window input and rendering tests. They use GPUI's test platform; native Wayland compositor appearance is not covered.

See [segmented controls](docs/segmented-controls.md), [scrolling](docs/scrolling.md) and [text fields](docs/text-fields.md) for module usage and known gaps. The source module notes identify further differences from Cutefish. The port uses ICU segmentation for grapheme and word boundaries.

## License and attribution

Original Cutefish Toolkit code: Copyright 2026 Reion Wong
<reionwong@gmail.com>, BSD-3-Clause. The original license is retained in
`LICENSE` and translated source files preserve their SPDX notices.
Lawn Toolkit is separately maintained and is not endorsed by Cutefish.

GPUI Fast 0.1.24 is Apache-2.0, Copyright Zed Industries, Inc. and Longbridge.
Its license is retained in `licenses/gpui-fast.txt`. Dependencies retain
their own license terms.

To independently check the C++ test fixture, clone the pinned upstream
revision and run `python3 scripts/check-upstream-palette.py /path/to/cutefish-toolkit`.
No Skia build is required for this check.
