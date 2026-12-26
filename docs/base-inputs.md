# Editors: gpui-base owns the text

Initialize Lawn with `lawn_toolkit::ui::init(cx)` once at application startup.
Do not call `gpui_base::init` from a window or a widget and do not rebind
editing keys. Use the same `gpui-fast` runtime as the toolkit.

| Need | GPUI API (`lawn_toolkit::ui::input`) |
| --- | --- |
| Ordinary single-line field | `InputState` and `FieldFrame::input` |
| Search with Cutefish magnifier / clear affordance | `InputState` and `FieldFrame::search` |
| Inline tab title | `InputState` and `FieldFrame::inline` |
| Multiline editor | `TextareaState` and `FieldFrame::textarea` with optional `viewport_height` |
| Unstyled / custom presentation | The actual Base `Input`, `Textarea`, `Editor` and their state types |
| Number / segmented time | Base `NumberInput` with `InputState`; `TimeField` with `TimeFieldState`. These are re-exports, not new Lawn controls. |

A field frame takes an **existing** editor entity. It doesn't maintain another
copy of its text, a second history or a second focus handle. Give an editor one
mounted frame per window. Subscribe to `InputEvent` on the editor for changes,
submission and blur. `InputEditsEvent` supplies the actual edit batch when a
subscriber needs exact edits. `set_value` replaces programmatically without a
Change event and clears history. The search clear button, in contrast, is a
user edit: it emits a change and remains undoable. No timers in the frame.

```rust
use gpui::AppContext;
use lawn_toolkit::ui::input::{FieldFrame, InputEvent, InputState};

let query = cx.new(|cx| InputState::new(window, cx).placeholder("Search apps"));
let field = cx.new(|cx| FieldFrame::search(&query, "Search apps", cx));
let changed = cx.subscribe(&query, |this, query, event: &InputEvent, cx| {
    if matches!(event, InputEvent::Change) {
        this.filter(query.read(cx).value().as_ref(), cx);
    }
});
// Retain field and changed in the owner; render field.clone().
```

Use the Base API at the right level: `InputState::validate` rejects invalid
edits; `InputState::min/max/step` configures stepping for `NumberInput`, not
generic authorization or final-value validation. Configure `TextareaState`
for lines/wrapping. A time field uses a clock and segments, not text parsing
on every render. The toolkit does not install another engine for these controls.

**Native boundaries.** Base owns the platform input handler, marked text,
native UTF-16 conversion, selection, history, keyboard edits and the ordinary
clipboard. `FieldFrame` adds the Linux/FreeBSD primary-selection gesture and
uses the existing Lawn Menu for the Base editor's menu request. It dispatches
actions to that exact editor, not to whichever window happens to be focused.
Popup lifecycle remains in Lawn. Undo/Redo on the menu are available while
editable; Base 1.1 doesn't expose history availability. Empty stacks do nothing.
Applications supplying their own native menu may use the unstyled Base editor
and `on_context_menu`. The Lawn frame owns its own menu callback, styling and
editor accessibility projection.

**Do not move credentials or special platform handlers to this generic path.**
An ordinary Base masked field is not Lawn's private-input policy: it still
registers an IME handler, returns a redacted string and exposes its length.
Use the existing `text_field::{TextField,EchoMode}` +
`text_field_view::TextFieldView` for passwords, sensitive input hints, custom
clipboard/IME policy, and flows that depend on the retained native touch menu.
This path suppresses surrounding text and copy/cut according to those
settings. The editable native ComboBox and its lifecycle also stay separate.
The specialized native `TextArea` remains for Cutefish-specific wrap modes,
touch/scroll integration or selected-text drawing not provided by Base.
No claim of pixel equivalence or live Wayland verification for the new path.
