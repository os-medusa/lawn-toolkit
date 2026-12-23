# Images and icons

This port uses the `image` and `resvg` crates already used by GPUI Fast.
GPUI owns painting, asset scheduling/caching, the scroll handle, input and
frame callbacks. There is no Skia replacement or custom shader.

* `Image` stores straight-alpha, row-major `0xAARRGGBB` words, with lossless
  PNG save/encode, file decode and EXIF orientation. `read_image_info`
  reads dimensions and animation/vector flags without decoding frames.
  JPEG uses the original 256 KiB start-of-frame scan and reuses image-rs'
  EXIF orientation parser; SVGZ inspection keeps an available decompressed
  prefix even if the gzip stream is incomplete.
  Recognised formats: PNG/APNG, JPEG, GIF, WebP, BMP, TIFF, ICO, TGA,
  portable bitmaps/graymaps/pixmaps, SVG/SVGZ, XBM, and PNG members of ICNS.
  SVG rasterisation does not fetch external resources. On 64-bit Linux, [optional native codecs](native-image-codecs.md) provide HEIF/AVIF and JPEG XL using installed libheif/libjxl;
  ICC/SDR source-profile conversion is now provided by the native raster adapter
  described in [raster.md](raster.md). Legacy WBMP is also available through the optional audited native coder without changing the original MIME list.
* Retain a `ui::image_view::ImageView` in your GPUI view and render
  `.element("picture")` inside a **sized** parent. Supply a local path or
  `set_image`/`set_pixels`, with a device pixel ratio. File jobs are native
  GPUI assets keyed by path, stamp, decode size, fill mode and orientation.
  The direct path implements stretch, fit, crop and pad, whole-device-pixel
  placement, clipped round corners and quarter turns. No custom sampling shader or mipmap engine is provided. The [freedesktop
  thumbnail cache](thumbnails.md) now integrates with the native file view.
  Raster rotation uses image-rs on the already decoded pixels.
  GPUI file assets retain the original 64 MiB least-recently-used budget
  (decoded + renderer copies counted; retain at least the newest picture).
  GPUI delivers independent completions, not the original 16 ms batch.
* `ZoomableImageView::element(id, window, cx)` wraps the toolkit scroll
  view. Zoom 1 is one image pixel per device pixel; fit never upscales.
  The top inset, rotation, pointer-anchored wheel/pinch/double-click zoom,
  drag pan, 200 ms OutCubic animation and fit/detail layers follow upstream.
  The fit layer grows and vector detail is refreshed after a 150 ms settle.
  The zoom view uses native GPUI scrolling; see the separate Scroller port for original kinetic/touchpad behavior.
* `AnimatedImage` follows upstream by playing GIF and animated WebP using
  image-rs frame composition and GPUI's frame clock. APNG is reported as
  animated by metadata inspection but decoded as one still frame here,
  just as upstream. Frame delays of 10 ms or less become 100 ms; finite
  and infinite loops, pause and seek follow the original. Keep all
  complete decoded frames up to the original 512 MiB frame budget;
  an unreadable later frame does not discard its already decoded
  predecessors. Some malformed GIF frame pixels and WebP composition can
  differ from the original codecs. `Playback` is usable without a window.
  Call `load` then render `.element()`; completion arrives through GPUI's
  asset system. GPUI's ordinary sprite paint applies linear sampling, not
  the original optional nearest-neighbour draw path.
* `Icon` uses original built-in SVGs (or an application's registered ones)
  and GPUI's tinted SVG renderer. `ThemeIcon`, `IconImage` and
  `IconThemeLookup` select real artwork from index.theme directories,
  scaled sizes, parents, hicolor, abbreviated names and pixmaps. The
  original Flatpak/system/Snap search order is retained; path caches can be
  explicitly reloaded. GTK cache validation, dynamic dated icons, ICNS and foreign icon plates, raster-mask tinting and native asset preload are covered by [icon-loader.md](icon-loader.md) and [dated-icons.md](dated-icons.md); exact Skia filtering is not claimed. `IconImage` uses the native GPUI
  `ObjectFit::Fill` sprite path. At matching device-pixel dimensions
  the provider pixmap lands on the device grid; larger views stretch
  the artwork with native linear sampling. GPUI snaps layout edges
  before paint, including half ties toward zero, so the original
  positive half-tie rounding and unsnapped scaled drawing are not exact.

As elsewhere in this crate, notify the owning GPUI entity after changing a
retained control from application code. Tests validate header-only
inspection, pixel/PNG round trips, a real GPUI loading and error transition,
native window layout/zoom, playback timing, and icon path resolution.
