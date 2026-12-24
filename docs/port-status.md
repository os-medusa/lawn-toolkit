# Cutefish Toolkit migration inventory

Reference: [b7f50cfaec9c6a78c5591e34afbeadcead5c2765](https://github.com/cutefishos/cutefish-toolkit/tree/b7f50cfaec9c6a78c5591e34afbeadcead5c2765). This checklist covers every header in the pinned upstream `src/` tree, including private and platform-specific modules. “Ported” means the stated Rust surface exists and has been tested at the level documented; it does not assert Skia-identical visual output or complete OS compositor interoperability. A planned GPUI/Rust mapping remains open until a consumer and applicable behavior tests are verified. No placeholder is counted as completion.

Modules already covered by GPUI/Rust do not need a second implementation. Preserve source behavior, license notices and application-facing APIs where feasible; explicitly document any incompatible platform behavior. The project is not marked fully migrated while items remain open or partial.

### base

| Upstream module | Status |
| --- | --- |
| `base/application_bundle` | Ported/tested Info.plist, roles, handlers and application commands |
| `base/application_registry` | Ported/tested recursive scan, file watcher, caching and matching |
| `base/auto_reset` | Ported/tested: Rust data and ownership adaptation; see source notes |
| `base/byte_stream` | Ported/tested: Rust data and ownership adaptation; see source notes |
| `base/collator` | Ported/tested ICU4X sorting and sort keys (nine original cases) |
| `base/command_line` | Ported/tested: Rust data and ownership adaptation; see source notes |
| `base/dbus` | Partial: typed zbus connections, proxies, server, signals/properties, cancellation and in-process peers; actual external session/system bus not run |
| `base/dbus_types` | Ported typed containers, signatures, FD ownership and actual zvariant roundtrip |
| `base/desktop_entry` | Ported/tested parser, XDG filtering, Exec and locale/settings selection |
| `base/elapsed_timer` | Ported/tested: Rust data and ownership adaptation; see source notes |
| `base/event_loop` | Ported/tested Linux epoll/eventfd dispatch and cross-thread posts |
| `base/file` | Ported/tested Linux files, atomic write, permissions and links |
| `base/file_watcher` | Ported/tested inotify and atomic replacement detection |
| `base/geometry` | Ported/tested: Rust data and ownership adaptation; see source notes |
| `base/hash` | Ported/tested: Rust data and ownership adaptation; see source notes |
| `base/i18n` | Ported/tested GNU gettext catalogs, formatting and application-local live language switch |
| `base/json` | Ported/tested ordered JSON with limits and original formatting |
| `base/local_socket` | Partial: tested Unix socketpair and I/O; named listener bind is host-only test |
| `base/locale` | Ported portable locale handling; optional native ICU4C verified against 209 reference outputs |
| `base/logging` | Ported/tested original levels and worker behavior |
| `base/lru_cache` | Ported/tested: Rust data and ownership adaptation; see source notes |
| `base/mime_apps` | Ported/tested list/alias/handler semantics and native D-Bus launch reply/fallback using actual in-process peer; external session activation unverified |
| `base/mime_database` | Ported/tested aliases and parent relationships, filename and content detection with directory-local glob-deleteall/precedence; see original Framework MIME fixtures below |
| `base/paths` | Ported/tested Unix/XDG paths |
| `base/process` | Ported/tested actual Unix child process I/O, lifecycle and termination |
| `base/property_list` | Ported/tested XML and binary plist with bounds |
| `base/region` | Ported/tested: Rust data and ownership adaptation; see source notes |
| `base/session_language` | Ported/tested locale environment, live gettext refresh, child environment and native D-Bus language watcher; external session bus not verified |
| `base/settings` | Ported/tested QSettings-compatible persistence with exact reference bytes |
| `base/signal` | Ported/tested: Rust data and ownership adaptation; see source notes |
| `base/strings` | Ported/tested: Rust data and ownership adaptation; see source notes |
| `base/thread_pool` | Ported/tested worker completion and callback dispatch |
| `base/timer` | Ported/tested Linux timerfd behavior |
| `base/transform` | Ported/tested: Rust data and ownership adaptation; see source notes |
| `base/url` | Ported/tested: Rust data and ownership adaptation; see source notes |
| `base/uuid` | Ported/tested: Rust data and ownership adaptation; see source notes |
| `base/weak_ptr` | Ported/tested: Rust data and ownership adaptation; see source notes |

### ui

| Upstream module | Status |
| --- | --- |
| `ui/about_dialog` | Ported native content, sizing, link and close controls |
| `ui/animated_image` | Partial: original GIF/WebP frame budget, damaged-tail retention and APNG still behavior with native GPUI frame clock; sampling differences documented |
| `ui/animation` | Ported/tested original easing and GPUI native frame progression |
| `ui/appearance` | Partial: original read-only service GetAll/signal mapping and GPUI theme update; in-process D-Bus peer tested, live Cutefish service not tested |
| `ui/application` | Partial: native GPUI Application/App, window lifetime/screens/work area/menu state; Linux dock menu unsupported |
| `ui/bitmap` | Ported/tested CPU pixels, stride, COW and alpha |
| `ui/bitmap_painter` | Partial: existing tiny-skia CPU bitmap drawing/path/clip/blend; not GPUI window backdrop |
| `ui/bitmap_private` | Ported/tested borrowed bitmap view |
| `ui/blurred_copy` | Partial: original bounds/padding geometry, no GPUI backdrop sample API |
| `ui/bubble_shape` | Ported/tested original arrow bounds and all FishUI grids; compositor mask still separate |
| `ui/button` | Ported native view and event model; stock rounded corners |
| `ui/canvas_2d` | Partial: native retained commands, alpha/clip/transform, gradients, bitmap/texture and GPUI frame policy; unsupported effects explicit |
| `ui/cell_layout` | Ported/tested row, column, grid geometry and GPUI layout |
| `ui/check_box` | Ported checkbox, radio, group |
| `ui/clipboard` | Partial: native clipboard and PRIMARY text; custom MIME/file-cut not exposed by stock Wayland backend |
| `ui/color_id` | Ported |
| `ui/color_mixer` | Ported |
| `ui/color_profile` | Partial: native moxcms profile transform, tested Display-P3/SDR; HDR and unsupported formats documented |
| `ui/color_provider` | Ported |
| `ui/combo_box` | Ported native editable/non-editable select and completion; native popup limitations apply |
| `ui/dated_icon` | Ported/tested original date/weekday rendering and native GPUI asset, using existing SVG/font libraries |
| `ui/dialog_window` | Ported native dialogs, button actions and layouts; system compositor blur not directly verified |
| `ui/drag` | Partial: native GPUI external file paths and ordered MIME model; custom wire MIME not exposed |
| `ui/drop_down_popup` | Ported native anchored popup/dismissal and original two-sided gap; compositor glass not ported |
| `ui/editable_text` | Ported/tested original valid-UTF8 editing model and public selection endpoints; ICU segmentation may differ from SkUnicode |
| `ui/embedded_files` | Ported/tested byte-exact 41 SVG and 4 SkSL assets; SkSL data not executed by GPUI |
| `ui/embedded_gpu` | Partial: native external GPU surface and frame host model; no GLES-current-context or DMA-BUF producer/fence replacement; see native capability audit |
| `ui/embedded_gpu_private` | Partial: Rust native embedded state instead of Skia private structures; producer-specific fences unavailable |
| `ui/embedded_host` | Partial: original host request model and native Application embedded mode; actual host compositor not verified |
| `ui/embedded_platform_window` | Partial: native host model and GPUI platform integration; not a second native graphics backend |
| `ui/embedded_window` | Partial: original window/frame model + available GPUI embedded APIs; external host/device visual test pending |
| `ui/event` | Ported/tested native GPUI pointer/key/scroll data and device semantics |
| `ui/fast_blur` | Partial: original blur weights/padding math; no native GPUI pixel/backdrop filter implementation |
| `ui/fast_blur_effect` | Partial: original effect parameters/model, no new shader |
| `ui/file_chooser` | Partial: native GPUI prompts and real portal Request/Close, selected filter and choices tested using D-Bus peer; actual desktop portal not verified |
| `ui/file_drop_area` | Ported/tested native GPUI external file drop routing and filters |
| `ui/font_fallback` | Ported/tested native font-family/charset fallback and cache; GPUI shapes actual glyphs |
| `ui/font_file` | Ported/tested native Linux Fontconfig installed font metadata, styles and original font metrics fixtures |
| `ui/frame_client` | Partial: native GPUI frame scheduling and simulated native frame delivery tested; real compositor not verified |
| `ui/frame_submission` | Partial: original frame and damage model; native attachment where available; host GLES fence unavailable |
| `ui/frame_submission_private` | Partial: native retained submission model, no custom GPU framebuffer |
| `ui/geometry` | Ported (logical/device geometry and ARGB/HSV) |
| `ui/geometry_conversions` | Ported/tested conversions to native GPUI coordinates |
| `ui/gif_decoder` | Ported/tested frame composition using existing codec |
| `ui/glyph_run` | Partial: native GPUI shaped glyph geometry, stock outline stretch/rotation via paint_transformed and actual WGPU ink tests; transformed color emoji/other private raster behavior unavailable |
| `ui/header_backdrop` | Partial: original region/fade/cache/tint model tested; GPUI lacks native backdrop sampler, explicit unsupported result |
| `ui/header_button` | Ported native view; original glyph and interaction tested |
| `ui/header_button_group` | Ported native group and geometry |
| `ui/icon` | Partial: bundled and registered glyphs, freedesktop lookup, color recipe and provider supersampling; original Skia sampling not replicated |
| `ui/icon_image` | Partial: native provider cache, fill layout and device sprite placement verified at 1×/2×; exact Skia fractional placement unavailable |
| `ui/icon_loader` | Ported/tested theme lookup, GTK cache validation, size/plate/tint, native asset preload and fallback; unsupported codec differences documented |
| `ui/image` | Ported/tested ARGB image and PNG roundtrip; stock codecs |
| `ui/image_decoder` | Partial: original partial-file and image-rs plus optional native HEIF/AVIF/JPEG XL/WBMP; profile and malformed-file differences documented |
| `ui/image_formats` | Partial: native codecs plus optional native HEIF/AVIF/JPEG XL/WBMP and PNM/TGA/XBM/ICNS helpers; exact raster differences documented |
| `ui/image_info` | Partial: native bounded JPEG/SVGZ plus optional libheif/libjxl header metadata; remaining codec differences documented |
| `ui/image_view` | Ported native file asset, status, DPR, four fill modes and LRU replacement; supported codec differences documented |
| `ui/keys` | Ported/tested GPUI key conversions |
| `ui/label` | Partial: native styled text, wrapped/aligned visible-link hit testing, baseline, geometry and elision; exact Skia raster ink unavailable |
| `ui/layer` | Partial: native GPUI cached entity/layers; custom backdrop sampling not exposed |
| `ui/layout` | Ported/tested original box/grid measurements with native element layout |
| `ui/line_break_unicode` | Ported/tested original Unicode line-break semantics via shared line-break implementation |
| `ui/line_breaks` | Ported/tested original UTF-16 pair table against 14 fixtures |
| `ui/list_view` | Ported native virtualization and tested entity reuse |
| `ui/masked_layer` | Partial: native supported path/crop/mask geometry; exact Skia masks unavailable |
| `ui/menu` | Partial: native arrow path, positioning, touch hold-slide-release, edge auto-scroll and selection tested; actual compositor glass unverified |
| `ui/multi_effect_blur` | Partial: original pyramid geometry, no native pixel effect |
| `ui/navigation_buttons` | Ported original visibility/ordering and native input |
| `ui/outer_shadow_private` | Partial: native outer-only rectangular shadow through disjoint GPUI masks; rounded inverse unsupported |
| `ui/painter` | Partial: native path/quad/image/gradient/shadow/clip and transforms; unavailable backdrop read/advanced blend documented |
| `ui/path` | Partial: original path geometry/native GPUI PathBuilder; Skia boolean PathOps not emulated |
| `ui/path_private` | Partial: editable kurbo verb round-trip, native transformed paths and original rounded-path recognition; opaque GPUI tessellation cannot reverse to editable verbs |
| `ui/platform_window` | Partial: native GPUI window/display handles, state, bounds and original click-through input transparency |
| `ui/popup_glass` | Partial: original GlassMaterial semantics; no separate material handle for deferred GPUI popup |
| `ui/progress_bar` | Ported/tested determinate/indeterminate progress and original BusyIndicator through native SVG rotation and frame clock |
| `ui/raster_image` | Ported/tested native shared RenderImage texture and sizes |
| `ui/round_image_button` | Ported native icon/image button and pointer behavior |
| `ui/rounded_path` | Ported/tested original curve geometry with native GPUI path |
| `ui/rounded_shape` | Partial: original geometry and native quad/path; no exact optical inset raster parity |
| `ui/row_combo_box` | Ported native selection and row interaction; popup limitations apply |
| `ui/scroll_bar` | Ported overlay thumb geometry and interaction |
| `ui/scroll_view` | Ported native ScrollHandle, original kinetics, elastic overshoot, paging, hitboxes; touchscreen momentum differences documented |
| `ui/scroller` | Ported/tested original flick, spring, resampling, paging and native wheel/touchpad routing; touchscreen momentum differences documented |
| `ui/search_field` | Ported/tested original SearchField API, actual native pill layout and mouse/touch clear; inherited TextField limits apply |
| `ui/segmented_control` | Ported segmented and TabBar variants |
| `ui/shortcut_convention` | Ported pure model and optional D-Bus watcher; external keyboard service not yet tested |
| `ui/sidebar_divider` | Ported native drag and layout |
| `ui/slider` | Partial: native input/drag, snap, ticks; touch arbitration gap |
| `ui/smooth_rectangle` | Ported/tested original curvature geometry |
| `ui/status_item` | Partial: original protocol and data model, native assigned surface role not available through GPUI |
| `ui/styled_label` | Ported/tested native styled label with foreground geometry preserved despite shadow |
| `ui/subsurface` | Partial: stock GPUI native/external GPU surfaces; below-base and role semantics explicitly unavailable |
| `ui/surrounding_text` | Ported/tested bounded text and UTF-8/UTF-16 boundaries |
| `ui/switch` | Ported native switch |
| `ui/test_driver` | Partial: native entity test helper API; unsupported external compositor introspection documented |
| `ui/test_input` | Partial: GPUI TestApp native input helpers; raw evdev/compositor injection unavailable |
| `ui/text_area` | Partial: native multiline, original editing menu, internal and nearest native ancestor ScrollView selection auto-scroll tested; exact Wayland hint differences documented |
| `ui/text_configuration` | Ported native configuration/locale rules |
| `ui/text_context` | Partial: native text, Fontconfig, original vertical table/hint rules and tight native glyph bitmap; original Skia raster not identical |
| `ui/text_field` | Partial: native single-line UI, original editing menu and actions, hold-selection, IME privacy and hints; exact Wayland configuration remaining |
| `ui/text_layout` | Partial: GPUI native paragraph, styles, line positions, cursor geometry; no exact Skia glyph pixels |
| `ui/text_lines` | Partial: line geometry using native GPUI shaping; no Skia-identical rendering |
| `ui/theme` | Partial: palette/metrics and GPUI application state, optional original D-Bus AppearanceWatcher; external desktop service not verified |
| `ui/thumbnail_cache` | Ported/tested native ImageView integration and Freedesktop PNG cache including HiDPI, cache-only metadata validation and external generator callback/result publication |
| `ui/toast` | Ported native stack/timing/one-shot actions |
| `ui/toggle_control` | Ported; native GPUI input |
| `ui/toolkit_colors` | Ported, all 150 palette values match C++ |
| `ui/touch` | Partial: native tap/long-press/pinch semantics; low-level device synthesis unavailable |
| `ui/translation` | Ported gettext native binding; original 23 catalogs |
| `ui/trusted_connection` | Partial: original granted session fd and output-only safety; native custom surface role remains open |
| `ui/view` | Partial: native child entities, hitboxes, focus, input and stock EntityInputHandler route; original subtree raster capture not emulated |
| `ui/view_underlay` | Partial: native scoped geometry/clipping; compositor effects not replicated |
| `ui/window` | Partial: native GPUI toplevel, options, restore, popup/grab, input transparency and callbacks; compositor-specific roles/backdrop open |
| `ui/window_backdrop_private` | Partial: exact standard/custom blur parameters sent through optional protocol adapter, not a custom pixel renderer |
| `ui/window_controls` | Partial: native GPUI window requests plus original CPU bitmap export, edge equations and formats tested; live optical rim and compositor effects remain limited |
| `ui/window_header` | Partial: native layout/interaction; compositor-specific behavior unverified |
| `ui/window_tab_bar` | Partial: native strip, reorder, close, rename, overflow and drag feedback tested; cross-window document transfer needs application/compositor adapter |
| `ui/zoomable_image_view` | Ported native zoom/pan/detail behavior; Skia-specific rendering not reproduced |

### gpu

| Upstream module | Status |
| --- | --- |
| `gpu/egl_context` | Partial: replaced native window/device lifetime with GPUI WGPU; foreign GLES current-context contract unavailable (wayland-native.md) |
| `gpu/gl_interface` | Partial: GPUI native renderer replaces public GL calls; GLES extension and state ownership not exposed |
| `gpu/program_cache` | Partial: GPUI owns its WGPU pipeline; no public GL program-binary cache equivalent |

### wayland

| Upstream module | Status |
| --- | --- |
| `wayland/connection` | Partial: existing GPUI borrowed display/surface and guest event queue; no duplicate display connection |
| `wayland/data_device` | Partial: real GPUI file-drop data and drag routing tested; raw MIME/action/serial negotiation unavailable |
| `wayland/keyboard` | Ported/tested GPUI key, repeat, release, and modifier events; raw compositor/evdev serials not exposed |
| `wayland/main_menu` | Partial: original mirror/protocol model and row actions; GPUI xdg_toplevel/native lifetime restrictions documented |
| `wayland/primary_selection` | Partial: real native GPUI primary text route and alias model; no explicit wire unown or arbitrary offers |
| `wayland/selection` | Partial: GPUI native text clipboard/fresh reads and alias model; arbitrary wire MIME not exposed |
| `wayland/shell_surface` | Partial: exact configure/ack, placement and hints semantics; no GPUI role reassignment |
| `wayland/text_input` | Partial: actual GPUI focused IME, surrounding-text privacy and representable hints; Wayland purpose/serial/hints limitations documented |
| `wayland/wayland_window` | Partial: native GPUI window/state/role and click-through input adapters tested; special assigned Wayland roles unavailable |


### Shared foundation regression checks for Lawn Framework

The original Cutefish Framework MIME fixtures (revision
`9c61873bfd63350b4d37955f367f7a102866e289`) now live in
`tests/base_mime_reference_test.rs`: 22 filename/content cases and 11
user-overlay cases. The host check uses a real shared-mime-info database
and a temporary overlay compiled by `update-mime-database`; run it explicitly:

```sh
cargo test --locked --no-default-features --test model_suite \
  original_mime_fixtures_with_real_shared_mime_info -- --ignored --nocapture
```

Host MIME data can differ between distributions; stable synthetic precedence
and deleteall fixtures are included in the ordinary test suite. This is not
a change to the Framework's pinned dependency, nor proof of every
shared-mime-info cache format or locale behavior.

For thumbnailing see [cache-only and generator APIs](thumbnails.md). Native
and external consumers use the same URI, flavor, metadata and failure keys;
tests cover existing hits, skipped vs completed failures, source changes
during generation, bundle directories, and unwritable cache. Actual
external renderer execution remains the caller's responsibility.
