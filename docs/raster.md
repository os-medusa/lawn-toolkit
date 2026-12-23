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
  mipmaps. JPEG/PNG embedded in image formats use image-rs's format support.
  Optional [native-image-codecs](native-image-codecs.md) enables HEIF/AVIF
  and JPEG XL using the original system libraries, and delegates the
  legacy WBMP format only to the audited native MagickWand WBMP coder. ICNS, as upstream,
  extracts PNG members only.
* `GifDecoder` exposes image-rs composited sequential frames, the original
  GIF delay floor and repeat-count convention, and rewind. GIF and WebP
  playback use the same frameworks as the higher-level AnimatedImage;
  APNG remains a still frame as upstream.
* `SourceProfile` uses moxcms, image-rs's existing colour engine, to convert
  RGB ICC profiles and supported SDR CICP primaries to sRGB. It supports
  straight/premultiplied pixel rows in RGBA or BGRA. The still-image
  decoder and animated WebP path apply embedded RGB ICC profiles where the
  codec exposes them. The optional HEIF/AVIF and JPEG XL adapters apply the
  original RGB ICC and SDR CICP rules. No display profile management,
  CMYK ICC colour management, or HDR tone mapping is provided. The portable
  JPEG decoder can convert CMYK/YCCK samples to RGB, but that is not
  ICC-aware CMYK colour management. The original CICP path also rejects
  PQ/HLG; moxcms transforms need not be bit-identical to skcms.
