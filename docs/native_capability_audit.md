# GPUI Fast 0.1.24: remaining popup / embedded / backdrop seams

Checked the pinned primary Rust sources in gpui-fast, gpui-fast-linux and
gpui-fast-wgpu, rather than inferring capabilities from the toolkit's
feature names. A native protocol may exist without an application-facing
hook to drive it.

| Requirement from Cutefish | Stock native API | Port boundary |
|---|---|---|
| Popup positioning, presentation and dismissal | `Deferred::beyond_window`, `anchored().attach(...)`, `Window::beyond_window_area`, `on_mouse_down_out`. `PopupFrame::outside_press` sends an outside event only to popup mouse listeners. | Native presenter used; shape drawn with GPUI path. Native host chooses screen/flip. External compositor/work-area verification still needed. |
| Held-finger menu navigation | `Window::capture_long_press`, `prevent_default`, `LongPressEvent` phases. | Native claimed contact can slide into rows and select on release or cancel, in the same GPUI host. No API for a desktop app to reassign a claimed contact to another recognizer/window (original drag-away behavior). |
| Popup glass as in Cutefish | `Window::set_background_appearance(Blurred)` acts on the window's platform object. Native deferred presenter `PlatformPopupHost::present_popup` receives `PopupFrame` with id, parent, bounds, input regions and anchoring, not blur material or visual mask. | Explicitly opaque original fallback. No data member/method to set this native popup's glass/shaped blur. |
| HeaderBackdrop sampling | `Window::paint_layer` records drawing order/layer bounds; scroll cache internals live in private fast/layers. `paint_drop_shadows` and inset shadows blur a geometric shadow, not content. | Exact CPU-side model in HeaderBackdrop; no public stage providing the already-rendered scrolling source pixels with proper damage/version. |
| Mount an embedded GPUI app | `Application::with_platform` and `run_embedded`, `ApplicationHandle::update`. | Requires caller's genuine nonblocking implementation of Platform; stock Linux owns its normal desktop event loop. |
| Native producer surface | `Window::enable_window_composition`, `create_native_surface`, `create_external_gpu_surface`, `PlatformSurfaceAttachment::{set_bounds,platform_handle,set_visible}`. | Native composition above GPUI base, including producer-owned attachment. `place_below` explicitly rejects the base as sibling. Producer owns drawing, sync, and any native inputless contract. |
| Render inside a host's current GLES context | `DynamicTexture::new_gpu` registers metadata only; renderer owner supplies its own resource. `WgpuContext::create_dynamic_texture` returns a WgpuDynamicTexture; `render` gives producer a texture view and shares that Wgpu queue, then refreshes GPUI. | This supports producing external texture content to **display in GPUI**, not redirecting GPUI's window renderer into a caller-supplied GLES texture. No stock foreign GLES state restoration, GL fences or DMA-BUF constructor. |
| Embedded CPU screenshot of full GPUI view tree | `Window::render_to_image` is test-support gated and default PlatformWindow implementation refuses. WgpuHeadlessRenderer (headless-renderer feature) owns a native Wgpu context and its own sprite atlas; it accepts Scene from the matching renderer. `Window::rendered_scene` is bench-support only. | Useful native test capture on supporting backend, not host-driven production embedded window with premultiplied damage/export contract. No new renderer or cross-atlas scene copying. |
| Frame submission under the current GPU context | `Window::on_next_frame` and `request_animation_frame` are app/frame scheduler APIs. Test-only `simulate_next_frame` dispatches their callback queue. | Actual native frame callback registration verified; not an after-encoding/before-swap GPU-context fence point. Separate host-owned submission metadata callback remains explicit. |

The narrowest prerequisite to close **native popup glass** is a GPUI backend
patch or upstream API exposing per-popup blur material, body rect, and outline
mask through the deferred-popup frame/host contract (not the parent's
window appearance). Linux Wayland's presenter could then use the existing
Cutefish surface protocol in the backend owning that popup. The toolkit
already has PopupGlass material and BubbleShape geometry to pass to it.
HeaderBackdrop would separately require a renderer-owned backdrop sample
and damage invalidation hook over an existing drawn content region.

Source entry points (dependency-relative):
- gpui-fast: src/fast/beyond_window/mod.rs, src/elements/anchored.rs,
  src/fast/composition.rs, src/fast/dynamic_textures.rs, src/window.rs,
  src/platform.rs, src/app.rs, src/gestures.rs
- gpui-fast-linux: src/fast/composition/wayland.rs,
  src/fast/beyond_window/* (native presentation)
- gpui-fast-wgpu: src/fast/dynamic_textures.rs,
  src/wgpu_renderer.rs, src/wgpu_context.rs

No change to GPUI's native graphics engine, permissions or compositor
protocol transport; no live EGL, screenshot sampling, DMA-BUF export, fake
GL-context ownership, or desktop popup material claimed.
