# Label and StyledLabel: native geometry and links

The source is Cutefish Toolkit `src/ui/{label,styled_label}.{h,cpp}`
at `b7f50cfa`. Native GPUI Fast 0.1.24 owns text shaping, line breaking,
truncation, glyph selection, layout and drawing.

- `Label::line_count`, `line_geometry`, `baseline_offset`, `shown_text` and
  `is_elided` describe the **last native layout**. Before the first drawing
  pass, after a layout-affecting mutation, or on a clone which has not been
  laid out, there is no line geometry.
- `Label::link_at(PointF)` takes logical coordinates local to the Label's
  own top-left. It maps the point to the actual visual row including
  alignment and native baseline/vertical-centering padding, then uses
  GPUI's `WrappedLineLayout::index_for_position` to select the source UTF-8
  byte. It is the source hit-query API, not an instruction to navigate to
  a link. Application input callbacks decide what to do with that result.
  Space outside the line and synthetic ellipsis positions do not activate
  links. As in the original, a wrapped paragraph that has been replaced
  by an elided paragraph has no active links. `link_at_byte` remains
  available for consumers that already know the source text offset.
- `Label::element` still returns the ordinary GPUI `Div` containing a
  native `StyledText`. A zero-sized absolute native layout observer
  records the parent's origin after the text's prepaint. It draws
  nothing, does not change the layout's size, and does not require a
  second paragraph or substitute renderer. It skips the geometry snapshot
  when there is no live Label to answer a query.
- `StyledLabel` still paints its native second copy at one logical pixel
  above/below the foreground for Sunken/Raised styles. The shadow cannot
  replace the Label's foreground geometry.
- `ascent`, `descent`, and `x_height` obtain the native requested font's
  metrics through GPUI, normalizing the signed native font-axis descent to
  Cutefish’s positive distance. Row baseline and line-height are the actual GPUI
  values (including its centering of the ascent/descent within the row).

## Remaining source differences

GPUI's row metrics, fallback fonts, glyph advances and boundary selection
can differ from the original Skia/fontconfig paragraph. There is no public
stock API for per-shaped-glyph raster bounds (including ligatures, offsets,
fallback runs and LCD fringes), so `Label::inkBoundingRect`,
`tightBoundingRect`, and the exact raster-derived `capHeight`/`capCenter`
are still missing. Character typographic bounds or whole-font bounding
boxes would not be equivalent and are not returned as fake ink bounds.
Native line-height placement may differ from the source's per-row
max-font ascent/descent. Exact source hinted advance rounding, absolute
letter spacing, explicit wrap-anywhere policy, LCD AA overrides and
underline raster placement are not provided by this adapter.

The native tests exercise real GPUI rendering/layout, not Skia screenshots:
all alignments, UTF-8 spans, soft wrapping and hard-newline byte offsets,
baseline padding, centring, native middle/end/clamped elision and StyledLabel
foreground geometry.
