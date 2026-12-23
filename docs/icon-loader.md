# Theme raster loader

Theme icons are resolved at the requested logical scale and rasterized in
GPUI background assets, choosing a theme-fitted sibling such as `20@30px`
(or an exact half/quarter). GTK's binary theme cache is used when its file
and directory metadata is current; a malformed/stale cache falls back to
directory lookups. Parent-theme application icons, except symbolics, use
the current theme's application plate if provided. Alpha-ink bounds and the
original 1.02 aspect / 99% non-corner fill distinguish existing plates. An
existing plate is sized to 56/64; a logo on a theme plate uses 44/64.
ICNS uses a suitable PNG member and the original 56/64 to 824/1024 scale.
Cached native rendering/preload uses a 512-entry LRU and backgrounds the
pixel work; asset requests key on file stamp, target and current local date.

`rasterise` handles ink, optional mask tint and plate; `render_svg_file`
and `render_svg_data` accept a rectangular target. The GPUI native glyph
path handles the monochrome toolkit glyphs. SVG and raster resampling
through resvg and image-rs need not match legacy Mitchell filtering or
subpixel placement bit-for-bit. The toolkit does not implement MIME icon
downloads, GTK cache generation, or arbitrary Skia shaders.

`IconImage::preload` synchronously warms the same provider-pixmap cache
the next view reads. Small provider PNGs keep their native buffer size;
ICNS/SVG and larger pictures rasterize to the requested square. A
`ThemeIcon::set_color` mask multiplies the finished icon's alpha,
including its plate. A fully transparent tint means draw it normally.
The provider lookup mode uses the original integer-output-scale
supersampling. `theme_icon_bitmap` returns a premultiplied RGBA8888 copy.

The provider pixmap is displayed by the stock GPUI `img` element with
`ObjectFit::Fill`, preserving its native buffer size and stretching it
to the view. The real GPUI TestApp verifies native sprite bounds at 1x
and 2x. Exact Skia placement cannot be preserved in GPUI Fast 0.1.24:
`taffy.rs` snaps authored absolute lengths and then computed outer
edges through half-toward-zero rounding; `Window::layout_bounds`
also snaps its element offset. Fractional origins are therefore already
lost before the paint callback. `Window::paint_image` again snaps
visible bounds; the WGPU atlas sampler uses Linear for magnification
and minification. Its public call takes no sampling/unsnapped flag.
The upstream `floor(device_origin + .5)` tie rule and arbitrary
unsnapped scaled placement cannot be requested through the stock
element. There is no custom layout or substitute texture renderer.
