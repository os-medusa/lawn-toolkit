# Application utilities (base)

Port baseline: cutefishos/toolkit at `b7f50cfaec9c6a78c5591e34afbeadcead5c2765`. Modules live in `lawn_toolkit::base` and do not depend on the GUI renderer. This is a Linux Rust API, not a C++ ABI.

| Upstream module | Implementation and compatibility |
| --- | --- |
| geometry | Integer/fractional points, sizes, insets and half-open rectangles; scale/round/enclose/enclosed/nearest conversions and floating tolerances. Point, size and inset components are public fields. For rectangle operations whose signed C++ arithmetic would overflow, bounds changes saturate. Rust formats diagnostic strings. |
| region | Canonical banded union, intersection, difference and XOR; touch/coalesce, bounds, containment and translation. Same band scan, not a raster approximation. |
| transform | Row-vector affine matrices, exact supported quarter turns, lazy transform-type classification, ordered multiplication, inversion, integer/fractional mapping and enclosing regions. |
| byte_stream | Endianness and byte swaps use native Rust integers. Short reads set a sticky failure bit, including across seeks. |
| auto_reset, elapsed_timer, weak_ptr, signal | Scoped restoration/cleanup via Drop, monotonic Instant, Rc/Weak plus explicitly invalidatable generations, and snapshot signal dispatch with RAII subscriptions. A temporarily replaced variable is accessed through its guard. An invalid elapsed timer returns None rather than time from a platform epoch. A weak reference must be upgraded, and an already upgraded strong reference keeps the target alive. Callbacks use tuples for multiple arguments. |
| lru_cache | A linked hash map provides O(1) promotion and eviction; the port preserves per-value cost, zero-cost entries and the replacement-before-rejection rule. |
| hash, uuid | RustCrypto streaming SHA-1/SHA-256 file checksums, not a new digest implementation; finalizing consumes the stream. OS-random UUIDv4 generation is provided by uuid, with a strict 36-character or braced parse gate. |
| strings | ASCII matching/whitespace, split/section/join, radix and decimal conversions, UTF-8 validity and maximal-invalid-subpart replacement, UTF-16/32 and Latin-1, and hex. Native Rust Unicode tables and float formatting are used (not a promise of identical ICU/to_chars output in every toolchain). Splitting by an empty string returns individual raw bytes, including within UTF-8. Character setters and predicates use native Rust APIs. |
| url | Local file URL parsing, allowed hosts, escapes, query/fragment stripping and URI lists. Decoding returns bytes; local files use Unix PathBuf, including non-UTF-8 names. The optional encoding allow-list is ASCII. |
| command_line | Long/short options, attached/repeated values, grouped short flags, aliases, defaults, --, errors, help output and process/exit behavior. Names and arguments are UTF-8 strings; short-option grouping is character-based. |
| json | Ordered members and replacement in place, f64 and overflow/underflow conventions, missing index returns null, compact/indented spelling including empty containers. Explicit parse and serialize stacks; the original maximum nesting is 1024. String token escaping/decoding uses serde_json and the public API accepts valid UTF-8 text. |
| property_list | Bundle strings, booleans, arrays, dictionaries, other scalars; preserved dictionary order and first-match lookup. Binary bplist00 supports reference widths, extended lengths, Latin-1 and UTF-16, unknown/dangling member values and the depth (64) / expanded-value (2^20) limits. XML uses roxmltree with its structural validity checks, no external entity resolution and an additional node limit; malformed/trailing XML that the original skips is not a compatibility target. |
| file, paths | Safe temporary files/directories via tempfile; Linux passwd-based home, fixed search paths, last matching user-dirs setting and exact expansion, executable lookup, and symlink-preserving atomic replacement with fdatasync and preserved modes. `write_without_sigpipe` masks only the calling thread and returns an I/O error. Retaining the original config name/path avoids silently migrating user data. Temp constructors return Result and expose the native keep/file-descriptor/Write methods. |
| desktop_entry | `parse_in_language` handles groups, localized names and actions, escapes, visibility, TryExec, tokenization and argument-vector expansion (never invokes a shell). Call with an explicit session language. Implicit `displayLanguage()` still requires Settings/Locale. `current_desktops` preserves the upstream Cutefish name; pass `should_show_in(&["Lawn"])` for the new shell. Registry scanning and actual launch are separate modules. |

Run the base suites without a window system:

```sh
cargo test --locked --no-default-features --test base_geometry_test --test base_helpers_test --test base_documents_test --test base_desktop_entry_test
```

The suites exercise canonical regions against a separate pixel mask, matrix order/inversion, optional behavior, string and checksum vectors, reentrant subscriptions, CLI help/error output, ordered JSON with extreme numbers and deep nesting, binary/XML metadata, real symlinks/permissions, EPIPE, executable lookup and localized desktop entries. They are not a claim of full parity for the rest of the original base directory (event loop, directory watches, D-Bus, application registry, settings, ICU locale, process and services).
