# ListView and CellLayout

`ListView<T>` uses the toolkit's GPUI ScrollView and two application closures:
`ListView::new(create_item, bind_item)`. The first makes a GPUI row entity;
the second updates an entity for a row index. A removed row goes into a
spare pool and is rebound as the viewport moves. The list doesn't allocate
one entity per record. `item_for_row` returns an entity only for an on-screen
row; `reload` flags those rows for rebinding on the next layout. The native
viewport uses the original fixed row height (32 px by default), spacing and
margins. Height changes preserve the fractional row at the top. Programmatic
changes are applied on the next draw; call `cx.notify()` in an entity update.
The model-only `ListGeometry` is available without GPUI. The same native
overscroll/elasticity differences as ScrollView apply.

`CellLayout::row()`, `column()`, and `grid(columns)` take visible `Cell`
children with `LayoutHints`, and can be nested. Negative hint dimensions
mean unset. The solver is translated from the original, not substituted
with flexbox. It uses the upstream width-dependent measurements, proportional
stretch/shrink, padding, whole-pixel placement and capped extents. `layout(size)`
returns a rectangle per visible cell and `None` for hidden ones. Measurements
are memoized during each solve; no stale model cache survives a change.

For GPUI, use `Cell::item(size_hint, hints).with_view(|window, cx| ...)`
to supply a real child element/entity and, for wrapping content,
`with_height_for_width(...)` to supply its measurement. `Cell::nested` hosts a
layout containing its own children. There is no global retained Cutefish View
tree in GPUI, so a generic child's implicit hint and height-for-width function
are supplied by the caller. These aren't guessed from its last frame. Mount the
layout entity into a sized parent; its renderer positions and sizes the child
containers at the solved rectangles and GPUI handles rendering and events.
