# Continuing the port without a permanent GPUI Fast fork

Lawn Toolkit remains on the published GPUI Fast 0.1.24 crates and makes no
changes to GPUI Fast, its embedded WGPU renderer, or the desktop compositor.

## First exhaust the public/native boundary

The toolkit owns desktop-facing behavior, widget state, and shared
foundation APIs. Independent Linux functionality belongs in the existing
base/ui/wayland modules rather than a replacement renderer or parallel
window framework. Examples are the native clipboard/selection bridge,
compositor protocol requests on a borrowed live surface, toolkit-owned
CPU raster helpers, system media codecs and the thumbnail cache.

The next foundation milestone adds cache-only validation, a caller-supplied
thumbnail generator with positive/negative cache publication, and MIME
glob deletion and precedence. These are reusable by Files and PDF without
requiring an extension of GPUI or duplicating those mechanisms in Framework.

## Where an adapter is insufficient

The [capability audit](native_capability_audit.md) records the concrete
interfaces that are private or missing in GPUI 0.1.24. A Rust extension
trait or wrapper adds methods over public APIs, not access to a private
frame or a compositor protocol role. It cannot supply an already-rendered
backdrop, attach per-popup glass to an opaque platform presenter, or
reassign the role of a GPUI-created Wayland surface. A new standalone
surface must instead be created with the correct role by its actual owner.
Do not give a GPUI xdg-toplevel a second role.

A custom `Application::with_platform` implementation is technically
possible, but owning the renderer, event loop and platform surface
lifetimes anew would defeat the goal of using stock GPUI Fast. We do not
recommend creating another backend just to work around a missing hook.

## Proposed sequence for complete native behavior

1. Keep extending Lawn through existing public APIs and verify on the
   intended Linux compositor and services. No fork is needed for this.
2. For genuine native gaps, prepare small upstream changes for GPUI Fast
   with isolated integration tests, rather than a permanent downstream
   fork. Start with the per-popup material/outline contract. The renderer
   backend, which owns the real popup surface, should apply its material.
   An optional extension callback should remain scoped to the native
   surface lifetime.
3. Separately request an explicit backdrop/subtree sampling and damage
   hook; then review role-aware surface construction, IME purpose/hints,
   and selection/DnD hooks. Treat GPU export/synchronization as a
   separate design, not a fake GLES compatibility shim.
4. Once those APIs are accepted and released upstream, upgrade the
   pinned GPUI crates and wire the new interfaces into existing Lawn
   modules. Revalidate protocol ownership, compositor behavior and
   regression tests. Until then the documented incompatibilities remain
   explicit, not silently emulated.

No proposal has been submitted upstream on the user's behalf. This document
does not claim a change to the dependency or resolution of the native gaps.
