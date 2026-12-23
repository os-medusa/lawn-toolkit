# Single-line input

Ported from Cutefish Toolkit `b7f50cfa`: `ui/editable_text`, `ui/text_field`, and
`ui/search_field`. The two icons in `assets/textinput` are the original
`data/icons/{search,clear}.svg`, distributed under the upstream BSD-3-Clause license.

The model keeps committed text separate from IME preedit. Public cursor offsets
are UTF-8 byte offsets; limits count UTF-16 units and clip inserted text at
grapheme boundaries. ICU4X dictionary and grapheme segmentation back the same
edit operations as SkUnicode. Typing groups into one undo step until navigation;
validation rolls back both text and undo history. Password mode uses one mask
per grapheme and does not expose the password as input-method text, clipboard
(including PRIMARY), or an accessibility value.

Use `TextFieldView` after calling `lawn_toolkit::ui::init(cx)`. A
`SearchField` creates the same native input view with the original glyphs,
margins and pill frame:

```rust,ignore
let field = cx.new(|cx| TextFieldView::new(TextField::new("hello"), window, cx));
let search = cx.new(|cx| SearchField::new("Search").into_view(window, cx));
// Put either entity into the parent as a GPUI child.
```

Use `TextFieldView::set_text` for programmatic changes to a live view. Observe
`TextFieldEvent::{Changed, Edited, Accepted, EditingFinished}`. The `field`
model in the view exposes style settings, validation, selection and text;
call `cx.notify()` after changing styles. Search clear is a programmatic text
change, not a typing edit. GPUI paints the shaped line and selection; there is
no replacement painter.

## Scope and differences

This page describes the **single-line** fields. See [TextArea](text-area.md) for multiline editing. Cutefish's popup context menu, input
purpose/hint flags, drag selection beyond the view bounds, and full touch
selection handles are not implemented. Native text services control composition;
the GPUI adapter exposes its virtual composing range in UTF-16. Platform/font
dependent baseline, bidirectional selection geometry and font hinting are GPUI's,
not Skia's. Long placeholders are clipped, not explicitly elided by a Skia
paragraph.
