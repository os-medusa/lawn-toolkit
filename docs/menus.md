# Menus and combo boxes

Port of Cutefish Toolkit `ui/{menu,combo_box,row_combo_box,drop_down_popup}` at
`b7f50cfaec9c6a78c5591e34afbeadcead5c2765`. Use `ui::init` before opening
windows. Mount an entity in the normal view tree: a closed Menu or DropDownPopup
occupies no layout space. A ComboBox/RowComboBox owns its list automatically.

```rust,ignore
let choices = cx.new(|_| ComboBox::new(vec!["Light".into(), "Dark".into()]));
// Later, from a window handler:
choices.update(cx, |box_, cx| {
    box_.set_current_index(1, window, cx); // silent, no on_activated
    cx.notify();
});

let menu = cx.new(|_| {
    let mut m = Menu::new();
    m.add_item("Open", open_document, "Ctrl+O"); // shortcut is display-only
    m.add_separator();
    m.add_submenu("Recent").add_item("Notes", open_notes, "");
    m
});
// Mount menu.clone() once. Position is in the host window's logical pixels.
menu.update(cx, |menu, cx| menu.popup(position, window, cx));
```

- Desktop arrow keys wrap past disabled, hidden and separator rows. Right/Left
  move into/out of submenus. Choosing an enabled item closes the chain before
  running its action.
- Drop-down arrows stop at the ends. Typing searches item prefixes; repeated
  ASCII letters cycle, and one second without typing resets the prefix.
  Keyboard opening highlights the checked row; pointer opening does not.
- ComboBox edit mode reuses the toolkit TextFieldView and its native GPUI input
  handler. Completion keeps the typed prefix's spelling and selects the suffix
  of the first shortest ICU-folded UTF-16 prefix match. Return accepts a name
  without firing the list's activation callback.
- RowComboBox is the flat, hover-filled version. It accepts -1 for no selection
  and allows a display-label override independent of the item.
- DropDownPopup retains its GPUI content entity across open/close. Use
  set_focusable_content to let it take focus and process Escape first. If no
  size callback is supplied, GPUI measures the actual child.
- Presentation is shared in `ui::popup_host`. Explicit window-local
  overlays use **gpui-base Positioner**; an already measured exact local
  overlay can use `deferred_exact_popup` without another positioning pass.
  Existing beyond-window Menu/DropDownPopup keep GPUI Fast's native
  anchored/attach and deferred/beyond_window route. A caller opting out with
  `popup_host::set_popups_beyond_window(false, cx)` uses the Base Positioner
  for those same retained views. See [popup integration boundary](popup-host.md).
  Desktop work-area constraints, touch grabs and behavior on a real
  external Wayland compositor still need system testing.
- `Menu::set_arrow(edge, target)`, `set_arrow_size(width, length)` and
  `set_continuous_corners(bool)` use the original BubbleShape, including its
  minimum edge length, filleted arrow and row/scrollbar margins. The target
  is in the parent window's logical coordinates. `popup_at` first clamps the
  menu's origin to its available area; the target is measured from that
  clamped origin. GPUI fills the resulting path via `Window::paint_path`.
  Regular DropDownPopup has **no arrow** in Cutefish; its gap extends above
  and below its rounded, integer-pixel anchor even when it flips.
- A desktop menu receiving a native phased long-press gesture scrolls within
  half a row (at most one quarter of the viewport) of the top/bottom edge.
  It waits 220ms, then scrolls 6.5 logical pixels every 45ms, stopping upon
  reaching the end, leaving the menu, release, or cancellation. Drop-down
  menus, ordinary mouse hover, and wheel gestures do not start the timer.
  This does not synthesize Wayland cross-surface touch capture.
- `ui::popup_glass::popup_glass` supplies Cutefish's exact material for
  hosts that own a separately configurable compositor popup surface.
  `PopupGlass::update` sends it only when supported and the theme changed.
  GPUI Fast 0.1.24 deferred popups offer no per-popup material/mask request,
  so these controls use the original **opaque** secondBackground fallback.
  Changing the parent window to `WindowBackgroundAppearance::Blurred` would
  blur a different surface and is intentionally not done.
- HeaderBackdrop needs the pixels of another scrolling view (and its blur
  pyramid), not the desktop behind a top-level window. GPUI Fast 0.1.24
  exposes no such backdrop sampler. No simulated tint/blur, headless
  compositor result, or live Wayland test is claimed. Global menu export is
  independent. The optional keyboard convention watcher lives in
  `ui::shortcut_convention`.

## Native long-press transfer

A host explicitly choosing a desktop context menu in response to a GPUI
`LongPressEvent::Started` can call `Menu::popup_from_long_press(event, window,
cx)`. The call opens the existing menu view, registers the menu with
GPUI's `capture_long_press`, and prevents the default so the native touch
recognizer emits movement and release phases for that contact. The existing
deferred popup remains part of the host's input/window tree. Moving into a
row highlights it (and can open a submenu); release selects a permitted
row, and cancellation never chooses one. The original edge timer can
scroll the rows beneath a held finger.

This is the part of Cutefish TouchSequence that enters and selects from the
menu. Call only when the host has chosen to give the gesture to that
menu, not for a source that must be able to switch the same contact back
to a drag or text selection if it moves away. GPUI Fast has no public API
to transfer an already claimed gesture to a different recognizer or a
separate OS window. Physical cross-surface input remains a platform test,
not something TestApp verifies.
