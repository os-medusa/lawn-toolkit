# Expandable settings sections

`ui::disclosure_section::DisclosureSection` is a native Lawn view for
advanced settings or other optional content. It uses gpui-base Accordion
for the semantic trigger and conditional mounting, with Lawn theme,
bundled chevrons and explicit focus restoration. It does not introduce
a new popup surface, install Base global key bindings or run a timer.

Create the content entity and the section entity in the owning GPUI view:

```rust
use lawn_toolkit::ui::{
    disclosure_section::DisclosureSection,
    label::Label,
};
let content = cx.new(|_| Label::new("Advanced option"));
let section = cx.new(|cx| DisclosureSection::new("Advanced settings", content, cx));
```

The section owns its open/closed state. Render its entity as a child.
Subscribe to `DisclosureChanged(bool)` for user actions; programmatic
`set_open(open, window, cx)` and `set_enabled(enabled, window, cx)` are
silent. Pointer, Enter and Space release activate the new section through
the single Base trigger. Closing from a focused descendant transfers
focus to the header before the content dispatch subtree is removed
(or blurs when that header is disabled). Disabling the header does not
destroy or disable currently open content. The content entity survives
collapse, while its visual subtree is unmounted.

The header provides a configurable heading level, accessible label,
expanded state and a named region while the panel is visible.
The component is immediate, without a reveal animation. Existing Lawn
Button, Checkbox and dialog keyboard behavior is not changed.
