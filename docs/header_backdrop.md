# HeaderBackdrop (partial)

The source, at b7f50cfaec9c6a78c5591e34afbeadcead5c2765, draws an overlay
of the scroll content itself, using a padded copy of that content, a
four-level blur pyramid, then a translucent tint and a separator.
It does not blur the desktop behind the top-level window.

`ui::header_backdrop::HeaderBackdrop` preserves the drawing inputs without
inventing a renderer. The model's `plan` resolves colors via the toolkit's
existing ColorProvider and returns the original fade, source size,
translation, clipped row interval, padded damage-watch rectangle and
cache identity, plus the separator thickness/alpha at the provided scale.
The host supplies the real scrolling content geometry and any actual
damage revision. The cache key describes a render cache but does not
contain a rendered image or set up a damage watch.

`native_support_for_scroll_view` takes the actual native ScrollView state.
An inactive bar needs no effect. When content should be blurred it returns
`BackdropUnavailable`: GPUI Fast 0.1.24 exposes no public sampler for the
drawn content of a sibling scrolling view. A whole-window
`WindowBackgroundAppearance::Blurred`, a tinted div, and a screenshot
are not equivalent. This module intentionally draws none of those.
Native live blur, cache invalidation through a renderer's damage watch,
and the upstream pixel/performance tests remain unsupported; we do not
report them as successful. The pure geometry/color tests cover the
original calculations for both edges, at 1.5x, and theme/cache changes.
