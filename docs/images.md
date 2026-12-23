# Images and icons

This port uses the `image` and `resvg` crates already used by GPUI Fast.
GPUI owns painting, asset scheduling/caching, the scroll handle, input and
frame callbacks. There is no Skia replacement or custom shader.

* `Image` stores straight-alpha, row-major `0xAARRGGBB` words, with lossless
  PNG save/encode, file decode and EXIF orientation. `read_image_info`
  reads dimensions and animation/vector flags without decoding frames.
  Recognised formats: PNG/APNG, JPEG, GIF, WebP, BMP, TIFF, ICO, TGA,
  portable bitmaps/graymaps/pixmaps, SVG/SVGZ, XBM, and PNG members of ICNS.
  SVG rasterisation does not fetch external resources. HEIF/AVIF/JPEG XL and
  upstream ICC colour conversion are not implemented by this configuration.
* Retain a `ui::image_view::ImageView` in your GPUI view and render
  `.element("picture")` inside a **sized** parent. Supply a local path or
  `set_image`/`set_pixels`, with a device pixel ratio. File jobs are native
  GPUI assets keyed by path, stamp, decode size, fill mode and orientation.
  The direct path implements stretch, fit, crop and pad, whole-device-pixel
  placement, clipped round corners and quarter turns. No fake MaskedLayer,
  custom sampling shader, mipmap policy or freedesktop thumbnail cache is
  provided. Raster rotation uses image-rs on the already decoded pixels.
  GPUI file assets retain the original 64 MiB least-recently-used budget
  (decoded + renderer copies counted; retain at least the newest picture).
  GPUI delivers independent completions, not the original 16 ms batch.
* `ZoomableImageView::element(id, window, cx)` wraps the toolkit scroll
  view. Zoom 1 is one image pixel per device pixel; fit never upscales.
  The top inset, rotation, pointer-anchored wheel/pinch/double-click zoom,
  drag pan, 200 ms OutCubic animation and fit/detail layers follow upstream.
  The fit layer grows and vector detail is refreshed after a 150 ms settle.
  GPUI supplies native scrolling rather than Cutefish kinetic/touch tracking.
* `AnimatedImage` decodes GIF, animated WebP and APNG using image-rs frame
  composition and draws with GPUI. It handles frame delays, finite/infinite
  loops, pause and seek. `Playback` is usable without a window. Call `load`
  then render `.element()`; completion arrives through GPUI's asset system.
* `Icon` uses original built-in SVGs (or an application's registered ones)
  and GPUI's tinted SVG renderer. `ThemeIcon`, `IconImage` and
  `IconThemeLookup` select real artwork from index.theme directories,
  scaled sizes, parents, hicolor, abbreviated names and pixmaps. The
  original Flatpak/system/Snap search order is retained; path caches can be
  explicitly reloaded. GTK's binary directory index, dynamic dated icons,
  ICNS plate adjustments, foreign icon plates, raster-mask
  tinting and the raster preload/LRU are not implemented. GPUI's file-image
  loader draws normal theme artwork; it does not reproduce provider pixmap
  filtering or exact theme artwork snapping in every mode.

As elsewhere in this crate, notify the owning GPUI entity after changing a
retained control from application code. Tests validate header-only
inspection, pixel/PNG round trips, a real GPUI loading and error transition,
native window layout/zoom, playback timing, and icon path resolution.
