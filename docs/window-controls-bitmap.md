# Window controls: CPU bitmap export

`window_controls::render(&State, scale, Bitmap::Format)` is the original
offscreen entry point for a frame drawn outside a toolkit window. It
returns a premultiplied bitmap of
`round((22 + 2 * 5) * scale)` square device pixels, including the shadow
margin. ARGB32, RGBA8888 and Alpha8 use the normal toolkit Bitmap stride
and format rules. Invalid/oversize targets return a null bitmap.

The offscreen path shares the existing path conversion, ColorProvider
palette, registered/bundled SVG glyph lookup and resvg/tiny-skia drawing
primitives. It preserves the original C++ snap rules, plate and colored
dot sizes, disabled/hover/pressed opacity, the horizontal/vertical
gradient stops, inner light rim and dark edge lookup tables. The
per-device-pixel rim calculation is **the original paintEdge algorithm**
ported to a CPU coverage bitmap; it is not a new GPU effect or a replacement
window renderer. Offscreen dark light is composited over transparency
as the original `render` specifies (not added to an unavailable backdrop).

The light plate's outer-only shadow uses resvg's existing Gaussian-blur
filter, with original sigma/offset and inverse caster mask; there is no
handwritten blur kernel. The CPU rounded capsule helper also retains
the original group plate body geometry and additive blend branch;
live native header/group plates still use their existing GPUI primitives.
The export uses the default ColorProvider for the specified dark/light
mode, since its source API does not receive a GPUI App; it is independent
of an App's custom color mixers.

Tiny-skia/resvg coverage, gradient interpolation, glyph antialiasing and
Gaussian filtering need not be pixel-identical to Skia. The native GPUI
live window still lacks the original additive optical rim over a sampled
window backdrop and inverse curved outer-mask effect; this CPU exporter
does not claim or attempt to add those compositor/window capabilities.

Tests reproduce the upstream DarkWindowControlPlateEdge thresholds and
DialogCloseMatchesWindowCloseGlyph byte comparison. They additionally
verify light-only outer shadow, 1x/fractional/2x dimensions, equivalent
premultiplied RGBA/ARGB and alpha-only output, disabled/colored glyph
visibility and registered SVG tint.
