# TextArea, StyledLabel and text layout

Ported from `src/ui/{text_area,styled_label,text_lines,line_breaks,surrounding_text,shortcut_convention}` in Cutefish Toolkit at `b7f50cfaec9c6a78c5591e34afbeadcead5c2765`.
GPUI Fast 0.1.24 owns text shaping, painting and platform input. No Skia port
or second font renderer is linked.

```rust
use lawn_toolkit::ui::text_area::{TextArea, WrapMode};
let area = cx.new(|cx| {
    let mut editor = TextArea::new("First line\nSecond line");
    editor.style.wrap = WrapMode::WordWrap;  // default
    editor.field.placeholder = "Notes".into();
    editor.into_view(window, cx)
});
```

Use `TextFieldEvent::Changed` to observe document edits. `set_text` on the
live view resets the history; selection and navigation are UTF-8 byte offsets.
The input handler reports UTF-16 positions to GPUI and does not expose
preedit as committed text. Clipboard paste removes CR and retains LF. Read-only
areas remain selectable and copyable. Double-click selects a word; triple-click
selects the hard paragraph. A middle click pastes the Linux primary selection
at the pointer. Home/End and Up/Down follow visual wrapped lines; Ctrl+Home/End
use document bounds. Tab is not consumed by the area.

The default padding is six logical pixels per side. Auto-sized editors measure
their wrapped height; set `style.viewport_height` for a constrained scrolling
editor. Frame visibility, font family/size/weight and normal/selected colours
are on `field`. Alignment, persistent selection and vertical centering are on
`style`. `StyledLabel` layers the native Label with the requested style colour
one logical pixel down (raised) or up (sunken). The front label determines layout.

## Parity boundaries

- Line-break opportunities use the original tailored pair table and number
  state machine (including punctuation, Korean words, emoji and whitespace),
  validated against all the upstream reference cases. Metrics and glyph
  placement come from GPUI. Skia's specific 26.6 truncation, right-bearing
  correction, per-glyph subpixel modes and glyph ink bounds are not reproduced.
  Bidirectional caret geometry follows GPUI's native shaping APIs.
- `surrounding_text` provides the original bounded Wayland text-input-v3
  slice. The GPUI input handler answers the UTF-16 range requested by GPUI;
  the compositor protocol itself belongs to the GPUI backend.
- Neither the original right-click editing menu nor timed drag-to-scroll
  outside an enclosing ScrollView is wired into this editor yet. No native
  IME purpose hint or OSK layout is set; no claim of physical Wayland IME
  or screen-reader verification is made.
- `ShortcutConvention` preserves initial Control mode and the last valid
  `org.cutefish.Keyboard1.shortcutConvention` property. Call `update` on
  successful queries / service changes. A live D-Bus watcher is not included;
  like upstream, the TextArea keyboard shortcuts themselves use Control.
