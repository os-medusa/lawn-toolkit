# Wayland compositor compatibility

The optional Linux feature `wayland-extensions` uses the original Cutefish XML from commit `b7f50cfaec9c6a78c5591e34afbeadcead5c2765`. The seven XML files are kept verbatim, including their original notices. The six Cutefish interfaces are generated with wayland-scanner. The seventh XML describes an optional virtual keyboard and is preserved as a source artifact, not presented as a GPUI input API.

## What works and what does not

* **Surface blur, glass and window hints.** `SurfaceExtensions::attach(&window)` uses the surface and display handles from the *same actual host window*. It verifies the surface interface and its originating wl_display pointer before using either. It returns an error on other platforms. On a Wayland compositor without the specific advertised global, the relevant support method is false; no effect or imitation is drawn. The optional bridge needs **libwayland-client 1.23+** for the public surface/display identity check. A compositor providing these generated protocol versions is required for working live effects.
* The initial global-registry discovery takes a synchronous compositor roundtrip; do not repeat this per paint. The adapter borrows both handles, uses a guest queue on the existing connection, never takes ownership of wl_surface, never reassigns a GPUI role and sends no buffer commit. Drop destroys its private managers, not the host window/display. Do not cache borrowed native pointers or extend their lifetime. A compositor may apply a hint with the host's next normal commit. `flush` sends requests, not a receipt that the compositor accepted or visually rendered them.
* Rounded blur rectangles, blur shape or subsurface fill/shape, glass material and lighting/tint/rim are encoded as the old protocol expects; shape data uses native-endian 24.8 fixed point and the 4096-word limit. A blank/oversized shape unsets the shape. A positive rectangle rounding to zero pixels or a negative/non-finite radius is rejected rather than sending an invalid geometry request. These are compositor effects, not a replacement for a GPUI renderer.
* `ShellSurfaceState` preserves pending configure size/flags, serial replacement and single acknowledgement before commit, viewport/opaque updates and popup origin. **Do not use it to acknowledge the xdg role on GPUI-created windows**: GPUI already does this.
* `MainMenuMirror::for_xdg_toplevel` publishes the actual v1 menu tree when a native client owns its wl_surface and matching xdg_toplevel. Rows mirror hidden entries, separators, check/mixed states, shortcuts and submenus. Will-open refreshes before ready(serial); activation runs only the current live row's enabled action. The caller drives refresh after edits and dispatch_pending on its own event loop. It does not synthesize input or inject a serial into GPUI.
* `NormalToplevel::open` creates a known-normal GPUI window and issues a witness for that exact window. Its scoped main-menu API borrows the window and verifies identity; it cannot escape into an unbounded 'static task. GPUI does not expose its typed xdg_toplevel, the owning native connection/event queue or a stable native-lifetime ownership hook for arbitrary windows (its public window-closed callback runs **after** the window is unavailable). This port therefore does **not** claim a persistent transparent export of menus from ordinary GPUI widgets. If a menu must persist across unrelated GPUI callback borrows, additional upstream lifecycle integration is required.
* `StatusItem` ports the status role's configured width limits, height, screen rect, foreground, highlight and popup placement as state. A normal GPUI surface already has a role. Assigning the status role to it would disconnect the application; Lawn does not do that. A live GPUI menu-bar status item is unavailable without a role-aware surface creation hook.
* `TrustedConnection::from_fd` consumes only an already granted descriptor on a Wayland host, sets CLOEXEC, verifies required globals, binds shell/outputs at upstream version caps, and drives the connection on the application's Linux EventLoop. This is **protocol discovery/dispatch only**: GPUI 0.1.24 has no public renderer/window constructor for that supplied connection. No alternate display is opened on an ordinary application's behalf, no desktop-role grant is manufactured, and a protocol-only connection is not a functioning trusted desktop window.

For real per-surface background effects on a compatible compositor, make the native window transparent (GPUI's `WindowOptions::window_background`) and leave the relevant content partially transparent. An opaque panel conceals the effect even when the compositor applies it.

```rust,ignore
// Inside a callback holding the live GPUI Window, not inside a paint loop:
let surface = SurfaceExtensions::attach(window)?;
if surface.supports_blur() {
    surface.set_blur(RectF { x: 0., y: 0., width: 320., height: 240. }, 12.);
    surface.set_glass(Some(&GlassMaterial::default()));
    surface.flush()?;
}
```

## Standard protocols

The standard Wayland device and window APIs remain owned by GPUI's native
platform. See [wayland-native.md](wayland-native.md) for the corresponding
`Selection`, `PrimarySelection`, `DataDevice`, `Keyboard`, `TextInput` and
`WaylandWindow` adapters, source-verified restrictions, and the replacement
mapping for the old EGL/Skia rendering context.

## Validation

```sh
cargo test --locked --no-default-features --features wayland-extensions --lib
cargo test --locked --no-default-features --features wayland-extensions --test model_suite wayland_protocol_test::
cargo check --locked --features gpui-fast,wayland-extensions
```

The tests check generated interface/request signatures, rounding, path encodings/limits, configure serial rollover/ack, menu state/index mapping, status-item state and rejection/ownership on non-Wayland hosts. They do not exercise a running compatible compositor, a session-granted shell socket, or visible glass. No compositor binding restrictions were bypassed.

## Native main menu candidate

Stock GPUI Fast 0.1.24 still uses the scoped API above. The experimental
`native-main-menu` feature requires the proposed owner-bound Linux extension
hook from [the GPUI Fast topic branch](https://github.com/fakelog/gpui-fast/tree/feature/wayland-toplevel-extensions).
It must not be enabled against the unpatched crates.io Linux backend.

`ui::application::Application::set_main_menu_model` sets the common
Cutefish Menu model; `ui::window_menu::WindowMenu::new` inherits that menu
or accepts a window-specific override. `WindowMenu::set_main_menu(None)`
returns to the Application model. After mutations call `sync`; the
existing native Wayland source dispatches the protocol events even when
the window does not redraw. No second connection or timer is created.
If the global is absent, `is_native` is false and the same model remains
available to local menu rendering. The view/controller holds the model,
not the compositor resource; the exact native window owns the mirror.
The window controller can refresh an inherited menu if the application
replaces the default after its creation.

A queued command from the native menu should call
`WindowMenu::accept_activation(window)` before executing actions such as Copy;
the hook records the genuine compositor-issued serial once and only if
that surface is keyboard-focused. It does not fake a keyboard or mouse event.

The new isolated wire test checks manager attachment, role/tree publishing,
dynamic will_open/ready ordering, actual activated event, one-time serial,
and cleanup. The native hook has its own isolated guest queue/lifetime test.
Real Medusa compositor focus switch, menu click and closure still require
the live desktop smoke test.
