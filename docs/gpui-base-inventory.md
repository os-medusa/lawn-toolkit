# GPUI Base inventory and integration roadmap (1.1.0 / Fast 0.1.24)

> Historical compatibility audit of the original Lawn GUI API. The Base-first migration intentionally changes standard-control event semantics and names without preserving the old GUI API. See [current standard controls](base-controls.md), [inputs](base-inputs.md), [collections](base-collections.md), and [migration policy](base-first-migration.md). Previously recorded qualifications do not validate the new migration.

This is a compatibility inventory, not a claim that every upstream primitive
can be enabled. It covers the public component families exported by
`gpui-base` 1.1.0, including its plotting and behavior modules. The
[qualification guide](gpui-base-components.md) records the actual tests for
adopted components. No additional runtime or gpui-component is required.

| Upstream family | Lawn integration status and next condition |
| --- | --- |
| Popup, Positioner, deferred layers / beyond_window, FocusTrap, Popover | Qualified positioning/layer subset and native host adapter; keep Wayland ownership. Do not turn native windows into overlays. |
| Progress | Existing ProgressBar semantic wrapper; original animation and paint retained. |
| Accordion, Collapsible | DisclosureSection already provides controlled expansion, focus restoration and mounting. No second owner needed; evaluate Collapsible only for a distinct use case. |
| ColorSwatch, ColorPicker, HslaSliders | ColorPalette uses the standalone swatch. The full picker installs its own popup/input policy; native presentation, exact color and accessibility need separate qualification. |
| Table | Read-only DataTable semantics adopted. For editable/sortable/virtualized data tables, qualify a distinct caller model first. |
| Pagination | PaginationBar qualified, caller owns page selection. |
| NavStack | Immediate retained NavigationStack qualified; animated mode blocked by outgoing keyboard focus in a native test. |
| Resizable | SplitView qualified separately from legacy SidebarDivider. |
| Avatar | UserAvatar qualified for ready images; account_badge preserves the Panel's existing local file asset loader and color backing. |
| Tooltip | Shared native TooltipContent qualified; Base 1.1.0 tooltip has no public accessible-name setter. |
| Plot, scale, shape, PlotMotion | Sparkline uses fixed f64 scale and linear path; heavier charts, hover and cached tessellation only when a product needs them. |
| Button, Checkbox, Radio, RadioGroup, Switch, Toggle, ToggleGroup, Tabs, Link | Existing controls have different input/activation/focus semantics. Keep the original owners; new controls may use a documented Base behavior individually. |
| Slider, ValueMapping | Existing Lawn slider supports f64/descending ranges and its own snap/drag policy. Do not silently change precision. Pure helpers are candidates only with proven numerical equivalence. |
| Calendar, DatePicker | Calendar keyboard selection tested, but focused-day projection unavailable to styling/a11y. DatePicker also needs popup lifecycle qualification. |
| Input, Editor, Textarea, NumberInput, TimeField, OTP | Preserve existing text and IME owners. Isolated input initialization is not exposed in 1.1.0; NumberInput and TimeField have private module initialization. Standalone OTP is a separate product/security scenario, not a replacement for passwords. |
| Select, Combobox | Native Lawn ComboBox/RowComboBox and menu surface kept. |
| Dialog, AlertDialog, Sheet, HoverCard | Separate surface policy and lifetime review required. Do not replace native DialogWindow or native popups with these overlays as a visual shortcut. |
| Toast, ToastManager, ToastStack | Existing timing, overflow and accessible purpose differ. Retain Lawn lifecycle. |
| Tree, VirtualList, selection | Base Tree is a separate virtualized view; no automatic replacement of Lawn ListView. Native GPUI probe reproduced unstable row identity and incomplete disabled/active-descendant semantics; defer the adapter (details below). |
| Toolbar, ToolbarGroup | Existing HeaderButtonGroup uses passive ToolbarGroup semantics with original paint and button owners; whole-toolbar arrow navigation remains gated by native focus isolation (source audit below). |
| GridLayout, GridItem, GridArea | Interactive persisted drag/resize grid, not a substitute for CellLayout's intrinsic row/column/grid measurement. Keyboard initialization is private in pinned release. Candidate only for a real editable dashboard. |
| Dock module | In-window pane docking/tab-area infrastructure, not Lawn Dock's Wayland layer-shell, foreign window and launcher integration. No system-shell behavior is implied by the name. |
| Questionnaire | New form workflow family; no existing Lawn equivalent requiring migration. Qualify when a concrete screen needs it. |
| History, UndoHistory, TextSelection, SelectableText, Text and Markdown | Existing text editing/undo snapshot, clipboard, selection owner and interaction contracts remain. A passive viewer for a separate product is a possible distinct use case; do not install a second global selection layer. |
| Scrollbar, ScrollBounce, AutoScroll, overscroll/scroll masks | Original Scroller/ScrollView/ScrollBar pipeline retained. Avoid competing axis/gesture ownership. |
| Motion, animation, reduce motion | New Base primitives may use their own motion in qualified isolated controls. Existing Lawn animations retain timing, f64 geometry and the original reduced-motion policy. |
| Root, GlobalState, layout direction, Theme, theme_tokens | No wholesale global init or parallel theme. Use the existing Lawn theme and only isolated public primitives as qualified. |
| TestSupportExt, TestTextExt, measurement, generic geometry/style traits and actions | Infrastructure; use only if relevant to a concrete implementation with native tests. Do not present hidden or private API as a stable product integration. |

## Source audit: keyboard and focus boundaries

These are source-level constraints of pinned 1.1.0 / Fast 0.1.24, not
claims of a reproduced hardware failure.

* `number_input.rs`, `time_field.rs`, and `input/mod.rs`: module
  initialization is `pub(crate)`. `lib.rs::init` also initializes
  popover, dialog, focus trap, root, text and other global facilities. Do
  not call it for one input. The public pure `step_value` helper can be
  investigated separately from replacing the editor.
* `toolbar.rs::move_focus` walks window-wide tab stops with
  `focus_next/focus_prev`, performing each focus change before deciding
  whether the result is in the toolbar. Fast `window.rs::focus` ends
  composition when changing native views, sets focus, synchronizes native
  focus, clears pending keystrokes and refreshes. Traversal therefore needs
  a constrained-focus API or proof that no outside target is visited before
  enabling a mixed native toolbar. Passive ToolbarGroup has no such owner.
* `tree.rs::TreeState::render` uses the visible index as the row id,
  projects selected/expanded, and removes handlers from disabled entries.
  It does not explicitly project disabled state on the TreeItem role or
  active descendant on the focused Tree root in this code. Multiple
  selection can survive collapse; the visible selected indices omit hidden
  rows. A file manager must define hidden selection and stable item identity
  before attaching real actions. No migration based solely on the model
  tests.
* `grid_layout/mod.rs::init` binds move/resize and Tab/Escape actions using
  private initialization. Its persistent cell layout is intentionally
  distinct from the existing passive intrinsic sizing and allocation.

## Native Tree qualification result

A standalone GPUI TestApp probe used the exact pinned Tree, initialized only
Tree's test keybindings, and rendered a collapsed folder, a disabled item
and a second leaf. The observed accessibility tree and actual Right/Down
key dispatch establish the following:

* Expanding the folder changes the existing second leaf's AccessKit id.
  Worse, the newly revealed child reuses the disabled item's old id.
  Stable domain identity is not preserved across visible index shifts.
* The original TreeItem render path removes disabled handlers but does
  not set disabled semantics (source inspection). Fast's debug JSON itself
  does not serialize the disabled flag, so absence in that dump is not an
  independent raw-node test. Programmatic single-selection through
  `set_selected_index` accepts a disabled row; the actual rendered TreeItem
  then reports selected. This conflicts with multi-selection's disabled filter.
* Right expands and Down selects the child, but accessibility focus remains
  on the Tree container; the selected child has no active-descendant focus
  projection. Selection changing is not the same as announcing focus.

The probe passed as a reproduction, not as an adoption gate. No production
Tree wrapper is shipped. Recommended upstream changes: key TreeItem by
stable unique item identity, apply the existing disabled semantic wrapper,
validate single-selection indexes and disabled entries, and project
keyboard lead to the selected visible TreeItem using GPUI's
`aria_active_descendant` pattern. Expose an accessible name on the root.
Then rerun keyboard/identity/a11y tests, including collapse, virtualization,
multiple selection and reordered inputs, before wiring to real file actions.

## Native Toolbar qualification result

A TestApp fixture with two Base buttons and outside focusable controls
verified actual key dispatch: Tab moved before -> first -> second -> after;
Right from the second button wrapped to first. Thus all toolbar children
remain independent tab stops rather than a single roving tab stop. The
final arrow focus was correct; this test did not measure transient native
focus. The prior source-level concern about visiting outside tab stops
therefore remains a separate constraint. Keep the passive ToolbarGroup
integration in HeaderButtonGroup; use an independent interactive toolbar
only when its tab-order contract fits the product and native focus
isolation is established.

## Numeric step helper probe

The public `step_value` helper can be called without initializing the
editor. A focused test verified decimal stepping (0.1 + 0.2 -> 0.3),
clamping and no request past a bound. It also reproduced cases requiring
a stricter caller contract: scientific notation `1e-7 + 1` returned
`"1"`, a decimal-comma input `"9,5"` was treated as unparsable and
incremented from zero to `"0.5"`, and an unbounded finite overflow
returned `"inf"`. NaN yielded no movement. Before reuse, require
canonical decimal text, a positive finite step, ordered finite bounds
and verified finite in-range output. Normalize locale at the actual
editor boundary; do not treat an invalid draft as zero. No replacement
of the Lawn editor or slider was made.

## Local correction prototypes (not production dependencies)

Two corrections were implemented against a disposable copy of the exact
gpui-base 1.1.0 archive. Local regression tests used GPUI Fast 0.1.24 and a
temporary path override in an isolated Toolkit checkout; the production
registry pin and consumer cohort were not changed.

* **Tree:** stable row identity across expanding and reordering, rejection
  of disabled/out-of-range programmatic selection, a named root and
  active-descendant focus on the keyboard lead. Actual AccessKit projection
  confirms the previous child's id is not reused, the second leaf keeps
  its id, and keyboard focus stays on the tree while the accessible cursor
  follows the selected row. The existing disabled wrapper used by the row
  was verified against a raw AccessKit node rather than the debug JSON.
* **Calendar:** expose keyboard-current day separately from today and
  selected date; project it as the unique visible day in its canonical
  month, even when adjacent months display the same date. The actual GPUI
  proof crossed a year/month boundary with Right, kept selection unchanged
  until Enter, tested a disabled date, and cleared the cursor on outside
  focus. Programmatic date change resets the cursor. Observed idle render
  and notification counts remained stable. An optional root accessible
  name is supported by the prototype.
* Both local corrections together: 444 standard and 471 extended tests
  passed in the isolated proof checkout (2 and 4 explicit ignores),
  including actual GPUI keyboard and accessibility regression tests. The
  patched dependency was never published, shipped, or pinned for Panel/Dock.
  Native Wayland CI applies to the unmodified production dependency cohort,
  not to these experimental corrections.

The next adoption gate is a reviewed upstream release (or a separately
approved, explicitly pinned patch) and a concrete consumer. Do not make an
unreviewed registry path override part of the shipped Toolkit.

## Local native control compatibility prototype (not a production dependency)

The push-button acceptance gate now runs on the unchanged registry releases.
It verifies native Enter/Return/keypad-Enter on keydown, Space on keyup,
modified-key rejection, matching primary pointer releases, cancellation
outside the control, disabled-state cancellation, and disabled pointer
propagation to the parent. The production suite passes 442 tests with two
explicit ignores; the existing Button implementation is unchanged.

A separate local proof combines opt-in native GPUI Fast keyboard timing,
Space pressed feedback, primary-pointer-only activation and Base's controlled
Button. The default policies were left unchanged. The first candidate had
six disabled-state rendering mismatches; a passive, non-interactive disabled
presentation restored Lawn's original focus/parent semantics. The candidate
keeps the direct accessibility Click handler rather than synthesizing a
mouse event. Actual headless GPU captures compare exactly, byte for byte in
RGBA, for all 60 images over light/dark themes, scale factors 1/1.5/2,
idle/hover/left and right press/drag-out/cancel/focus/Space/disabled states.
A separate real GPUI pointer test verifies mixed mouse buttons and cancellation
when the policy changes. This is a local proof, not a physical Wayland or
assistive-technology qualification. No patched dependency or new input
owner is shipped. The public ToggleControl pressed/hovered observation API
also needs separate qualification before replacing Checkbox, Radio or Switch.

A separate native focus query prototype lets Base Toolbar choose the next
eligible tab stop inside the toolbar without temporarily focusing outside
controls. It preserves the existing independent tab-stop contract, not a
roving single-tab-stop model. The production HeaderButtonGroup stays passive.

## Next gates

First, prove consumption of the already qualified APIs in downstream
applications using exact published Toolkit pins (native popup policy
unchanged). Second, choose candidates with a concrete usage and test
native accessibility, focus, input and rendering. Request upstream features
for the blocked behaviors rather than fork or duplicate ownership blindly.
A source-level audit is not a passed implementation test.
