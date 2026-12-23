# Cutefish Toolkit migration inventory

Reference: [b7f50cfaec9c6a78c5591e34afbeadcead5c2765](https://github.com/cutefishos/cutefish-toolkit/tree/b7f50cfaec9c6a78c5591e34afbeadcead5c2765). This checklist covers every header in the pinned upstream `src/` tree, including private and platform-specific modules. “Ported” means the stated Rust surface exists and has been tested at the level documented; it does not assert Skia-identical visual output or complete OS compositor interoperability. A planned GPUI/Rust mapping remains open until a consumer and applicable behavior tests are verified. No placeholder is counted as completion.

Modules already covered by GPUI/Rust do not need a second implementation. Preserve source behavior, license notices and application-facing APIs where feasible; explicitly document any incompatible platform behavior. The project is not marked fully migrated while items remain open or partial.

### base

| Upstream module | Status |
| --- | --- |
| `base/application_bundle` | Open: port not yet completed |
| `base/application_registry` | Open: port not yet completed |
| `base/auto_reset` | Ported/tested: Rust data and ownership adaptation; see source notes |
| `base/byte_stream` | Ported/tested: Rust data and ownership adaptation; see source notes |
| `base/collator` | Open: port not yet completed |
| `base/command_line` | Ported/tested: Rust data and ownership adaptation; see source notes |
| `base/dbus` | Open: port not yet completed |
| `base/dbus_types` | Open: port not yet completed |
| `base/desktop_entry` | Open: port not yet completed |
| `base/elapsed_timer` | Ported/tested: Rust data and ownership adaptation; see source notes |
| `base/event_loop` | Open: map to stock GPUI/Rust API and validate consumers; not yet declared replaced |
| `base/file` | Open: port not yet completed |
| `base/file_watcher` | Open: port not yet completed |
| `base/geometry` | Ported/tested: Rust data and ownership adaptation; see source notes |
| `base/hash` | Ported/tested: Rust data and ownership adaptation; see source notes |
| `base/i18n` | Open: port not yet completed |
| `base/json` | Open: port not yet completed |
| `base/local_socket` | Open: port not yet completed |
| `base/locale` | Open: port not yet completed |
| `base/logging` | Open: port not yet completed |
| `base/lru_cache` | Ported/tested: Rust data and ownership adaptation; see source notes |
| `base/mime_apps` | Open: port not yet completed |
| `base/mime_database` | Open: port not yet completed |
| `base/paths` | Open: port not yet completed |
| `base/process` | Open: port not yet completed |
| `base/property_list` | Open: port not yet completed |
| `base/region` | Ported/tested: Rust data and ownership adaptation; see source notes |
| `base/session_language` | Open: port not yet completed |
| `base/settings` | Open: port not yet completed |
| `base/signal` | Ported/tested: Rust data and ownership adaptation; see source notes |
| `base/strings` | Ported/tested: Rust data and ownership adaptation; see source notes |
| `base/thread_pool` | Open: map to stock GPUI/Rust API and validate consumers; not yet declared replaced |
| `base/timer` | Open: map to stock GPUI/Rust API and validate consumers; not yet declared replaced |
| `base/transform` | Ported/tested: Rust data and ownership adaptation; see source notes |
| `base/url` | Ported/tested: Rust data and ownership adaptation; see source notes |
| `base/uuid` | Ported/tested: Rust data and ownership adaptation; see source notes |
| `base/weak_ptr` | Ported/tested: Rust data and ownership adaptation; see source notes |

### ui

| Upstream module | Status |
| --- | --- |
| `ui/about_dialog` | Open: port not yet completed |
| `ui/animated_image` | Open: port not yet completed |
| `ui/animation` | Open: port not yet completed |
| `ui/appearance` | Open: port not yet completed |
| `ui/application` | Open: port not yet completed |
| `ui/bitmap` | Open: port not yet completed |
| `ui/bitmap_painter` | Open: map to stock GPUI/Rust API and validate consumers; not yet declared replaced |
| `ui/bitmap_private` | Open: map to stock GPUI/Rust API and validate consumers; not yet declared replaced |
| `ui/blurred_copy` | Open: compositor/renderer-specific compatibility requires verification |
| `ui/bubble_shape` | Open: port not yet completed |
| `ui/button` | Ported native view and event model; stock rounded corners |
| `ui/canvas_2d` | Open: map to stock GPUI/Rust API and validate consumers; not yet declared replaced |
| `ui/cell_layout` | Open: port not yet completed |
| `ui/check_box` | Ported checkbox, radio, group |
| `ui/clipboard` | Open: map to stock GPUI/Rust API and validate consumers; not yet declared replaced |
| `ui/color_id` | Ported |
| `ui/color_mixer` | Ported |
| `ui/color_profile` | Open: port not yet completed |
| `ui/color_provider` | Ported |
| `ui/combo_box` | Open: port not yet completed |
| `ui/dated_icon` | Open: port not yet completed |
| `ui/dialog_window` | Open: port not yet completed |
| `ui/drag` | Open: map to stock GPUI/Rust API and validate consumers; not yet declared replaced |
| `ui/drop_down_popup` | Open: port not yet completed |
| `ui/editable_text` | Partial: native single-line editing model |
| `ui/embedded_files` | Open: port not yet completed |
| `ui/embedded_gpu` | Open: compositor/renderer-specific compatibility requires verification |
| `ui/embedded_gpu_private` | Open: compositor/renderer-specific compatibility requires verification |
| `ui/embedded_host` | Open: compositor/renderer-specific compatibility requires verification |
| `ui/embedded_platform_window` | Open: compositor/renderer-specific compatibility requires verification |
| `ui/embedded_window` | Open: compositor/renderer-specific compatibility requires verification |
| `ui/event` | Open: map to stock GPUI/Rust API and validate consumers; not yet declared replaced |
| `ui/fast_blur` | Open: compositor/renderer-specific compatibility requires verification |
| `ui/fast_blur_effect` | Open: compositor/renderer-specific compatibility requires verification |
| `ui/file_chooser` | Open: port not yet completed |
| `ui/file_drop_area` | Open: port not yet completed |
| `ui/font_fallback` | Open: map to stock GPUI/Rust API and validate consumers; not yet declared replaced |
| `ui/font_file` | Open: map to stock GPUI/Rust API and validate consumers; not yet declared replaced |
| `ui/frame_client` | Open: map to stock GPUI/Rust API and validate consumers; not yet declared replaced |
| `ui/frame_submission` | Open: map to stock GPUI/Rust API and validate consumers; not yet declared replaced |
| `ui/frame_submission_private` | Open: map to stock GPUI/Rust API and validate consumers; not yet declared replaced |
| `ui/geometry` | Ported (logical/device geometry and ARGB/HSV) |
| `ui/geometry_conversions` | Open: map to stock GPUI/Rust API and validate consumers; not yet declared replaced |
| `ui/gif_decoder` | Open: port not yet completed |
| `ui/glyph_run` | Open: map to stock GPUI/Rust API and validate consumers; not yet declared replaced |
| `ui/header_backdrop` | Open: compositor/renderer-specific compatibility requires verification |
| `ui/header_button` | Open: port not yet completed |
| `ui/header_button_group` | Open: port not yet completed |
| `ui/icon` | Open: port not yet completed |
| `ui/icon_image` | Open: port not yet completed |
| `ui/icon_loader` | Open: port not yet completed |
| `ui/image` | Open: port not yet completed |
| `ui/image_decoder` | Open: port not yet completed |
| `ui/image_formats` | Open: port not yet completed |
| `ui/image_info` | Open: port not yet completed |
| `ui/image_view` | Open: port not yet completed |
| `ui/keys` | Open: map to stock GPUI/Rust API and validate consumers; not yet declared replaced |
| `ui/label` | Partial: native styled text, elision and layout; no exact Skia raster/line ink or link hit testing |
| `ui/layer` | Open: map to stock GPUI/Rust API and validate consumers; not yet declared replaced |
| `ui/layout` | Open: map to stock GPUI/Rust API and validate consumers; not yet declared replaced |
| `ui/line_break_unicode` | Open: port not yet completed |
| `ui/line_breaks` | Open: port not yet completed |
| `ui/list_view` | Open: port not yet completed |
| `ui/masked_layer` | Open: port not yet completed |
| `ui/menu` | Open: port not yet completed |
| `ui/multi_effect_blur` | Open: compositor/renderer-specific compatibility requires verification |
| `ui/navigation_buttons` | Open: port not yet completed |
| `ui/outer_shadow_private` | Open: port not yet completed |
| `ui/painter` | Open: map to stock GPUI/Rust API and validate consumers; not yet declared replaced |
| `ui/path` | Open: map to stock GPUI/Rust API and validate consumers; not yet declared replaced |
| `ui/path_private` | Open: map to stock GPUI/Rust API and validate consumers; not yet declared replaced |
| `ui/platform_window` | Open: map to stock GPUI/Rust API and validate consumers; not yet declared replaced |
| `ui/popup_glass` | Open: compositor/renderer-specific compatibility requires verification |
| `ui/progress_bar` | Ported determinate/indeterminate; separate busy indicator not yet |
| `ui/raster_image` | Open: port not yet completed |
| `ui/round_image_button` | Open: port not yet completed |
| `ui/rounded_path` | Open: port not yet completed |
| `ui/rounded_shape` | Open: port not yet completed |
| `ui/row_combo_box` | Open: port not yet completed |
| `ui/scroll_bar` | Ported overlay thumb geometry and interaction |
| `ui/scroll_view` | Partial: GPUI ScrollHandle-backed viewport, omits Cutefish-specific kinetics |
| `ui/scroller` | Open: port not yet completed |
| `ui/search_field` | Partial: single-line native search and icons |
| `ui/segmented_control` | Ported segmented and TabBar variants |
| `ui/shortcut_convention` | Open: port not yet completed |
| `ui/sidebar_divider` | Open: port not yet completed |
| `ui/slider` | Partial: native input/drag, snap, ticks; touch arbitration gap |
| `ui/smooth_rectangle` | Open: port not yet completed |
| `ui/status_item` | Open: port not yet completed |
| `ui/styled_label` | Open: port not yet completed |
| `ui/subsurface` | Open: map to stock GPUI/Rust API and validate consumers; not yet declared replaced |
| `ui/surrounding_text` | Open: port not yet completed |
| `ui/switch` | Ported native switch |
| `ui/test_driver` | Open: map to stock GPUI/Rust API and validate consumers; not yet declared replaced |
| `ui/test_input` | Open: map to stock GPUI/Rust API and validate consumers; not yet declared replaced |
| `ui/text_area` | Open: port not yet completed |
| `ui/text_configuration` | Open: port not yet completed |
| `ui/text_context` | Open: map to stock GPUI/Rust API and validate consumers; not yet declared replaced |
| `ui/text_field` | Partial: native single-line UI, IME adapter; context popup and hints not yet |
| `ui/text_layout` | Open: map to stock GPUI/Rust API and validate consumers; not yet declared replaced |
| `ui/text_lines` | Open: port not yet completed |
| `ui/theme` | Partial: palette/metrics and GPUI application state; desktop appearance integration not yet |
| `ui/thumbnail_cache` | Open: port not yet completed |
| `ui/toast` | Open: port not yet completed |
| `ui/toggle_control` | Ported; native GPUI input |
| `ui/toolkit_colors` | Ported, all 150 palette values match C++ |
| `ui/touch` | Open: map to stock GPUI/Rust API and validate consumers; not yet declared replaced |
| `ui/translation` | Open: port not yet completed |
| `ui/trusted_connection` | Open: compositor/renderer-specific compatibility requires verification |
| `ui/view` | Open: map to stock GPUI/Rust API and validate consumers; not yet declared replaced |
| `ui/view_underlay` | Open: compositor/renderer-specific compatibility requires verification |
| `ui/window` | Open: map to stock GPUI/Rust API and validate consumers; not yet declared replaced |
| `ui/window_backdrop_private` | Open: compositor/renderer-specific compatibility requires verification |
| `ui/window_controls` | Open: port not yet completed |
| `ui/window_header` | Open: port not yet completed |
| `ui/window_tab_bar` | Partial: document model and geometry only |
| `ui/zoomable_image_view` | Open: port not yet completed |

### gpu

| Upstream module | Status |
| --- | --- |
| `gpu/egl_context` | Open: map to stock GPUI/Rust API and validate consumers; not yet declared replaced |
| `gpu/gl_interface` | Open: map to stock GPUI/Rust API and validate consumers; not yet declared replaced |
| `gpu/program_cache` | Open: map to stock GPUI/Rust API and validate consumers; not yet declared replaced |

### wayland

| Upstream module | Status |
| --- | --- |
| `wayland/connection` | Open: map to stock GPUI/Rust API and validate consumers; not yet declared replaced |
| `wayland/data_device` | Open: map to stock GPUI/Rust API and validate consumers; not yet declared replaced |
| `wayland/keyboard` | Open: map to stock GPUI/Rust API and validate consumers; not yet declared replaced |
| `wayland/main_menu` | Open: compositor/renderer-specific compatibility requires verification |
| `wayland/primary_selection` | Open: map to stock GPUI/Rust API and validate consumers; not yet declared replaced |
| `wayland/selection` | Open: map to stock GPUI/Rust API and validate consumers; not yet declared replaced |
| `wayland/shell_surface` | Open: compositor/renderer-specific compatibility requires verification |
| `wayland/text_input` | Open: map to stock GPUI/Rust API and validate consumers; not yet declared replaced |
| `wayland/wayland_window` | Open: map to stock GPUI/Rust API and validate consumers; not yet declared replaced |
