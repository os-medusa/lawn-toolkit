# Tooltip contents

`ui::tooltip::TooltipContent` is a passive named view for an existing
tooltip host. The appearance matches the existing native Lawn Dock
tooltip: padding from the large spacing token, medium radius, second
background, and the original Lawn Label renderer.

```rust
use gpui::{AppContext, StatefulInteractiveElement};
use lawn_toolkit::ui::tooltip::TooltipContent;
target.tooltip(move |_, cx| cx.new(|_| TooltipContent::new(label.clone())).into());
```

The GPUI or native Wayland host still owns tooltip show/hide timing,
pointer and keyboard behavior, surface and position. The content
does not create a second overlay, focus trap, layer or timer.

gpui-base 1.1.0's passive Tooltip renders an unnamed Tooltip role and
does not expose an accessible label setter. The real AccessKit tree
of the direct adaptation contained no tooltip text. For now this
adapter uses a named GPUI Tooltip role directly, rather than introducing
nested or unnamed semantics. The original Dock style and host remain
unchanged; consumers can adopt this shared content separately.
