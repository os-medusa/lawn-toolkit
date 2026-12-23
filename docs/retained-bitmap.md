# Retained bitmap

Construct `RetainedBitmap::new(&bitmap)`, share clones and change a region
with `update(&bitmap, rect)`. Updates from other threads touch CPU pixels
only; the owning GPUI view must request a redraw. Within a native paint
callback use `paint(bounds, window)`, or enqueue the clone with
`Canvas2D::draw_retained_bitmap`.

The initial draw uses GPUI's ordinary immutable image. An edit promotes
it to the renderer's native dynamic texture, where supported. Subsequent
draws upload only the clipped union of changed rectangles. If the platform
has no upload backend or rejects an upload, GPUI's normal bitmap draws the
newest pixels and a later paint retries the pending upload. Clones share
one buffer and handle, retired via GPUI when the last owner drops.
This API does not import DMA-BUF handles or implement custom shaders;
bitmap clipping, mirrored/rotated drawing and per-image opacity share the
documented Canvas2D restrictions.
