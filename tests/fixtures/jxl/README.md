# Native JPEG XL fixtures

Synthetic pixel fixtures generated using the installed libjxl 0.11.2
encoder (not a new codec):

* `p3-icc.jxl`: 16×16 RGB (200, 100, 50), with the Display P3 ICC profile
  obtained from the pinned upstream `heif/p3-icc.heif` fixture. This is the
  same test colour and profile as Cutefish's ColorProfileTest.
* `p3-structured.jxl` and `p3-lossy.jxl`: the original test's 16×16
  RGB sample with Display P3 encoded as structured JPEG XL color encoding,
  respectively lossless/original-profile and lossy/XYB (distance 0.1).
* `oriented-alpha.jxl`: 7×5 RGBA (200, 100, 50, 128), sRGB, orientation
  6 (quarter turn), to verify metadata and the decoded 5×7 straight-alpha
  image match each other.

These tiny synthetic files are test data distributed with the BSD-3-Clause
toolkit. The `heif/` files are the original, byte-exact test fixtures from
Cutefish Toolkit commit b7f50cfaec9c6a78c5591e34afbeadcead5c2765.
