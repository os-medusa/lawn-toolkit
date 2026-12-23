# Selection auto-scroll through a Lawn ScrollView

Cutefish Toolkit `b7f50cfa`, `src/ui/text_area.cpp`:
`enclosingScrollView`, `visibleRect`, `pointerMove`, `autoScroll`.
Ordinary single-line TextField does not perform this ancestor traversal.

- Native TextArea keeps receiving the drag through its existing pointer
  selection handler, remembers the last window-space pointer and runs
  the existing 30 ms timer.
- The source's visible rectangle is the nearest enclosing ScrollView's
  rectangle, not the entire TextArea's potentially much taller box.
  We propagate that existing native viewport's handle privately while
  GPUI prepaints the actual content subtree. Nested viewports therefore
  resolve to the innermost, without a second retained View hierarchy,
  guessed hit tests, or new public attachment APIs.
- At each tick, calculate the signed horizontal and vertical distance
  outside that rectangle. Move the enclosing viewport by half of each
  overhang, through the same native ScrollHandle and original Scroller
  state as a programmatic position change. This clamps to content
  extents and permitted axes, cancels the coast, and uses the existing
  whole-device-pixel content placement.
- The TextArea's hit-test row positions follow that device-pixel
  displacement immediately (including a horizontal scroll), before
  extending the selection under the stationary pointer. The next
  prepaint takes its geometry from native layout again. A nearest
  viewport at its limit does not fall through to a farther one or to
  the area's internal scrolling.
- Without an enclosing Lawn ScrollView, the existing internal
  TextArea vertical scroll still operates. Re-entering the visible
  rectangle (including its edge), release, blur or ended selection
  stops the timer, as in the original.

GPUI provides no public arbitrary Element parent walk. The bridge scopes
only the known Lawn ScrollView content prepaint, with weak motion state
and a window identity. It does not inspect or take over unrelated
GPUI `div().overflow_scroll()` containers, virtual lists, or detached
popup surfaces: those are not instances of the source's ScrollView.
