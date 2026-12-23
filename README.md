# Lawn Toolkit

The UI toolkit for Lawn, the desktop shell of Medusa OS. A Rust port of
[Cutefish Toolkit](https://github.com/cutefishos/cutefish-toolkit) using
[GPUI Fast](https://github.com/longbridge/gpui-fast) as the rendering and windowing foundation.

## Port status

Foundation, core Linux utilities and the first advanced controls are ported. This is not yet a complete replacement for Cutefish Toolkit.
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
| ui/window_tab_bar | Native document tabs, rename, close, reorder, and overflow; actual transfer between windows remains application-owned |
| ui/editable_text, text_field, search_field, text_area | Native single- and multiline editing, IME and wrapping; context menu, compositor hints and outside autoscroll remain open |
| ui/scroll_bar, scroll_view | Native ScrollHandle with original overlay scrollbar geometry/behavior; no custom elasticity/kinetics |
| ui/header_button, header_button_group, navigation_buttons, round_image_button, sidebar_divider, window_controls, window_header | Native controls, original SVGs, and GPUI window requests |
| ui/menu, combo_box, row_combo_box, drop_down_popup | Native menus, selections, dropdowns and editable completion; shaped compositor glass and arrow still open |
| ui/image, image_info, image_view, animated_image, zoomable_image_view, icon | Native images, animation, zoom and theme lookup; see [images.md](docs/images.md) for codec and rendering limitations |
| ui/list_view, cell_layout | Native virtualized lists and cell layouts |
| base | Core desktop utilities, Linux processes/event loop/inotify, settings, MIME registry, locale and gettext; see [base-port.md](docs/base-port.md) and [system-port.md](docs/system-port.md) |
| ui/animation, layout, path, rounded/bubble shapes | Native GPUI math/geometry and animation; stock rendering, documented Skia differences |
| ui/dialog_window, about_dialog, toast, file_chooser | Native GPUI dialogs and optional Linux portal; see [dialogs.md](docs/dialogs.md) |
| Other views and controls, shell surfaces and compositor protocols | Open in [full source inventory](docs/port-status.md) |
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
The optional gpui-test-support feature enables actual GPUI test-window input and rendering tests. The test harness groups modules into model_suite and gpui_suite to avoid linking GPUI for every source test file; use test name filters to run specific modules. i18n_test remains separate for isolated gettext subprocess verification. They use GPUI's test platform; native Wayland compositor appearance is not covered.

See [all upstream module coverage](docs/port-status.md), [base utilities](docs/base-port.md), [segmented controls](docs/segmented-controls.md), [scrolling](docs/scrolling.md) and [text fields](docs/text-fields.md) for module usage and known gaps. The source module notes identify further differences from Cutefish. The port uses ICU segmentation for grapheme and word boundaries.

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
