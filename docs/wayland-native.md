# Standard Wayland devices and GPU lifecycle

The implementations under `wayland` are optional Linux compatibility adapters
(`gpui-fast,wayland-extensions`) to the same GPUI Fast 0.1.24 instance used by
the ordinary toolkit, not extra Wayland seat or surface objects. They retain
the names of the original interfaces pinned at
`b7f50cfaec9c6a78c5591e34afbeadcead5c2765`. Existing application/widget
interfaces under `ui` work without enabling the optional protocols.

## Seat devices

| Original file | Implemented GPUI path and boundary |
| --- | --- |
| `selection.h` | `Selection` delegates reads and writes to `ui::clipboard::Clipboard`; the stored value is only a mode, never a clipboard payload. `request(type)` uses GPUI's decoded native representations and returns none when unsupported. The original five text aliases may request the same decoded UTF-8 text; this is not a report of the wire offer table. GPUI owns data transfer. The toolkit does not recreate raw nonblocking pipe transport or its exact 512 MiB limit. |
| `primary_selection.h` | `PrimarySelection` uses GPUI's primary selection. It is separate from the normal clipboard. GPUI's Wayland writer requires the advertised primary manager, a focused window and a valid selection serial. Its void write API does not confirm ownership, expose cancellation, or expose absence of the global. |
| `data_device.h` | `DataDevice` retains the clipboard convenience functions. `file_drag` couples a native stateful element's `on_drag(FileDragPaths)` with `external_drag_payload`; the same absolute paths and directory flags are used for local typed drops. GPUI moves the operation to the native platform when it leaves the window. `ui::file_drop_area` handles native incoming local paths; no file operations are implied. |
| `keyboard.h` | `Keyboard` uses GPUI's key-down/up events and repeat flag, modifiers and application-active window. `ui::keys` translates names to the original keysyms. GPUI handles XKB keymap, compose and repeat; no second seat keyboard/repeat timer is installed. Raw evdev keycode is unexposed (0), and neither the compositor's original keymap text nor press serial is public. |
| `text_input.h` | `TextInput::bind` calls `Window::handle_input` with the native `ElementInputHandler` during paint. GPUI accepts only the focused editor, uses its UTF-16 range methods and manages focus changes. Real text field/area implementations already use these same APIs. Notify native services after app-driven edits/selections. |

### Observable restrictions verified in the dependency

* Wayland clipboard writers in GPUI Fast's Linux backend advertise only
  `text/plain;charset=utf-8`, `UTF8_STRING`, `text/plain` and a private
  same-client identifier. They accept only the first two text types from
  other clients, unlike the original five-type selection. They do not
  allow replacing the complete advertised type list. Arbitrary raw formats
  cannot be written through the toolkit, and distinct values for separate
  text aliases are rejected. Empty data submits an empty native item; native
  Wayland `set_selection(None)` is not public, so clear is not a guarantee
  that the compositor removed the source. The original `ownsData`, complete
  `mimeTypes`, offer lifetime, cancellation and owner-change notifications
  are not exposed. Native writes require an eligible input serial and may
  be ignored without it. A returned success means validation/submission.
* GPUI's Linux Wayland clipboard read can synchronously receive a native
  representation internally. A returned GPUI Task is not a guarantee that
  the dependency's wire read is nonblocking.
* GPUI Fast Linux actually implements external file drag:
  `start_external_drag` advertises `text/uri-list` with Copy|Move and uses
  its own latest mouse-press serial. GPUI's public element resolver accepts
  only `ExternalDragPayload::Files`; no arbitrary drag MIME, drag icon,
  explicit selected/allowed action, local source pointer, attached
  `xdg_toplevel_drag_v1`, or end-source wire completion is exported.
  `has_active_drag` denotes GPUI's active drag, including incoming drags.
  The numeric action helpers are preserved for callers, not wired to GPUI's
  private negotiation.
* GPUI's Linux text-input-v3 `enable_ime` uses
  `ContentHint::None` / `ContentPurpose::Normal` and tracks the native
  editor's cursor area. Public `TextInputConfiguration` does not expose
  all of the old purposes/hints, and Linux does not consume that full
  configuration. It also does not expose direct Wayland surrounding-text
  state changes, their change cause or batched done serial. The original
  4000-byte clipping utility remains available separately to clients of the
  actual protocol, rather than clipping GPUI's UTF-16 editor ranges.
  `TextInputState` / `TextInputEvent` are shared data types only, not a
  second IME event stream; do not synthesize input in order to emulate
  a missing protocol or focus event.

## Wayland window

`wayland_window::WaylandWindow` is a compatibility name for the actual
GPUI `Window`. The toolkit's `WindowSpec` and retained view `Window` are
reexported. No new ownership or renderer is introduced. Ordinary operations
use the native window's `set_window_title`, `set_app_id`, `resize`,
`viewport_size`, `scale_factor`, `window_bounds`, `display`,
`activate_window`, `minimize_window`, `zoom_window`, `toggle_fullscreen`,
`start_window_move`, `set_background_appearance` and native focus/events.
Creation with a minimum/fixed size and grabbing anchored popup is handled by
`WindowSpec`, `PopupPlacement` and GPUI's creation options. Actual visual
refresh uses GPUI paint/refresh and `on_next_frame`, not an explicit buffer
swap. Native position/scale/state observations are limited to what GPUI
exports. See [platform.md](platform.md) and [wayland-extensions.md](wayland-extensions.md)
for restore, popup creation and compositor hint/effect adapters.

The original pointer/touch passthrough request is available through the
reexported `set_input_transparent(window, bool)`: true assigns an empty
native input region and false restores the default. GPUI commits the
Wayland surface request itself. This is not an opacity or keyboard-focus
setting; see [platform.md](platform.md).

The original window lifecycle also exposes explicit activation tokens,
foreign-window handle export/parenting, arbitrary resize hints, cursor
bitmap, Wayland popup resize/reposition, compositor status/desktop roles,
exact presentation timestamps/discard notices, damage history, buffer-age
query, Skia surfaces and before/after-commit subsurface callbacks. There is
no equivalent public ordinary-GPUI API for these exact contracts; native
window creation and attached composition surfaces must not be confused with
a new xdg/status role. Some compositor-specific hints can be sent by the
separate borrowed `SurfaceExtensions` bridge where the compositor supports
them. A GPUI role is never reassigned.

## `gpu/egl_context`, `gpu/gl_interface`, `gpu/program_cache`

The original GLES driver + Skia context and persistent linked-GL-program
cache are renderer implementation, not toolkit widget logic. The required
replacement is GPUI Fast's existing native renderer, not a Rust GL port.

* GPUI Fast WGPU 0.1.24 shares its context slot among a Linux platform's
  windows and replaces its context after device loss. The GPUI Fast WGPU
  crate exports `wgpu_context() -> Option<WgpuContext>` (once a native
  renderer exists) for applications that already render their own WGPU
  content. This is optional external-producer integration, not a way to
  take over GPUI drawing: normal Lawn views use public GPUI paint operations.
  The context can be absent before first window, during loss/recovery and
  on non-WGPU platforms. Old textures must be recreated after a device
  replacement. The platform calls its own context release during teardown;
  Lawn must not release the shared slot with live windows. For image/bitmap
  updates the toolkit already uses GPUI's native dynamic textures where
  supported and ordinary images otherwise: see [RetainedBitmap](retained-bitmap.md),
  which calls `Window::{create,update,paint}_dynamic_texture`. Its tests in
  `gpui_retained_bitmap_test.rs` verify lazy creation, dirty-rectangle upload,
  rejected-upload fallback/retry and release with a recording texture backend;
  that test is not a hardware GPU or compositor test.
* There is no equivalent public EGL display/config, native GLES Skia
  context, swap-damage routine or buffer-age/stencil-bits API. Creating
  an EGL context or trying to submit a GPUI window's buffers from it would
  create a competing renderer. The original GL extension filtering in
  `makeGLInterface` / `removeInPlaceDestinationReads` is Skia-specific;
  it cannot be applied to GPUI's WGPU renderer, and an empty stub would
  falsely claim to preserve destination reads.
* No public GPUI pipeline-cache hook is present in this pinned renderer.
  Its WGPU render-pipeline descriptor supplies `cache: None`; any caching
  by a driver is the driver's own behavior. The old binary cache entries
  are GL implementation-specific and cannot be reused as WGPU pipelines.
  Lawn neither writes fake cache binaries nor deletes existing driver
  directories in an attempt to emulate the Skia cache.

These three source files are therefore **native backend substitution with
explicit unported GL contracts**, not separate implemented Rust EGL/GL
modules. No new driver, shaders or renderer are added.

## Validation

```sh
cargo test --locked --features gpui-test-support,wayland-extensions \
  --test gpui_suite gpui_wayland_native_test::
```

TestApp tests exercise the native GPUI public adapters using GPUI's test
platform: independent clipboard modes, updated platform contents rather
than local cached values, text aliases and unsupported MIME, local
file-drag gesture/drop, keyboard repeat/release and focused text input.
They do not exercise actual compositor ownership, external cross-client
data transfers, input-method process, WGPU rendering or native status-role
creation.
