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
- Placement is GPUI Fast 0.1.24's anchored/attach and
  deferred/beyond_window. Hosts without outside-window presentation use
  GPUI's in-window fallback. Desktop work-area constraints, touch grabs, and
  behavior on a real external Wayland compositor need system testing.
- Popups use Cutefish's opaque secondBackground fallback. No artificial blur
  or private compositor protocol. Bubble arrow geometry/corner masks, touch
  edge auto-scroll, global menu bar export, and the keyboard D-Bus convention
  watcher are not provided by this module.
