# TextField and TextArea editing menu

Ported from Cutefish ui/text_field.cpp, ui/text_area.cpp and ui/touch.cpp
at b7f50cfaec9c6a78c5591e34afbeadcead5c2765. The existing GPUI TextFieldView
serves both single-line fields and multiline areas.

- Right mouse press focuses the field and opens its real retained Menu,
  without moving the caret or clearing the selection. Rows, separator
  order, visibility, and enabled state use the original conditions.
  Labels use the existing toolkit translation domain. Read-only fields
  omit editing rows. Password copy/cut are disabled and the actual
  underlying action checks still protect clipboard access. The original
  Paste menu row does not pre-read the clipboard or depend on its current
  contents. The same guarded edit operations handle the Ctrl shortcuts
  and menu activation, including change/edited notifications.
- The owning field's selection remains active while its native popup
  owns focus; it is not treated as editing finished. Actual caret and
  input-handler focus remain native GPUI state.
- A GPUI LongPressEvent from the real field selects the word before
  showing the menu. The field initially owns the captured gesture.
  Moving far enough into a real menu row transfers that same GPUI
  gesture to the menu, which can activate on release. A horizontal
  slide along the frame margin or away from the menu instead extends
  the original word selection, then opens the editing menu on release.
  There are no simulated mouse clicks. Cancel never chooses a row or
  opens a new menu. Password double-click selects the entire value,
  following its original granularity.
- During drag the field's native event listener keeps receiving motion
  outside its original hitbox until the mouse-up/out listener releases.
  TextArea's triple-click starts on a paragraph; extended drag uses
  the actual offset rather than snapping to subsequent paragraphs.
  For a constrained multiline viewport, the existing native scroll
  state advances half the distance beyond the viewport edge every
  30ms, and the caret selection is extended against the moved layout.
  A native ancestor ScrollView's own scroll handle is not exposed to
  this view: the original enclosing-view auto-scroll remains partial.
- Real cross-platform compositor touch delivery, virtual keyboards,
  and every ancestor-scroll composition still need native system tests.
  These are not replaced by an imitation OS popup or custom text
  renderer. Existing GPUI input/clipboard/IME transport is unchanged.

`gpui_editing_menu_test.rs` covers the original selection/visibility
and activation behavior, raw GPUI touch phases, and internal multiline
selection across the viewport. Run it under the consolidated GPUI test
feature.

Native nearest Lawn ScrollView selection autoscroll is described and tested in [selection ancestor scrolling](selection-ancestor-scroll.md).
