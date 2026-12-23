# Bitmap, raster image and colour

* `Bitmap` preserves the premultiplied ARGB32, RGBA8888 and Alpha8
  formats, strides and original copy-on-write semantics. A wrapped slice is
  borrowed for the bitmap's lifetime; a shared bitmap detaches before writing.
  Copy with out-of-bounds fill, mirror, scale and PNG encode/decode are available.
* `RasterImage::render_image()` returns a shared immutable GPUI texture
  source (`Arc<gpui::RenderImage>`). Cloning does not upload pixels again.
* `decode_image(ImageRequest)` accepts a path or encoded bytes. Fit and Cover
  use upstream's integer calculations; enlargement and EXIF orientation are
  opt-in. SVG is rasterized to the requested box using resvg. Decoded raster
  size is limited to 256 MiB. Shrinks use image-rs filtering rather than Skia
  mipmaps. JPEG/PNG embedded in image formats use image-rs's format support;
  optional [native codecs](native-image-codecs.md) enable HEIF, AVIF and JPEG XL on Linux. WBMP and non-PNG ICNS members are not supported.
* `GifDecoder` exposes image-rs composited sequential frames, the original
  GIF delay floor and repeat-count convention, and rewind. Animated WebP playback uses the native higher-level AnimatedImage; APNG remains a still, as in upstream.
* `SourceProfile` uses moxcms, image-rs's existing colour engine, to convert
  RGB ICC profiles and supported SDR CICP primaries to sRGB. It supports
  straight/premultiplied pixel rows in RGBA or BGRA. The still-image
  decoder and animated PNG/WebP paths apply embedded RGB ICC profiles where the
  codec exposes them. No display profile management, CMYK, or HDR tone mapping
  is provided. moxcms transforms need not be bit-identical to skcms.
