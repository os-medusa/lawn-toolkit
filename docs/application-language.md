# Following the session's language on Linux

The toolkit still uses the upstream `cutefish-toolkit` gettext domain. GPUI
`ui::init` binds it but does **not** change another application's default
domain. `ApplicationLanguage::initialize_process_locale()` is available for
a single-threaded startup before initializing GPUI; it calls libc as the
original did. Calling it in a live multi-threaded process is unsafe.

Enable `dbus` for the native watch. On a live Linux GPUI session reporting WAYLAND_DISPLAY, `ui::init` starts it automatically. In an explicitly managed session applications can
await `SessionLanguageWatch::new(&connection)` once and hand the result to
`ApplicationLanguage::follow(watch, cx)`. Keep the returned GPUI task alive.
There is no initial property request. The original language service signals
`languageChanged` at `/org/cutefish/Services/Language`; the watcher then
queries its `environment` variant and decodes the enclosed string map. A
new signal supersedes a pending request. On reply, even on a property error,
the application rereads the regional preferences file. One meaningful
change updates locale state and text locale, notifies the generation
observer and redraws all windows; duplicate replies do not. The bus worker
never touches the GPUI context. A non-GUI host can await `watch.next()`
and pass `reply.as_ref().ok()` to `ApplicationLanguage::refresh`.

Live environment updates are applied to the toolkit and to commands passed
through `configure_child`. They do not overwrite `std::env`, libc's
process-wide locale or unrelated libraries' settings while GPUI has workers
running. Locale categories are computed with the submitted LC_ALL,
per-category variable and LANG precedence, using an independent glibc
locale handle where supported. An unavailable libc locale falls back to C.
Gettext's per-process LANGUAGE choice has no argument for a separate
environment. For live, application-specific language changes, the Rust
`tr::MoTranslator` reader opens the *same* bound GNU MO files and uses their contextual
messages and plural formulas; programs using just the base API continue to use libc
gettext until an application-scoped session is installed. The graphical
initializer applies the captured locale to the toolkit before the first
frame, without changing libc globals. Rust's catalog search accepts usual POSIX language, region, codeset,
modifier and colon-separated LANGUAGE preferences; GNU environment aliases,
arbitrary legacy filenames, locale archives and every historical catalog
encoding are not promised. Catalog misses fall back through the requested
languages then to the source message, never to a stale previous language.
One active application's language model per process is supported, as in the
original singleton. Catalogs may be installed with `scripts/install-translations.sh`.

## Native text API additions

`ui::line_break_unicode::{apply_utf8,apply_utf16}` implement the original
SkUnicode adapter's *custom* part: replace internal soft break flags with
Cutefish's pair table, leave hard breaks/endpoints alone, and avoid
inventing a byte boundary inside a supplementary code point. Other services
(such as bidi and grapheme shaping) remain native rather than emulating Skia.

On Linux `FontConfiguration::families` ports the actual Fontconfig listing,
excluding whole variable patterns, retaining same-language subfamily names,
deduplicating foundries case-insensitively and adding generic Serif, Sans
Serif and Monospace with pitch flags. `glyph_run::FileFontMetrics` reads a
matched or explicit face and uses the original hhea/OS2/underline fixed-point
and integer rounding. `horizontal_advance_f` reads nominal glyph advances,
as the source metrics API does, not the width of a shaped string. Native
GPUI paints the actual glyphs. Static faces and TTC indices are supported;
named variable instances with an axis tuple return None rather than silently
measuring the default instance. Differences from a system-installed face
or a different font revision are possible. `text_layout::FontSpec` is the
same type as `glyph_run::FontSpec`.

For a locale-specific fallback selection, pass the session's current
`ApplicationLanguage::text()` context, contents and base descriptor to
`TextContext::native_fallback_for`; hand its return value to
`TextLayout::set_native_font` or to an ordinary GPUI TextRun. This sets the
real public GPUI font fallback list for uncovered scalars, rather than loading
every Fontconfig family. Recompute after a language/font change. Plain
widgets that do not request an explicit descriptor retain their native
platform defaults; the toolkit cannot change GPUI's renderer-wide locale.

`FontConfiguration::initialize_process_configuration` is a separate **unsafe
startup-only** choice for an application requiring the original Fontconfig
behavior: after `set_text_configuration_file`, before creating workers or
GPUI, it disables home-based Fontconfig configuration, loads system+provided
rules and makes the resulting native configuration current. This changes
the entire process. Default `FontConfiguration::load` and
`FontConfiguration::with_file` are isolated and do not do this. Other
libraries that bypass Fontconfig to inventory fonts need not share its global
configuration. See the [Fontconfig developer reference](https://fontconfig.pages.freedesktop.org/fontconfig/fontconfig-devel/).

`TextContext::style` resolves the theme size/family and preserves upstream
Inter tracking and its 20 px cut-over to Inter Display. `ContextStyle::layout`
applies the resolved native descriptor, weight, colour, size, and tracking to
GPUI-shaped paragraphs; `native_font` exposes just the family/weight part.
