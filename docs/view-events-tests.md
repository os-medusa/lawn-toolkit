# Views, event records and headless input

`ui::view::View` is a GPUI `Render` entity. Its immediate children are the same `Entity<View>` handles that its native element renders, in order. A weak upward link points at the parent's original property storage. There is no duplicate compositor tree, custom hit-testing algorithm or event loop. Mount existing GPUI widgets with `set_body`.

* Geometry, relative position, centre-based scale/translation math, preferred-size overrides, inherited enablement/visibility, ancestor text-layout settings and measurement stamps follow `ui/view.cpp`. `set_geometry` and `request_layout` notify GPUI; rectangular/radius clipping uses native overflow, and opacity uses the GPUI element style. Translations render normally. Setting an unsupported scale on an arbitrary subtree returns an error; only the geometry methods support its mathematical coordinate conversion. A caller must set explicit geometry on a named host; the normal GPUI layout continues to measure its body. Ancestor fields are not duplicated by children.
* Native focus handles, tab stops and focus/blur callbacks deliver keyboard vs mouse focus reasons. GPUI controls actual hit targets. Pointer positions are local to each view and a handler can consume or bubble the event. Key down/up preserve the toolkit's keysym constants for handled keys, UTF-8 text and modifier mask; GPUI does not expose evdev scancodes or all keysyms. Wheel/touchpad/paged deltas use GPUI units, converted to the toolkit's positive-down convention; the hardware's exact raw 120ths/timestamp are not available. Support varies by the selected native backend.
* GPUI recognizes raw taps and internally dispatches a down/up pair; the adapter tags them as touchscreen from the native input modality. GPUI-recognized long presses use actual hitboxes: SelectText sends a double left activation before the context click, and a HoldToDrag handler may consume the hold. GPUI pinch deltas accumulate to scale-from-begin. The hold/drag/select-text requests and the original distance/time values are represented, but do not install Cutefish's separate C++ gesture arbiter. Exact multi-contact rotation, inter-window touch menus/pickup, custom hold/drag arbitration, IME v3 content-hint negotiation and custom pointer artwork are not supplied by these adapters. GPUI-native text fields retain their normal platform input handlers.
* `ui::test_input` and `ui::test_driver` exist only with `gpui-test-support`. They operate on a GPUI TestAppWindow; no compositor credentials, external window/input injection service or wire test-driver protocol is provided. Driver queries use the actual mounted view entities (including hidden ones when `find_all` asks). Reach checks use GPUI's native hover state on the wrapped accepting views. There is no independent hit test for arbitrary external overlays. TestInput exposes raw mouse/key/touch/scroll, native test resize and frame readback only where the selected renderer supports it. `present_frame` propagates backend errors rather than manufacturing an image.
* Named driver actions include showing/counting/finding views, frames, querying focus, clicking, scrolling, tapping with the test clock, typing, reading mounted labels/toggles/fields, dragging a real Slider and clicking a real SegmentedControl. Roles and labels inside an arbitrary opaque host view cannot be guessed. Application-window management, compositor configure-bounds negotiation, buffer-age/damage verification, external MIME drag/drop, compositor surface probing, and menu/dialog registry integration remain separate.

A custom editor can bind an existing GPUI `EntityInputHandler` to the focus of
a Lawn `View` with `set_text_input_client(editor, snapshot, window, cx)`.
GPUI dispatches IME commits, marked text, ranges and selection directly to that
editor; Lawn does not maintain a second text buffer. `text_input_state`
exposes the original byte-indexed snapshot. `update_text_input` notifies the
native input method when that snapshot changes. `request_virtual_keyboard`
and `dismiss_virtual_keyboard` use GPUI's platform APIs and do not steal
focus. A positive result means a request was issued, not that the compositor
provided a keyboard. Generic clients own the surrounding-text policy; the
single-line field reuses upstream's 4000-byte helper and does not expose
password-echo, disabled, or read-only content.

`TextFieldView::set_input_purpose` and `set_input_hints` retain the original
values for application code. `NativeTextHints::from_upstream` reports which
hints GPUI cannot express. Native assistance can request sentence/word/all
capitalization and the combined suggestions/spellcheck setting. A request for
only one of the latter does not silently enable the other. There is no GPUI
purpose selector for a digits, number, email, URL or secure keyboard, forced
lowercase/Latin layout, or a matching multiline hint; no unrelated return
key or autocorrection is requested. Hidden/sensitive inputs disable optional
assistance. A field requesting password purpose or sensitive/hidden hints uses
the existing raw-key path rather than exposing surrounding text to an IME that
cannot honor those flags. Candidate bounds use the latest shaped GPUI line; no independent
software keyboard, gesture recognizer or text renderer is introduced.
