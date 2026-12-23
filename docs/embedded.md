# Embedded host and producer boundaries

Source: Cutefish Toolkit b7f50cfaec9c6a78c5591e34afbeadcead5c2765,
`ui/{embedded_host,embedded_window,embedded_platform_window,embedded_gpu,subsurface,frame_client,frame_submission}`.
These interfaces separate the upstream host state from facilities of the Skia
GLES renderer that the pinned GPUI Fast 0.1.24 does not expose.

## Native GPUI APIs

- `ui::embedded_host::run_embedded(application, launch)` calls actual GPUI
  `Application::run_embedded`, initializes the toolkit, and returns its
  `ApplicationHandle`. Hold that handle for the lifetime of the host. GPUI
  must already have a caller-provided Platform whose run method launches
  and returns to that host's event loop; the normal Linux desktop platform
  still owns a blocking native loop. This does not supply such a Platform
  or change the renderer, and is not a complete Linux embedded window.
- `ui::subsurface::Subsurface::attach_external` calls
  `Window::enable_window_composition` and
  `WindowComposition::create_external_gpu_surface` for a caller-owned
  `PlatformSurfaceAttachment`. The producer retains responsibility for
  rendering and synchronization. For a GPUI-managed native attachment,
  `create_native` uses `create_native_surface`; the resulting native
  platform handle can be obtained from `attachment().platform_handle()`.
  In Linux Wayland GPUI this is a real desynchronized wl_subsurface.
  GPUI manages composition order and bounds, not producer buffers. The
  original "below" stacking is rejected (GPUI will not place anything
  below its base surface); above/restack uses the native composition order.
  Explicitly call remove while the window is alive. No EGL context, input
  region ownership, opaque-region setter, explicit buffer-scale viewport,
  resize synchronization for an EGL buffer is invented. A cooperating
  producer may use `FrameWait` to wait for its externally delivered real
  frame event, with timeout or sticky wakeup; it is not automatically fed
  by GPUI. For original inputless behavior the external attachment
  must be made inputless by the producer.
- `FrameClients` registers frame callbacks with RAII handles. Native
  windows may use GPUI's `on_next_frame` to tick and request another frame
  while clients are running, or call `tick_for_native_render` from a root
  Render before layout. Use one driving path, not both. The native request
  is coalesced; native TestApp has no OS frame loop, but the test-only
  `Window::simulate_next_frame` executes GPUI’s actual callback queue.
  Tests exercise that queue and root Render ticks separately. Timestamps here are CLOCK_MONOTONIC (not a
  GPU presentation timestamp). A host-controlled `FrameClock` preserves
  upstream refresh stepping/drift. GPUI's private hover/update-input
  paths cannot be overridden by this registry; it exposes interruption
  and defer-hover events for a host that owns that dispatch.

## Model / native driver contract

`EmbeddedWindow` represents logical window size/scale, popup placement,
configuration, visible and focus state, request coalescing, animation
preparation, text-input cause/duplicate suppression, blur notification,
and frame metadata. The host implements `EmbeddedHost` (default callbacks
ignore/refuse) and receives requests without the toolkit contacting another
display/server. It owns the popup tree; use `close_popups` with its
acyclic unique-ID window list.

Call `set_has_content` and `set_size`/show before the first frame.
`begin_frame` runs registered animations then the host's layout callback
before the host determines pixel dimensions. `begin_render` with the
same time (or zero) reuses that preparation.
`finish_render` accepts a frame actually rendered by the host's native
backend: tightly packed premultiplied RGBA bytes or GPU-only metadata,
correct size, and damage rectangles. Whole frame damage is reported
after size/scale changes or switching frame storage. It never produces
a pixel or an allegedly rendered GPU buffer. Consumers can inspect
`needs_render` and `frame`; models must not be mistaken for a GPUI
platform implementation.

`embedded_gpu::EmbeddedGpu::create_for_current_context` reports unavailable:
GPUI does not wrap a current foreign GLES context plus texture or expose
Skia's context cache and GL-state/fence contract. Internal GPUI rendering,
headless/screenshot test APIs, and external GPU attachment do not imply
those contracts. There is no fake texture ID or second renderer. The
`frame_submission` hook/flag is retained as a renderer-owner interface,
not automatically triggered/applied to GPUI; `on_next_frame` is not a
pre-swap callback under a current host GL context.

No live compositor, EGL, DMA-BUF, GPU cache, private-framebuffer capture,
cross-process touch/DnD delivery, or rendering into caller-supplied GL
textures has been tested or claimed. Native GPUI input delivery remains
its platform's job; full embedded input/IME and host-created popup mapping
require an actual native Platform implementation.

Tests: `embedded_state_test.rs` on host state + callback registration,
and `gpui_embedded_test.rs` verifies native-frame request coalescing,
actual root Render ticks and rejection
of unsupported composition on GPUI TestApp. Synthetic frame bytes here
are only fixtures supplied to the metadata API, not rendered screenshots.

For native API boundaries, see [capability audit](native_capability_audit.md).
