# Stock GPUI Fast compatibility boundary

The port is pinned to Cutefish Toolkit revision
`b7f50cfaec9c6a78c5591e34afbeadcead5c2765` and GPUI Fast **0.1.24**.
The [source inventory](port-status.md) maps all 166 original headers.
An item marked **Partial** is not necessarily a missing widget: it also
records implementation differences between native GPUI/WGPU and Skia,
or a real system/compositor behavior that needs a different test host.
We do not infer pixel identity, security-sensitive protocol support, or
a working desktop compositor from a TestApp/model result.

At the end of the stock-GPUI migration, the 166 rows contain 94
ported/tested modules, 72 rows with explicit compatibility caveats, and
zero unexamined/open modules. The 72 caveats can be grouped by their
primary blocker: 6 primarily need real host/service verification;
37 primarily concern renderer, raster or private GPU/backend contracts;
29 primarily concern public/native platform behavior (including protocol
roles, input semantics, exact codec differences and app-owned transfer).
These are audit categories, not percentages of source or test coverage.

## Implemented native alternatives, not a second renderer

- GPUI handles native windows, widget layout/input, text, images,
  texture attachments, animation and frames. The original geometry,
  control states, kinetic scrolling, palette and application APIs are
  ported around these primitives.
- The real Wayland backend already requests a compositor blur region for
  `WindowBackgroundAppearance::Blurred` via the modern background effect
  protocol or the older KDE fallback. It can create a native LayerShell
  panel/dock/slab from its initial role. See the [native panel example
  and protocol details](native-wayland-blur.md).
- Native model and window tests, Linux WGPU captures, zbus in-process
  peer tests, installed font comparisons, and installed libheif/libjxl
  tests cover different levels. Their results are not interchangeable.

## What stock GPUI cannot express exactly

| Original contract | Needed in GPUI to close the difference |
| --- | --- |
| HeaderBackdrop, BlurredCopy, FastBlur/MultiEffectBlur sampling already-rendered child/backdrop content | A renderer-owned backdrop/subtree sample and damage/version hook, not geometric box shadows or a screenshot of another frame. |
| Per-popup glass, blur body and nonrectangular compositor mask | A per-popup native effect/material/outline field in the deferred presenter contract; the parent-window background property cannot address a popup. |
| Original custom Wayland StatusItem and trusted shell surface roles; below-base subsurfaces | Initial native surface role selection and role-specific protocol/lifetime ownership; ordinary xdg-toplevel or LayerShell is not a drop-in substitute. |
| Embedded renderer inside an externally owned current GLES/EGL context, exported DMA-BUF image/fences, GL program-cache/private interface | A supported renderer export/synchronization API. The native GPUI WGPU input attachment/dynamic texture path is not renderer-output EGL interop. |
| CPU raster and GPU window paint matching all Skia PathOps, nonrectangular inverse shadows, filtering, blend effects, glyph ink and subpixel rules | Equivalent native raster and clipping APIs. The port uses existing GPUI/WGPU and CPU libraries, with original math when meaningful; it does not claim identical Skia pixels. |
| Wayland unrestricted raw clipboard/DnD MIME and ownership/action/serial negotiation | Native platform hooks for original wire types, move completion, PRIMARY unown, and protocol serials. Text and external file routes are already native. |
| Exact text-input purpose/hints and contact-level touch arbitration/reassignment | Public Wayland IME config transport and native directional gesture ownership. Existing focused IME, editing, long-press transfer, and selection behavior use GPUI's supported routes. |
| Linux dock menu and original cross-window document transfer | A platform dock integration or explicit application-owned transfer policy, not a fake toolkit-only drag across unrelated windows. |

Some format differences remain in the upstream implementation too (for
example PQ/HLG and non-PNG ICNS). Optional native codecs (including legacy WBMP) use the actual
system libraries, not a new decoder. See [native image
codecs](native-image-codecs.md).

## What needs a live host rather than more toolkit code

Test a real desktop with its intended compositor protocols (layer-shell,
background effects, Cutefish extensions if used), and the actual desktop
services. Exercise named Unix-domain sockets, session/system D-Bus,
native portal chooser and cancellation, compositor grabs/placement,
status items and trusted-session grants, screen/output and external
embedded GPU attachment. The automated environment denied creation of
named sockets, so these real-host checks are not claimed to have run.

No custom graphics backend, Skia clone, or simulated compositor effect
has been added to hide the above limits. Narrow ways to extend the
existing native backend are described in the
[capability audit](native_capability_audit.md) and [Wayland
adapter notes](wayland-native.md).
