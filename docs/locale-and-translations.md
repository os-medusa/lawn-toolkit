# Locale, sorting and translation

Port of Cutefish Toolkit's `base/{locale,collator,i18n,session_language}` and
`ui/translation` at `b7f50cfaec9c6a78c5591e34afbeadcead5c2765`.

- `Locale::new("en_SG")`, `Locale::system()` and `Locale::regional(...)`
  preserve the distinction between messages, time, numeric and collation
  categories. On GNU/Linux, the C library checks whether each requested
  locale is installed. Numbers and collation use ICU4X's compiled data.
  `format_fixed` follows the original explicit half-away rounding; maximum
  precision in the Rust interface is a `u16`.
- Enable **`native-locale`** for the date/time format-string API, localized
  byte-size units, day/month/week names, measurement/temperature preferences,
  country/language display names and timezone descriptions. Install the ICU4C
  development package and pkg-config (Debian: `libicu-dev pkg-config`). A small
  Rust-only path crate links the versioned ICU C ABI. The ordinary build and
  renderer-free tests do not require these development packages. Native
  formatting is tested against **all 209** original reference outputs on ICU
  76.1; as in Cutefish, installed CLDR data can change outputs across versions.
- `Collator::new(&locale)` supports copy-on-options-change, secondary strength,
  shifted punctuation, numeric sorting and ICU-generated sort keys. All nine
  original collation cases are covered. Keys reflect the linked ICU4X
  data/version; don't persist or mix keys across versions/engines.
- GNU/Linux uses real glibc gettext. `base::i18n` exposes the default domain,
  explicit domains, contexts, plurals and named arguments. `ui::translation`
  intentionally looks in **cutefish-toolkit**, not the application's domain.
  The unmodified PO/POT files are in `po/`; run
  `DESTDIR=/staging PREFIX=/usr scripts/install-translations.sh` using GNU
  `msgfmt`. The default lookup directory is `/usr/share/locale`; override at
  compile time with `LAWN_LOCALE_DIR` or call `bind_domain_at` at startup.
  Non-glibc platforms currently preserve the source string, not catalog lookup.
- `SessionLanguage::refresh` receives the service's property reply and
  rereads its preferences file. The application wires its D-Bus subscription;
  this module does not start one. A region-only update still notifies.
  `apply_to` updates an explicit environment (e.g. that of a future child),
  without mutating the process environment in a multithreaded GUI. The
  process-global variant is **unsafe** and requires exclusive access to
  environment and libc locale. Applications should set locale before starting
  threads. Preferences use the simple scalar keys in the original [Region]
  group; arbitrary typed/escaped settings values are not decoded here.
