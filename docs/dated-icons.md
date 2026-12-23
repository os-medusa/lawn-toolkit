# Calendar icons

As in the original toolkit, a themed drawing can supply a corresponding
`directory@dated/filename.svg`. Its `weekday`, `day`, and optional
`day-alone` rectangles describe text slots, not visible decorations.
`render_dated` renders the actual labels with resvg, retaining the original
weights, tracking, fit, 4× optical balance and whole-pixel baselines.
For small icons (under 32 logical or 48 device pixels) only the day is used
if its optional slot exists. Japanese-region weekday ink follows the day.
Results depend on the installed sans-serif font; resvg's metrics and
rasterization can differ from the original SkParagraph.

With the existing `native-locale` feature, theme icons use the toolkit's
current local date and ICU weekday. GPUI's native asset cache keys the
drawing by label, size and SVG stamp. A new day is picked up on the next
render, not by a separate midnight timer. Without this feature the normal
static icon remains, and a caller may provide localized labels explicitly.
