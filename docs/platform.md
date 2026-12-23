# Native application, window, clipboard and file drops

These modules use GPUI Fast 0.1.24's public application, window, popup,
clipboard and drag APIs. They do **not** open a second Wayland connection,
implement a renderer or impersonate a desktop shell.

## Launch and window lifecycle

See `examples/platform_window.rs` (`cargo run --features gallery --example
platform_window` on a graphical Linux session). It runs the real GPUI platform,
initializes Lawn, opens a file-drop window and remembers its normal size.
Embedding in a Rust host is also possible: install `Application` in the host's
GPUI app, then call `WindowSpec::show`. The returned task resolves to a typed
native window handle or the opening error. The application retains the exact
argument values, sets the initial desktop app ID, and can update its existing
Lawn toplevel IDs. Launch credentials can be handed in and taken exactly once
without changing the process environment after startup.

A new native window defaults to **640×480** logical pixels. Its retained GPUI
content fills the root. Normal and fixed-size windows, maximize/fullscreen,
native title/close, move/resize/minimize, window activation, state/bounds
events and opt-in native whole-window blur use the toolkit or the window passed
to it. The default toplevel close requests application quit, as in the source.
Install `on_close_requested` to change this (e.g. remove only that window).
No private Cutefish glass material is approximated. Opaque windows paint the
theme background; the host must draw any desired tint on transparent/blurred
windows. Native blur depends on the platform/compositor and is not inferred
from successfully requesting that appearance.

A `PopupPlacement` maps the original anchor rectangle, gravity, offsets and
flip/slide/resize flags directly to `WindowKind::AnchoredPopup`. A grabbing
popup must be opened during the initiating press; unsupported native hosts
return an error. GPUI alone does not dismiss on an outside click inside the
same application. It does not expose Cutefish trusted surfaces, custom status
roles, global key injection, per-region compositor blur, frame presentation
statistics, arbitrary above-dock levels or cross-client popup positioning.
Output enumeration returns native display IDs, logical and usable bounds, and
the primary flag. A window's scale is available from GPUI's `scale_factor()`;
GPUI's public display trait has no connector name or scale for every output.
The Linux GPUI backend retains its menu model in process and its dock-menu
setter is a no-op. Lawn returns `DockMenuUnsupported` for that request; no
shell-specific menu export protocol is implied.

### Input passthrough

`Window::set_input_transparent(w, true)` requests the original pointer/touch
passthrough on a live Wayland window; false restores its whole-window input
region. The same canonical native adapter is exposed as
`ui::platform_window::set_input_transparent` and (with Wayland extensions)
`wayland::wayland_window::set_input_transparent`. It calls GPUI's
`Window::set_input_region(Some(&[]))` / `set_input_region(None)`, respectively,
then requests a frame. GPUI's Wayland backend commits the region itself
immediately, rather than waiting for the next frame as the original did.
It does not change window opacity or keyboard focus. Other native backends
may ignore this Wayland-specific request. Tests verify the exact region
values and dispatch via GPUI TestApp, but not live compositor hit testing.

## Restore

`WindowRestore::new(path, id)` reuses real `base::Settings` and its original
INI keys `WindowSize/<id>` and `WindowMaximized/<id>`. If compatibility with
existing user preferences is wanted, `WindowSpec::restore_size(app_id, id)`
uses the source's config directory and strips its original `cutefish-` prefix.
The app ID is a filename, never a directory. Empty IDs and popups do not
persist. Positive saved dimensions are clamped to the declared bounds;
ordinary size is not overwritten while maximized or in full screen.
Non-resizable windows ignore a stored maximize flag. GPUI does not report an
interactive-resize start/end gesture: this port coalesces actual *size* changes
at the source's 300 ms delay, so programmatic resizes can also be saved. It
does not record position, changes on move alone, or fullscreen state.
GPUI supports native minimum size and fixed-size windows; an independent
native maximum on a resizable window is not exposed. The configured maximum
is still honored when loading preferences.

## Clipboard / drag and drop

* `MimeData` preserves arbitrary byte representations in insertion order.
  Text chooses the same five MIME formats in the original priority; URI lists
  use CRLF when written and ignore comments/blank lines when read.
* `Clipboard::request` asks the real GPUI clipboard/primary selection; returned
  text, image bytes and any native file paths are represented as MIME data.
  Clipboard and primary **text** writes are passed to GPUI. The public native
  write API cannot offer arbitrary formats such as
  `x-special/gnome-copied-files` or guarantee external URI-list export.
  Unsupported writes return an error **without changing the clipboard**.
  Clearing submits an empty GPUI item; it does not claim the backend revoked
  ownership. Native primary availability, ownership, the entire owner MIME
  list and external ownership-change notifications are not exposed. The
  backend owns permission/seat-serial requirements for actual transfers.
* `FileDropArea` accepts native `ExternalPaths`, filters local file URLs just
  before accepting delivery, preserves order and non-UTF-8 filename bytes in
  URL escapes, and emits `ContainsDragChanged` and `Dropped`. Children fill
  the area and can accept a drop themselves via GPUI's event dispatch. An
  all-rejected drop delivers no event with invented data. Native paths are
  already present on entry; there is no fake asynchronous transfer/read.
* `drag::file_payload` constructs the real GPUI outbound file payload for
  `external_drag_payload`. Original action-bit helpers are included for data
  compatibility, not represented as Wayland negotiation. GPUI exposes local
  file paths here, not arbitrary MIME offers, remote URLs, the selected
  copy/move/ask action, or Cutefish's window-towing protocol. A drop itself
  never copies, moves, opens or deletes the files.
