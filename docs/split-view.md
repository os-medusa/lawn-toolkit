# Resizable split views

`ui::resizable` supplies Lawn-styled horizontal and vertical Base
ResizablePanelGroup constructors. The companion `resizable_panel` and
`ResizableState` are the original gpui-base types, not copies.

```rust
use gpui::{Styled, ParentElement, px};
use lawn_toolkit::ui::resizable::{h_resizable, resizable_panel, ResizableState};
let split = h_resizable("file-browser")
    .with_state(&layout_state)
    .child(
        resizable_panel().size(px(220.))
            .size_range(px(140.)..px(350.))
            .fixed()
            .child(sidebar),
    )
    .child(resizable_panel().size_range(px(160.)..px(1000.)).child(content));
```

The application may retain an Entity of `ResizableState::default()` and
pass it using `with_state`, or allow Base's keyed local state to manage
the split. Base owns all panel sizing and pointer dragging, including the
full drag band. Lawn's renderer only paints a thin device-pixel separator
and a theme-colored hover/active line. It adds no drag handler or global
theme. A fixed-width panel can still be dragged but retains its chosen
width when the container changes.

Use Base's `on_resize` completion callback and programmatic
`ResizableState::resize_panel` for application-level controls. Base's
divider itself is currently pointer-operated; expose accessible keyboard
resize commands in callers that need them. The public `sizes()` reports
actual current sizes, including stretching when a pane is hidden; do not
blindly persist stretched sizes as the user's preferred visible split.

This is a new multi-pane layout option, not a replacement for
`SidebarDivider`: the old single edge's double-click reset, immediate
pointer capture, host-owned width, and Resized/Finished contract are
unchanged. It does not implement system Dock behavior or replace native
Wayland popup/scroll code.
