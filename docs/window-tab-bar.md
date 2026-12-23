# WindowTabBar

A GPUI Fast document strip from Cutefish’s `ui/window_tab_bar.{cpp,h}`.
Create `WindowTabBar::new()` in an entity, call `insert_tab(index, title)`,
and put the entity in the window. The default height is 30 px; track insets
and the 140–220 px default tab widths work as in the original. Set maximum
width to zero to allow unbounded expansion in the file manager. Configure
text, dark mode, pressed feedback, spring-load highlight and lone-tab dragging
with the model setters. Notify your entity after programmatic changes.

The app owns its documents. Subscribe to `WindowTabEvent` and handle
`CloseRequested`, `MoveRequested`, `RenameRequested`, `ContextMenuRequested`,
and `DetachRequested`. Left-click changes the selected index and emits
`CurrentChanged`; programmatic selection does not. Middle-click or the close
button requests a close but does not delete the document. After accepting a
move request call `move_tab(from, to)`. No add button is built into the source
strip; the editor puts its own button after `track_width()`.

The strip uses GPUI layout, shaping, pointer capture, the real TextFieldView
(input/Return/Escape/focus loss), a frame clock and the original close SVG.
Labels reserve the original 12/28 px margins, use middle elision and keep
their position when a close button appears. GPUI rasterizes its own rounded
rects and text; the result is not claimed to be pixel identical to Skia.

A horizontal drag beyond 8 logical pixels glides the surrounding tabs away;
the tab requests detachment when the pointer is more than 16 px outside
the top or bottom. On a crowded strip the wheel/trackpad scrolls either
axis, and a held tab within 24 px of an end autoscrolls. An incoming tab
makes room via `begin_incoming(title,x)`, `set_incoming_x`, `incoming_index`
and `end_incoming(dropped)`; accepting apps then call `insert_tab`. The ghost,
slot and landing animation use the source timing (150 ms, with 120 ms drag
lag). The index follows the dragged or edited document if another tab closes.

**Window-system boundary:** dragging and ghost rendering are implemented in
one strip; moving the real document between windows, opening a detached
window, and handling drag cancellation remain application responsibilities.
The GPUI Fast 0.1.24 `external_drag_payload` path is initiated via its own
native drag and does not expose Cutefish's custom typed data transfer for a
document tab. Its only external payload variant is Files. No foreign application is sent tab contents. This port does
not register cross-window transfers automatically, emulate a compositor
or add a file-based private drag protocol. Window-header move/maximize
gestures outside a tab are owned by the embedding header. The inline editor
keeps the native TextFieldView size within its clipped host; very wide custom
tabs do not expand the text field beyond its natural width. Touch-specific
hold-to-drag and perfect Skia clipping are not verified.
