# Native Wayland blur and glass

**GPUI Fast 0.1.24 already requests real compositor backdrop blur on
Wayland.** Lawn does not need a blur shader or a second rendering
engine to make a translucent application window, popup, dock or panel
on a compatible compositor. The compositor controls the native blur
algorithm and availability.

## What the pinned backend actually requests

This is based on the installed **gpui-fast-linux 0.1.24** implementation,
not the appearance enum alone. Its Wayland backend binds both
`ext_background_effect_manager_v1` and
`org_kde_kwin_blur_manager` at version 1
(`src/linux/wayland/client.rs`, `Globals::new`).

The following is the exact priority in
`src/linux/wayland/window.rs`, `update_window`:

| Advertised global | Effect requested for `WindowBackgroundAppearance::Blurred` |
| --- | --- |
| `ext_background_effect_manager_v1` v1 | Creates one `ext_background_effect_surface_v1` for the window's existing `wl_surface`. Builds a `wl_region` from its surface-local content rectangle and requests `set_blur_region(Some(region))`. This excludes the client-decoration inset on untiled edges and respects `Window::set_client_corner_radii`. Radii are clamped and represented by integer scanline rectangles. Resize, decoration, tiling/inset/radius and appearance updates recompute the request. The temporary region is destroyed immediately; the protocol copies it and applies it on the next surface commit. |
| Only `org_kde_kwin_blur_manager` v1 | Calls `create(surface)` and `commit()` on the legacy blur object. The backend does **not** call its `set_region`, so there is no promise of a separate region mask or rounded blur shape in this fallback. |
| Neither | No native blur requests. A non-opaque window still has transparency, but it does not gain synthetic blur. |

Setting the appearance back to `Transparent` or `Opaque` destroys
the modern surface-effect object, or unsets/releases the legacy
one. GPUI also changes the render surface transparency and updates its
opaque-region declaration. Its normal presentation loop commits the
window; application code does not need or own a second surface commit.

The modern protocol's `capabilities` event carries a blur bit (1), and
that capability can change. The pinned GPUI backend binds the manager,
then **ignores its events** (`delegate_noop!` in the Wayland client).
It chooses the modern protocol whenever the manager exists, even if
the blur bit is absent. It does not fall back to the KDE protocol on
capability loss. There is no public GPUI return value/query confirming
the compositor actually drew blur. Compositor policy, effect settings
and alpha of client content are therefore still decisive.

Source/protocol references for reviewing the pinned behavior:

- GPUI Fast 0.1.24: `src/window.rs`, `src/platform.rs` (appearance,
  ordinary public window API, layer-shell kind).
- GPUI Fast Linux 0.1.24: `src/linux/wayland/client.rs`
  (globals, capability dispatch) and `window.rs` (`update_window`,
  `add_rounded_rect`, `inset_by_tiling`, `set_background_appearance`,
  `WaylandSurfaceState::new`).
- wayland-protocols 0.32.13:
  `protocols/staging/ext-background-effect/ext-background-effect-v1.xml`.
- wayland-protocols-plasma 0.3.12:
  `plasma-wayland-protocols/src/protocols/blur.xml`.

## Use native blur in a normal application or popup

No optional Cutefish protocol is necessary for the standard API.
At window creation set the GPUI option:

```rust,ignore
WindowOptions {
    window_background: WindowBackgroundAppearance::Blurred,
    ..Default::default()
}
```

Or, in a Lawn application using the standard toolkit window:

```rust,ignore
let spec = lawn_toolkit::ui::window::WindowSpec {
    appearance: gpui::WindowBackgroundAppearance::Blurred,
    ..Default::default()
};
// Use the normal spec.show(...) or spec.show_popup(...) operation.
```

For an existing live GPUI window:
`window.set_background_appearance(WindowBackgroundAppearance::Blurred)`.
Paint the background with actual alpha, e.g. `rgba(0x242830bd)`;
an opaque background hides the effect. Lawn's `WindowSpec` leaves its
root transparent for non-opaque window appearances.

The existing gallery exercises the stock window API and the
`TranslucentWindowBackground` theme color:

```sh
cargo run --features gallery --example gallery -- --blurred
```

Its headless capture variant can verify the rendered UI/color, not
background blur: a headless scene has no compositor/desktop underneath.
The live Wayland backend, announced globals and compositor configuration
are necessary for verifying the visible effect.

## Native desktop shell panel or dock

There is an additional stock API specifically for desktop-shell surfaces:
`WindowKind::LayerShell(LayerShellOptions)`. In the same 0.1.24 Wayland
backend this creates a real `zwlr_layer_surface_v1`, **instead** of an xdg
toplevel, during window creation. It binds layer-shell versions 1–5 and
returns `LayerShellNotSupportedError` if the manager is unavailable.
The same native background-effect object is attached to the resulting
surface; the ordinary blur updater does not switch its role.

The included [native_blur_panel.rs](../examples/native_blur_panel.rs)
is a minimal 44-logical-pixel top panel. It uses only native GPUI and its
platform crate, with explicit top/left/right anchors, compositor-sized
width (zero width request), top layer, matching exclusive zone and no
keyboard focus. It reserves space from other windows while running,
subject to compositor policy; it is not a fake normal-window overlay.
The alpha tint deliberately reveals the native effect. Exit with Ctrl+C
in the launching terminal.

Register the example next to the gallery in the toolkit's Cargo manifest:

```toml
[[example]]
name = "native_blur_panel"
required-features = ["gallery"]
```

Then run:

```sh
cargo run --features gallery --example native_blur_panel
```

The existing `gallery` feature activates the Wayland native platform
crate, whose Wayland feature in turn activates `gpui/wayland`, making
`WindowKind::LayerShell` available. This sample therefore requires both
a real Wayland session with layer-shell and one of the blur extensions
above. If only layer-shell is present the panel can open but is merely
translucent. If layer-shell is absent the example reports the native
creation error; it does not create another role as a substitute.

This is a viable native building block for Lawn panels, docks and
overlays. It is not Cutefish's proprietary desktop/status-item role,
trusted connection, global menu integration or compositor-specific
activation/status-message contract. Those are distinct interfaces.

## What “per-region blur” means

These are three different effects:

1. **Only part of a normal application looks blurred.** The stock
   approach is to request blur on the window, paint ordinary regions
   opaque, and keep the sidebar or titlebar region translucent. Only
   translucent pixels reveal the desktop backdrop. This is a visual
   mask, not a smaller compositor request. A real separate layer-shell
   panel or native anchored popup has its own surface bounds, so it
   receives its own native blur region instead of the whole application's.
   Public `set_client_inset` / `set_client_corner_radii` control the
   decoration/content outline, not arbitrary widget regions.
2. **Specify an arbitrary compositor blur rectangle/path on one
   existing surface.** The standard ext-background-effect Wayland
   protocol does support arbitrary surface-local `wl_region` masks,
   but GPUI **does not expose a public arbitrary-region setter** for its
   native object. It owns that object's lifecycle and overwrites the
   region when the window updates. Creating an additional
   `ext_background_effect_surface_v1` for the same window when
   GPUI's object already exists raises
   `background_effect_exists` (a fatal protocol error). Do not attach a
   second object, alter GPUI's private event queue or duplicate the
   renderer to imitate this API.
3. **Blur other content already painted behind a widget inside the
   same GPUI surface.** Compositor backdrop blur samples what is behind
   the surface before blending its buffer; it does not sample siblings
   already painted into that same buffer. GPUI's stock window blur,
   layer-shell, and ordinary rounded clips/shadows do not supply the old
   Cutefish HeaderBackdrop/BlurredCopy/Skia backdrop sampler. A visually
   masked translucent sidebar must not be claimed to blur the file list
   from the same native surface.

## Optional Cutefish compositor extension

On a compositor that implements the pinned
`cutefish_surface_blur_v1` protocol, Lawn's existing optional
`SurfaceExtensions` bridge provides the original **actual region**
request. This is not the stock GPUI blur API, nor a new renderer.
It attaches to the borrowed raw handles of the **same** GPUI host
surface/display, validates their identity and uses a guest queue on that
connection. It needs the `wayland-extensions` feature and libwayland-client
1.23+ identity check. The server must offer this specific Cutefish global;
having the standard ext-background-effect or legacy KDE blur manager
alone does not make `supports_blur()` true.

Use `Transparent` as the native window appearance with this custom
extension, so the native whole-window blur and custom region are not
both requested. In a UI callback holding the live GPUI window, send
the original protocol hint, release the scoped borrow, then let GPUI
redraw/commit normally:

```rust,ignore
use lawn_toolkit::{ui::geometry::RectF, wayland::surface_extensions::SurfaceExtensions};
use gpui::WindowBackgroundAppearance;

fn request_panel_blur(window: &mut gpui::Window)
    -> Result<bool, lawn_toolkit::wayland::surface_extensions::Error>
{
    window.set_background_appearance(WindowBackgroundAppearance::Transparent);
    let applied = {
        let surface = SurfaceExtensions::attach(&*window)?;
        if !surface.supports_blur() {
            false
        } else {
            let submitted = surface.set_blur(
                RectF { x: 0., y: 0., width: 240., height: 320. },
                12.,  // Corner radius, not the blur kernel's strength.
            );
            if submitted {
                surface.flush()?;
            }
            submitted
        }
    };
    if applied { window.refresh(); }
    Ok(applied)
}
```

Use once and after real layout/effect changes, not every paint:
attachment discovers the registry with a compositor roundtrip. The bool
only reports that a supported, valid request was submitted; flush is not
proof of visually applied blur. Coordinates are surface-local logical
pixels; the compositor chooses ordinary blur sigma/filter quality.
A custom shape can be applied by `set_blur_shape` after setting the
rectangle; a subsequent rectangle/shape replaces it, and an empty
rectangle removes the region. To remove it, explicitly send the unset
through the adapter (empty rectangle), flush and refresh: the original
protocol keeps pending/applied surface state after destroying the
manager binding.

`set_glass(Some(&GlassMaterial::default()))` is the Cutefish lens material
(refraction, depth, bevel, chroma, lighting, saturation, tint and rim).
It requires a rectangle, replaces plain blur and uses compositor-selected
visuals under those original parameters. Put tint **in the material**,
not an opaque or separately tinted client layer over the lens.
`set_glass(None)` restores plain blur on the existing rectangle.
The separate over-subsurface blur/shape/fill requests also preserve the
original protocol's functionality for actual below-parent subsurfaces;
they do not magically make GPUI's already-painted sibling views such
subsurfaces. In particular, the current GPUI composition adapter does not
provide the old GLES below-base renderer contract.

See [wayland-extensions.md](wayland-extensions.md) for the exact protocol
and native-handle limitations. The existing tests verify custom wire
definitions, rounding and shape/material/state encoding. They do not
show successful live effects on a compatible compositor.

## Validation boundary

The stock panel example has been source/typechecked directly against the
already-compiled native gallery artifacts of GPUI Fast 0.1.24 and its native
platform crate using Rust metadata emission. No additional backend build,
compositor socket, native window or screenshot was required for that check.
It does not certify that any particular compositor supports the protocols.
On a compatible real Linux Wayland desktop, the sample can verify the
visual result. For a wire-level check, run the example with
`WAYLAND_DEBUG=client` and look for layer-shell creation and either
`get_background_effect` + `set_blur_region` or legacy blur
`create` + `commit`, plus the modern manager's capability flags.
