# Font files and paragraph layout

The Linux-only `ui::font_file` module uses Fontconfig's own file scanner
and font sets. It returns per-face metadata, named instances, inclusive
Unicode coverage, the original upright/default weight selection and search
for matching installed files by PostScript name **and revision**. The
lookup reloads system font directories, rather than taking a cached copy.
`FontConfiguration` resolves locale-sensitive family aliases and builds a
fallback list. Its cache includes misses; the family list is deduplicated
in Fontconfig order. This works even with `--no-default-features`. Install
libfontconfig.so.1 (Fontconfig 2.12+ with FcFreeTypeQueryAll and
FcWeightToOpenTypeDouble); a missing library or an unsupported font returns
no matches rather than preventing all toolkit builds. Development headers
are not required for this runtime-loaded backend.

`ui::text_configuration::set_text_configuration_file` adds rules to **new
explicit FontConfiguration lookups**. It does not turn off a user's home
configuration or replace any process-global Fontconfig/GPUI handles by itself.
Applications that explicitly require upstream startup behavior may instead
call unsafe `FontConfiguration::initialize_process_configuration()` **before
worker threads and GPUI**. This disables home configs only if an override
file was configured and installs the rebuilt native Fontconfig handle. It
cannot replace a separately managed GPUI/Cosmic font database.
`ui::text_context` provides the original point/pixel rounding, hinting
threshold, default-family fallback and locale normalization. These aren't
promises to change GPUI's renderer-wide hinting, language or AA settings.

`FontConfiguration::families` returns the source's sorted, deduplicated names,
same-language subfamilies, generic Serif/Sans Serif/Monospace, and pitch.
`glyph_run::FileFontMetrics` reads a static TTF/OTF or TTC face and computes
source-compatible hhea/OS2/hmtx/post ascent, descent, leading, underline and
nominal scalar advances. Eight real DejaVu Sans Mono fixture rows (regular
and bold at four sizes, 95 characters each) match the original reference.
A named instance in a variable font is not forced to the default; it returns
None. Window glyph rendering still uses GPUI, not the file metrics code.

`TextContext::style` resolves the current theme family, size, weight and
colour; Inter tracking applies below 20 px, Inter Display above/at 20 px.
`ContextStyle::layout` applies the descriptor and tracking to native shaped
lines. To request a locale-aware native fallback for a particular text,
use `ApplicationLanguage::text().native_fallback_for(...)`, then
`TextLayout::set_native_font(Some(font))`. The host can recalculate this on
the single GPUI language-change notification; GPUI owns its global caches.

With the default GPUI feature, `register_font_file` registers actual font
bytes with the platform text system. `FontSample::load` resolves file
metadata and selects the registered family, weight and slant. `shape`,
`measure`, and `draw` explicitly reject uncovered characters and a shape
that substituted another family instead of using its glyphs. GPUI's public
API cannot force a particular file face if another installation has the
same family/style, or emit a missing-glyph box from that exact face.
An ambiguous face *within* a collection returns an error. The separate native [file glyph thumbnail](font-glyph-preview.md) draws
nominal file glyphs into a tightly cropped premultiplied bitmap using
Linux GPUI itself. It is not an offscreen Skia renderer. `font_fallback::resolved_typeface_for`
queries the actual GPUI native run font rather than assuming Fontconfig and
the active rendering backend chose the same file.

`ui::text_layout` implements caller-positioned lines over native GPUI
shaping. Set text, FontSpec, optional byte-addressed formatting ranges,
wrapping, tab distance and per-glyph letter spacing. In prepaint, call
`begin_layout(window)`, then `create_line(width, point, window)` until
it returns None, then `end_layout()`. Empty text has one empty line.
`draw(origin, window, cx)` paints the resulting native ShapedLines; use
`line_at`, `maximum_width`, `cursor_to_x` and `x_to_cursor` for geometry.
Styles overlap in original order (last matching entry wins). Tabs advance
from the start of each line, and rewinding layout reuses only matching
line widths. Native fallback, glyph IDs, color, underlining and kerning
stay with GPUI; the toolkit only adjusts positions for explicit spacing.
Widths, bidirectional caret behavior and line metrics may differ from the
Skia/FreeType source, especially with mixed-direction text, shaping across
tabs, or a different installed font. GPUI handles window scale; there is
no independent source-style scale/hinting override. GPUI paints colored
emoji with native colors independent of a text run's alpha, so the optional
source switch to *dim* emoji together with text has no direct equivalent.
An exact pixel match is not asserted.

```sh
cargo test --locked --no-default-features --test model_suite font_file_test::
cargo test --locked --features gpui-test-support --test gpui_suite gpui_text_layout_test::
cargo test --locked --features gallery-capture --test gpui_linux_font_smoke -- --include-ignored
```

The Fontconfig test uses an installed system font and checks both positive
metadata/identity and real fallback. Additional named upstream fixtures
need the distribution's Inter/CJK font packages. The headless GPUI tests
exercise the real toolkit layout, painting and hit-test API using GPUI's
test window; these are not a screen capture of a Linux compositor.

The last command is separate from the default GPUI test window. With the
Linux native platform and working Vulkan (including Mesa lavapipe), it checks
registered file selection/size, visual RTL caret positions, and actual WGPU
screenshot pixels for two styled ranges. Set `LAWN_TEXT_SCREENSHOT` to a PNG
path to retain the same capture. This tests rendering offscreen; it is not a
Wayland compositor test.

`vertical_metrics::FontTables` implements the original per-face ascent, descent,
x-height and cap-height rounding. Pass the effective fontconfig hint setting
and device scale to obtain the source’s 26.6 logical metrics; native GPUI
window metrics still reflect its chosen font and backend.
