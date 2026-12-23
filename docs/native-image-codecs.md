# Optional native HEIF/AVIF and JPEG XL decoding

`--features native-image-codecs` enables the original native codecs on
64-bit Linux without compiling/bundling a C/C++ library or new renderer.
The feature is off by default. Other targets, or missing libraries, retain
the portable built-in image codecs. There is no shell or subprocess decoder.

* **libheif**: runtime SONAME `libheif.so.1`, version 1.20+ in the 1.x ABI
  (tested 1.23.7). Uses the original primary-item API, decoder-applied
  rotation/crop/mirror and RGB/RGBA output. The newer public size_t-stride
  plane accessor is used rather than the older int-stride accessor. Profiles
  use ICC first, otherwise original NCLX primaries/SDR transfer rules.
  Header-only inspection uses the native context on an already opened
  regular file through Linux procfs. The first fixture tests AV1 in HEIF
  containers; HEVC support depends on the installed libheif decoder plugin.
* **libjxl**: runtime SONAME `libjxl.so.0.11`, exact API version 0.11.2
  (11002). The public C struct layout is pinned to that release and checked
  before passing it to a decoder; unsupported versions are not used.
  As upstream, decode the first full image, apply codec orientation,
  unpremultiply alpha, request sRGB where the codestream allows it and
  transform its output ICC profile. Metadata reads only the 64 KiB prefix.
  The native default single-threaded runner serves the same output; the
  original resizable parallel runner is not required for correctness.
* `native_image_codecs::support()` reports available system decoders.
  `image_mime_types()` lists native types only if the corresponding
  runtime API/plugins are available. Files with missing native decoders
  fail normally rather than triggering a build/install.
* Input is bounded to 256 MiB for native decode; decoded RGBA to 64 million
  pixels, ICC profiles to 16 MiB. Copy planes by actual output dimensions
  and library-provided stride. RAII releases all native handles and keeps
  borrowed inputs and outputs alive while the decoder may use them.

The toolkit only dynamically loads existing distro libraries (and depends
on their security updates); it does not distribute their binaries. libheif
is LGPL-3.0-or-later, libjxl is BSD-3-Clause. Their public ABI declarations
were checked against [libheif v1.23.7](https://github.com/strukturag/libheif/tree/v1.23.7/libheif/api/libheif)
and [libjxl v0.11.2](https://github.com/libjxl/libjxl/tree/v0.11.2/lib/include/jxl).
The Rust dynamic loader is libloading 0.8.9 (ISC).

The original toolkit's CICP transform accepts linear and selected SDR
transfer curves only. PQ/HLG are not tone mapped by the original
ColorProfile::fromCicp either; output is still native 8-bit sRGB/RGBA for
GPUI, not an HDR pipeline. Non-RGB ICC profiles are not accepted by the
original SourceProfile or this adapter. No new tone-mapper is provided.

Run `LAWN_REQUIRE_NATIVE_IMAGE_CODECS=1 cargo test --features native-image-codecs
--test model_suite native_image_codecs_test` to require actual native runtime
tests. Without the environment flag the codec-specific tests skip missing
runtime libraries, while malformed-file rejection remains tested.

## Legacy WBMP, narrowly delegated

The pinned Cutefish Skia decoder also accepted level-0 Wireless Bitmaps
(WBMP), although its public `imageMimeTypes` omitted the MIME type.
The optional native image feature can delegate this one format to the
installed **ImageMagick 7.1.1-43 Q16** MagickWand ABI
(`libMagickWand-7.Q16.so.10`, exact audited version). No generic ImageMagick
format loader, subprocess or file delegates are exposed. No WBMP MIME
is added to `image_mime_types()`; explicitly asking for
`image/vnd.wap.wbmp` can inspect dimensions.

The header's type/fixed bits and bounded dimension-field lengths are
checked first, using the pinned Skia header policy. Its ignored
fixed-header flag bits 0x20/0x40 are normalized to zero for the stricter
WBMP native coder. The fixed `MagickSetFormat("WBMP")` and native
`MagickPingImageBlob` read only that header before pixels; both width and
height must be positive 16-bit extents and decoded RGBA obeys the existing
64M-pixel limit. The complete packed-row payload is checked and only that
bounded prefix is given to the native blob decoder. Output uses the public
RGBA CharPixel export. Truncated pixel data is rejected rather than
inventing the Skia incomplete-image fill behavior. System image resource
policies remain intact; no global policy/limit is changed. A missing or
different version of MagickWand simply leaves this decoder unavailable.

ABI/dispatch verified against ImageMagick's public
[Wand image API](https://github.com/ImageMagick/ImageMagick/blob/7.1.1-43/MagickWand/magick-image.h),
[blob dispatch](https://github.com/ImageMagick/ImageMagick/blob/7.1.1-43/MagickCore/blob.c),
and [WBMP reader](https://github.com/ImageMagick/ImageMagick/blob/7.1.1-43/coders/wbmp.c).
The system library is not bundled; it remains under the
[ImageMagick license](https://imagemagick.org/script/license.php).
