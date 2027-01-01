# Toolkit regression audit — 2026-12-31

Base: `304ccf47626c800d7a82bb7844cc6df1fe5983db` (main),
Rust 1.101.0, locked dependencies (GPUI Fast 0.1.24; Base 1.1.0),
Linux x86_64. No downstream packages or dependency versions changed.

## Reproduced and corrected in Toolkit

| Area | Reproduction and regression |
| --- | --- |
| EditableText | Inserting a base before a combining mark or removing a separator between regional indicators can merge graphemes. The caret must land on the new grapheme boundary; deletion and undo/redo work without leaving an interior caret. |
| Slider | Disable during a primary drag; pressing/releasing other buttons must not end or restart it, and disabling must cancel it without moving the value. Model and GPUI TestApp coverage. |
| WindowTabBar | An unrelated release must not consume a pending click or generate a move request. Additional presses cannot replace the original gesture. An external document reorder must preserve the dragged/detaching document's identity. Model and GPUI TestApp coverage. |
| AnimatedImage | Repeated `set_playing(true)` must not reset the clock, and seeking must not advance the new frame by old elapsed time. |
| ScrollBar / ScrollView | Losing overflow or hiding/disabling an axis cancels the drag; showing the bar again must not resurrect it. Non-primary mouse-up cannot complete a primary thumb drag. Model and GPUI TestApp coverage. |
| Editable ComboBox | Base's ancestor Confirm binding intercepted Enter before the raw text-field handler. Bind a focused Lawn text-field acceptance action in its own key context and dispatch through the existing native editor acceptance path. Confirm does not open the dropdown. Native editing menus own their navigation/acceptance, including inside a ComboBox. |

All regressions are tests of the retained model or the existing GPUI entry
point, not separate replacement widgets. The pristine no-default-features
suite passed 279 tests (2 explicit ignores). The pristine native GPUI suite
had 142 passes and **two failures**: button pairing and editable combo
acceptance.

## Upstream GPUI pointer pairing

The remaining stock GPUI button test
`gpui_button_contract_test::button_uses_base_key_phases_pointer_pairing_and_disabled_consumption`
fails specifically when a right-button release completes an outstanding
left-button press. GPUI Fast's stock `src/elements/div.rs` takes the pending
mouse down regardless of the release button; it then dispatches according to
the *down* button. This is below Base's Button (which delegates to GPUI's
native click event). The equivalent issue remains in upstream GPUI Fast
tag v0.1.25 (commit `d22aa8628a810f3c5ff0b4099abe9afc21c33ee2`).

`patches/gpui-fast-0.1.24-pointer-button-pairing.patch` is a narrowly scoped
upstream correction for the **exact** published crate. It preserves an
outstanding mouse down, only consumes its matching release, and clears any
captured event from an earlier dispatch that never bubbled. No Toolkit
wrapper synthesizes or duplicates clicks.

- Crate archive SHA256:
  `f7124dfc2d1ac20f672de5723b8bbe9d13e25e7c099854c80f9e8f9a86324c69`.
- Patch SHA256:
  `5cb2d1f02949f4ede434fd388858ca52745265d58b3354b1b7f625d9bb49ed58`.

The production registry pin and lockfile remain unchanged. A downstream
application would have to select an upstream fixed release or an explicitly
reviewed, pinned patch at its Cargo workspace root. Do not silently modify
Cargo's cache, ignore the failing test, or treat the local override as
production qualification. Physical Wayland/display-server behavior,
assistive technology and all consumer applications still require a
separate test; GPUI TestApp is a native input/layout harness, not a running
desktop session.

## Verified test results

| Test configuration | Passed | Failed | Ignored |
| --- | ---: | ---: | ---: |
| Pristine model / no default features | 279 | 0 | 2 |
| Pristine GPUI suite (native integration target only) | 142 | 2 | 0 |
| Corrected Toolkit, no default features | 287 | 0 | 2 |
| Corrected Toolkit, stock GPUI 0.1.24, all test targets with gpui-test-support | 449 | 1 | 2 |
| Same Toolkit source/tests, isolated exact GPUI 0.1.24 pointer-pairing patch | 450 | 0 | 2 |

The single stock failure is the upstream button pairing test above. It
passes with the patch, as do all 148 native tests, including nested editable
ComboBox context menus. There are eight new model and four new native
regression tests. Existing platform-specific ignores are preserved.

The patched run uses a disposable checkout and an independently extracted
crate; the patch was applied with zero fuzz and the resulting
`src/elements/div.rs` SHA256 is
`6a9f3a40b6e3ec937136ccd865af8d8c5f55f17aee7ac86dba2da21199ceb7aa`.
From a lockless checkout, first run `cargo generate-lockfile`.
Run the normal stock tests with
`cargo test --locked --no-fail-fast --features gpui-test-support -- --test-threads=1`.
For an isolated local proof, extract the checksum-verified crate outside
Cargo's cache, apply the patch with `patch --fuzz=0 -p1`, and run the same
suite in a disposable copy with Cargo's
`--config 'patch.crates-io.gpui-fast.path="/absolute/path/to/patched-crate"'`
override (omit `--locked` in that copy because the temporary lockfile
records the path). This is not a production dependency change.

## Follow-up: scroll input and gesture lifetime

The shipped Settings source at
`5b159c5f843d50af910a622ecc28854f0fa0c24f` uses two retained Toolkit
ScrollViews and a stock GPUI Fast Linux 0.1.24 registry dependency (Toolkit
pin `edbce85d17a9bae34b53ed2b3a364877daac7b46`). Static inspection of the
checksum-verified backend shows `SCROLL_LINES=3.0` and per-notch
`ScrollDelta::Lines` values already multiplied by that constant. It also
multiplies continuous values by 3 and dispatches them as Moved without
Started/Ended. These paths were reproduced at the native GPUI event boundary:

| Failure | Before | After |
| --- | --- | --- |
| One Wayland wheel notch | 135 px | 45 px |
| Already Shift-redirected horizontal notch | 0 px | 45 px |
| Two independent Moved events, first over left viewport, second over right | positions (20, 0) | positions (10, 10) |
| Outward unphased delta at top, one second later | −21.5686 px stranded | 0 px, idle |

The raw value120 Scroller also dropped a pre-redirected horizontal Shift
event. Fixes preserve the raw original model contract, translate GPUI lines
without a second notch multiplier (including fractional lines), and distinguish
an explicitly started native sequence from standalone Moved deltas. An
unphased event is applied once, bounded at its current viewport, and cannot
claim a lasting gesture or generate invented momentum. Real phased sequences
still retain their first owner, resample, coast and snap. The additional
zero-delta-start test verifies that a later sample can claim a sequence and
that a real Ended releases it.

The existing version-pinned GPUI **Linux** patch remains necessary to obtain
physical Wayland finger phases and correct (not 3x amplified) hardware pixel
deltas. Toolkit must not guess an inactivity timeout or divide events by
three: only the backend knows their origin. Settings and Launcher currently
resolve the stock Linux crate; Panel/Dock have their own path-patched GPUI
Linux dependencies. Downstream pin updates and live hardware qualification
are separate from these Toolkit tests.

Method: original backend source/locks, red-green GPUI TestApp regressions,
the systematic-debugging, GPUI events/testing and verification-before-
completion guidance. No live session or downstream application was changed.

Follow-up verification (Rust 1.101.0, same pinned dependency cohort):

- No-default-features: **288 passed**, 0 failed, 2 ignored.
- Stock GPUI: **455 passed**, 1 failed (the already known upstream Button
  pairing issue), 2 ignored. All 17 native Scroller tests pass.
- The same sources and tests with the isolated GPUI pointer-pairing patch:
  **456 passed**, 0 failed, 2 ignored (153 GPUI integration tests).

All four new native reproduction tests and the raw Shift-wheel model test
failed before the changes and passed after them. The explicit zero-delta
start/ended ownership case and fractional line/normalized value120 checks
also passed. No disabled test, changed production dependency, or runtime
hardware claim.
