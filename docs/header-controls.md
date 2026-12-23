# Header and sidebar controls

Port of the same-named files in Cutefish Toolkit b7f50cfa. Call
`ui::init(cx)` before creating GPUI views. Import each view from its module
under `lawn_toolkit::ui`.

- Create a `HeaderButton::new("menu", 32.)` or
  `RoundImageButton::new("search", 32.)` inside `cx.new`. Subscribe to
  `button::ButtonClicked`. The click is emitted only on release inside after
  a left press; checked and highlighted change appearance, not the value.
- `cx.new(|cx| NavigationButtons::new(cx))` creates the back/forward pair;
  subscribe to `back()` or `forward()` separately. `HeaderButtonGroup`
  exposes `add_button(name, glyph_size, cx)`. Update a button's visibility
  and call `cx.notify()` to collapse its share of the group.
- `cx.new(|cx| WindowHeader::new(40., cx))` places the three window controls
  at the start. Custom header tools may opt in to the source's eight-point
  drag threshold using `HeaderButton::set_in_window_header(true)`. Set content with
  `set_content_view(Some(content_entity.into()))`. On multi-window apps,
  install `set_on_close_requested` to implement the host's close policy.
  As in the source, the default close action quits a regular application;
  marking the header as a popup leaves closing to its owner.
- Use `SidebarDivider::new(minimum, maximum, default)` in a nine-point-wide
  strip centered on the sidebar edge. It emits `SidebarResize::Resized`
  during dragging and `Finished` on release or double-click. The parent
  applies the width, then calls `set_sidebar_width`, as in Cutefish.
- `header_glyph::embedded_glyph(name, logical_size)` returns raw, original
  SVG artwork including the small-chevron variants. No application asset
  source is required for these glyphs. File sources on `RoundImageButton`
  are untinted; named sources follow the current toolkit icon theme.

GPUI handles SVG rasterization, native image loading, the drag cursor, and
compositor move/minimize/maximize requests. The monochrome window-control
plate uses supported GPUI gradient/border/shadow primitives, not Cutefish's
per-device-pixel Skia optical bevel and additive dark rim. The standalone
window-control bitmap exporter is not included. GPUI's test window can check
layout and pointer delivery, but not the compositor's response to requests or
pixel equality with the Skia output.
