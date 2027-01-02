# Lawn Toolkit

The UI toolkit for Lawn, the desktop shell of Medusa OS. A Rust port of
[Cutefish Toolkit](https://github.com/cutefishos/cutefish-toolkit) using
[GPUI Fast](https://github.com/longbridge/gpui-fast) as the rendering and windowing foundation.

## Port status

Foundation, Linux utilities, application widgets, native text, images, painting, scrolling and Wayland protocol adapters are implemented. This is not yet a complete drop-in replacement for Cutefish Toolkit.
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
| ui/slider, progress_bar | Native views, original range/snap, progress and BusyIndicator animation logic |
| ui/segmented_control | Native segmented and Tabs variants |
| ui/window_tab_bar | Native document tabs, rename, close, reorder, and overflow; actual transfer between windows remains application-owned |
| ui/editable_text, text_field, search_field, text_area | Native single- and multiline editing, IME and wrapping; original context menu, native internal selection autoscroll; compositor hints remain limited |
| ui/scroll_bar, scroll_view | Native ScrollHandle and original scroller kinetics, elasticity and reusable paged mode; [native Wayland phase compatibility patch](docs/scrolling.md#linux-wayland-pointer-phases-gpui-fast-0124) and documented touchscreen limits |
| ui/header_button, header_button_group, navigation_buttons, round_image_button, sidebar_divider, window_controls, window_header | Native controls, original SVGs, GPUI window requests and tested CPU window-control bitmap export |
| ui/menu, combo_box, row_combo_box, drop_down_popup | Native menus, selections, dropdowns and editable completion; native arrow path; compositor glass remains limited |
| ui/image, image_info, image_view, animated_image, zoomable_image_view, icon | Native images, animation, zoom and theme lookup; see [images.md](docs/images.md) and [optional native codecs](docs/native-image-codecs.md) for limitations |
| ui/list_view, cell_layout | Native virtualized lists and cell layouts |
| base | Core desktop utilities, Linux processes/event loop/inotify, settings, MIME registry, locale and gettext; see [base-port.md](docs/base-port.md) and [system-port.md](docs/system-port.md) |
| ui/animation, layout, path, rounded/bubble shapes | Native GPUI math/geometry and animation; stock rendering, documented Skia differences |
| ui/dialog_window, about_dialog, toast, file_chooser | Native GPUI dialogs and optional Linux portal; see [dialogs.md](docs/dialogs.md) |
| ui/painter, canvas_2d, bitmap, raster_image, retained_bitmap | Native GPUI scene and dynamic texture adapters; existing CPU bitmap library; see [painting](docs/painting.md), [raster](docs/raster.md) and [retained bitmap](docs/retained-bitmap.md) |
| ui/application, window, clipboard, drag, file_drop_area | Native GPUI lifecycle and input, plus state persistence; see [platform](docs/platform.md) |
| ui/view, keys, event, touch, test_driver, test_input | Native entities and test input routing; see [view/events](docs/view-events-tests.md) |
| ui/font_file, font_fallback, text_context, text_layout | Native Fontconfig/GPUI font and layout support; see [native fonts](docs/native-fonts-and-text-layout.md) |
| Internal platform/renderer and compositor protocol modules | Native GPUI/WGPU and optional protocol adapters; see [full source inventory](docs/port-status.md) and [capability audit](docs/native_capability_audit.md) |

GPUI's window and rendering APIs will replace the old Skia/Wayland rendering
internals wherever equivalent capabilities already exist. No new blur engine
or custom compositor effect is included. See [remaining native gaps](docs/remaining-native-gaps.md) for the exact platform and renderer boundaries. Optional Wayland extensions use shipped protocol descriptions, without changing stock GPUI native surface roles. See [the stock-GPUI extension plan](docs/stock-gpui-extension-plan.md) for the no-permanent-fork approach.

## Base-first GUI API

The standard GUI API now uses actual gpui-base primitives, styled with the
Lawn theme. Import raw Base primitives from `lawn_toolkit::components`; use
`ui::controls` and `ui::input` for Lawn presentation. Initialize exactly
once per application with `ui::init`. Read the [breaking migration guide](docs/base-first-migration.md),
[collections](docs/base-collections.md), and [input migration](docs/base-inputs.md).
The model-only and specialized native desktop contracts remain separate.

### Lawn additions and gpui-base reuse

The following are new Lawn APIs, not claims of a Cutefish upstream port.
They retain the existing Lawn theme and use the pinned Base primitives
where the public behavior matches.

| Module | Purpose |
| --- | --- |
| ui/color_palette | Accessible color radio palette on gpui-base ColorSwatch, with exact Lawn colors and transparency preview |
| ui/table | Lawn-styled read-only tables for small data sets; gpui-base table semantics, no separate data model; see [data tables](docs/data-table.md) |
| ui/accordion | Expandable settings section with gpui-base Accordion activation/mounting and Lawn focus restoration; see [disclosure sections](docs/disclosure-section.md) |
| ui/pagination | Controlled page navigation using gpui-base PaginationState and native actions; see [pagination](docs/pagination-bar.md) |
| ui/nav_stack | Immediate retained browser-style history on gpui-base NavStack, with guarded focus transfer |
| ui/sparkline | Passive bounded telemetry line using gpui-base scales and shapes; see [sparklines](docs/sparkline.md) |
| ui/resizable | Styled gpui-base resizable multi-pane layout, separate from existing SidebarDivider |
| ui/tooltip | Shared named tooltip content in the Dock style, without a second host |
| ui/avatar | Passive named account image and decorative account badge with gpui-base image/fallback slots |

See [the gpui-base component integration guide](docs/gpui-base-components.md)
for the compatibility decisions and how to avoid multiple state owners.

## Native frame presentation and output inventory (optional)

The stock GPUI Fast 0.1.24 runtime has neither presentation receipts nor the live
Wayland output inventory. To enable either feature, prepare the same three patched crates and use
their Cargo overrides at the **application workspace root** (Python 3.12+, GNU patch):

```sh
python3 /path/to/lawn-toolkit/scripts/prepare-gpui-presentation.py "$PWD/deps/presentation"
cargo build --features lawn-toolkit/native-frame-presentation --config "$PWD/deps/presentation/patch.toml"
```

For exact LayerShell output selection, enable `lawn-toolkit/native-output-inventory`
instead of, or alongside, `lawn-toolkit/native-frame-presentation`. Stock builds need neither feature.
Keep using the generated config on subsequent builds; review the first lockfile change.
The three original GPUI 0.1.24 registry archives and the presentation patches
through GPUI `f837203be3caff8a9a70466ecb0fb8f4c0e8a80c` are unchanged. The helper
applies two separately checksummed local route-observation patches for GPUI and
GPUI Linux, derived from reviewed candidate Git tree
`b2736899a208ff7612441d8afc3f56eb5f6c48c2` on that exact parent. This is a local
release-overlay delta, not a published GPUI commit or a new registry release.
It adds only the route observed by the exact current GPUI connection; no
connection selection, fallback, authentication, roles, or privileges change.
After the existing Linux route patch the helper applies a separate checksummed
local constructor-cleanup delta, reviewed GPUI candidate tree
`2234331b70098022f52f41452714faaad2010b24` on the route tree above. The delta
retains the actual native root, role and extensions in one temporary owner
until renderer construction succeeds, and releases unfinished resources on
failure. Successful native request/render order is unchanged; fractional-scale
resources are released with normal teardown. It adds no role or startup path.
The subsequent checksummed GPUI and Linux scoped-host observation patches are
derived from local reviewed GPUI candidate tree
`647f1de2308a2b026649bb7e1d63799f6239b4ac` on the constructor-cleanup tree.
The client observes the one actual manager lifetime only on an existing
inherited renderer. Named renderers are unchanged. No manager receipt or
route label is authentication, role acceptance, input, presentation or
startup readiness. It sends no role preparation or child requests.
The six copied protocol XML files under `src/fast/lawn_shell_host/` are
byte-identical to `protocols/` in os-medusa/lawn-compositor commit
`4c625c5c03a845424af54becbb8591887ed0496e`; their original BSD-3-Clause
notices are retained. The normalized Linux manifest enables the existing
bitflags 2 dependency only with Wayland, for the canonical generated
bitfield enum types (its inactive `Cargo.toml.orig` mirrors that declaration).
This is not a new upstream GPUI commit or registry release.
For supervised startup, the opt-in `Application::run_on_inherited_wayland`
requires the initial renderer transport already captured by GPUI. It refuses
a missing transport before running and never opens a named socket or switches
windowing modes. Ordinary Wayland applications retain their existing startup.

`App::open_lawn_passive_role` is available only on that supervised renderer.
Panel and Dock each use a virgin root, a current scoped manager, one explicitly
pinned output, no input and no reserved area. A window handle is not a role
receipt; `Window::lawn_passive_role_observation` reports the actual typed
server acceptance or revocation. It neither requests component services nor
certifies presentation. The separate typed
`App::watch_lawn_geometry` companion observes only the original manager's
published display service identity and selected outputs. It never opens a bus
or grants a component role; consumers must independently check the actual bus
and current geometry before preparing either window.

Package provenance must account for the helper, all three original presentation
patches, both local route-observation patches, the Linux constructor-cleanup
patch, the scoped-host, inherited-startup, passive-role and geometry-observer patch pairs, the exact Toolkit revision,
and the original archive checksums. Existing GPUI overrides must be combined in
the same source directories, not replaced. The helper does not touch Cargo's cache or enable the scroll/pointer
patches. Register `track_frame` in the owning role's root render; after awaiting,
check `for_current` against the live content pin. Native configure, input and secure
session admission remain separate. No positive result is synthesized on a backend
without supported Wayland feedback.

## Native demo

Run the [Lawn Toolkit gallery](docs/gallery.md) on Linux or capture both themes using GPUI’s native WGPU headless renderer. For a real compositor-blurred LayerShell panel, see [native Wayland blur](docs/native-wayland-blur.md). No desktop compositor blur is claimed by the captures.

## Tests

Toolkit generates `Cargo.lock` locally. Package builds should retain the exact
generated workspace lockfile and use `--locked` with the same dependency overrides.

```sh
cargo test --no-default-features
cargo test
cargo test --features gpui-test-support -- --test-threads=1
# Linux-only optional D-Bus peer tests and Wayland protocol tests
cargo test --features gpui-test-support,dbus-test-support,wayland-extensions -- --test-threads=1
```

The original C++ color calculations and provider produced the 150 ARGB values
(light and dark) in `tests/data/upstream_palette.argb` using the pinned source.
The Rust regression test compares every value exactly, including alpha.
The default feature enables GPUI Fast's native color conversion and application
theme state and controls; no-default-features runs model/geometry tests without GPUI.
The optional gpui-test-support feature enables actual GPUI test-window input and rendering tests. The test harness groups modules into model_suite and gpui_suite to avoid linking GPUI for every source test file; use test name filters to run specific modules. i18n_test remains separate for isolated gettext subprocess verification. The retained-bitmap mock uses a separate test binary because GPUI installs its dynamic-texture backend only once per process; mixing it with gallery GPU captures would replace the test's intended environment. They use GPUI's test platform; native Wayland compositor appearance is not covered.

See the [December regression audit](docs/regression-audit-2026-12-31.md) for verified fixes and the remaining stock GPUI pointer-pairing failure.

See [all upstream module coverage](docs/port-status.md), [base utilities](docs/base-port.md), [segmented controls](docs/segmented-controls.md), [scrolling](docs/scrolling.md) and [text fields](docs/text-fields.md) for module usage and known gaps. The source module notes identify further differences from Cutefish. The port uses ICU segmentation for grapheme and word boundaries.

## License and attribution

The original Cutefish Toolkit BSD-3-Clause license is retained in
[`LICENSE`](LICENSE). Historical SPDX notices from the Rust port are
centralized with their exact source paths in
[`SOURCE-NOTICES.txt`](SOURCE-NOTICES.txt); they do not attribute
authorship of the new Rust implementation to the original copyright holder.
Vendored source assets, fixtures and third-party notices remain unchanged.
Lawn Toolkit is separately maintained and is not endorsed by Cutefish.

GPUI Fast 0.1.24 is Apache-2.0, Copyright Zed Industries, Inc. and Longbridge.
Its license is retained in `licenses/gpui-fast.txt`. gpui-base 1.1.0
is Apache-2.0; its license is retained in `licenses/gpui-base-Apache-2.0.txt`.
Dependencies retain their own license terms.

To independently check the C++ test fixture, clone the pinned upstream
revision and run `python3 scripts/check-upstream-palette.py /path/to/cutefish-toolkit`.
No Skia build is required for this check.
