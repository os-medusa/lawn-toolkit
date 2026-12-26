# gpui-base component integration

> Historical compatibility audit of the original Lawn GUI API. The Base-first migration intentionally changes standard-control event semantics and names without preserving the old GUI API. See [current standard controls](base-controls.md), [inputs](base-inputs.md), [collections](base-collections.md), and [migration policy](base-first-migration.md). Previously recorded qualifications do not validate the new migration.

## Dependency and ownership invariants

The `gpui-fast` feature uses exactly gpui-fast 0.1.24 and gpui-base
1.1.0 with Base's `gpui-fast` engine feature and no gpui-component.
The no-default-features model build remains independent of both.
See [popup-host.md](popup-host.md) for the pinned archive identity, license
notice, native Wayland adapter and shared popup placement details.

- The Lawn `Theme`, `ColorProvider`, Label, native window and input
  contracts remain authoritative. Styling a Base primitive is not a second
  application theme or runtime.
- Applications call Lawn `ui::init` once. It initializes the pinned Base
  runtime once and projects the Lawn Theme and ColorProvider into its
  semantic tokens. Never call `gpui_base::init` separately; it installs
  global focus, dialog, input and reduced-motion policy. Ordinary windows
  using Base-managed overlays explicitly attach Base Root; native Wayland
  popup and shell roles keep the Lawn transport and authority.
- Prefer a single public Base state/activation owner for new controls.
  When preserving an existing Lawn control, use passive Base semantics
  or an equivalent public helper. Do not layer another key or pointer
  callback over Base's own click handler to simulate equivalence.
- Keep the existing native popup roles, serials, configure/ack, focus/seat
  lifecycle and positioning. Avoid using a window-local overlay in
  place of a native popup, even if a test-window screenshot looks alike.

## Qualified components

| Existing or new API | Reuse and retained boundary |
| --- | --- |
| Popup/Menu/DropDownPopup | Low-level Base positioner/layer where appropriate, retained native Lawn controller and actual Wayland transport. |
| ProgressBar | Base Progress accessibility, percentage at the semantic boundary only. Lawn f64 value, exact canvas, minimum fill, motion and BusyIndicator retained. |
| ColorPalette | Base ColorSwatch semantic activation, native group arrow policy and one exact Lawn Color selection. |
| Sparkline | Base f64 numeric scale and linear plotting shape; caller data and domain, gaps kept, no timer or state owner. |
| DataTable | Base semantic table/rows/headers/cells; read-only caller data, Lawn Label/color/style; no independent sorting or scroll model. |
| DisclosureSection | Base Accordion trigger and mounting, one controlled state; named section and focus restored before content unmount. |
| HeaderButtonGroup | Passive Base ToolbarGroup semantics with exact Lawn plate/slot paint, existing native buttons and optional localized group name. |
| PaginationBar | Base model/calculation/guards, navigation role and new Base buttons; application owns the current page. |
| NavigationStack | Base retained view history and immediate mounting; Lawn guards focus transfer and restores only a live current-page target. |
| Split view | Base ResizableState, layout and drag; Lawn paint-only divider. Separate from original SidebarDivider. |
| UserAvatar / account_badge | Ready image or caller fallback for UserAvatar; the small decorative Panel badge uses the same Base avatar slots with the existing local path loader and persistent color backing. |
| TooltipContent | Shared named native GPUI tooltip view; Base 1.1.0 lacks public accessible name on Tooltip. Keep native host timing and ownership. |

New APIs explicitly document their own keyboard contracts; for example,
Base release activation in a new pagination/accordion control is not a
license to change existing native Lawn Button or ToggleControl semantics.

## Do not silently migrate these controls

| Candidate | Qualification result / required upstream change |
| --- | --- |
| Button | Actual GPUI comparison: Lawn Enter/Return/kp_enter on key down, Base Enter on up, aliases not active, Space on up in both; disabled focus differs. Require one configurable activation policy or an intentional UX migration. |
| CheckBox, RadioButton, Switch | Actual GPUI comparison: Lawn Space release and parent Enter default, Base each also activates Enter release and marks default prevented. Programmatic state update and disabling must remain equivalent. RadioGroup changes individual tab stops and arrow behavior. |
| Slider | Base internal f32 range normalization differs from Lawn f64/descending range and programmatic versus drag/snap behavior. Do not substitute a different precision or value policy. |
| SegmentedControl / window tabs | Existing selection/press/Space timing and spring-backed plate, document drag/reorder/detach are owned by Lawn. Base Tabs/ToggleGroup would add different keyboard/selection ownership. |
| ComboBox / RowComboBox | Keep actual native popup/menu behavior. Do not replace with local Base Select or Combobox without real native lifecycle qualification. |
| Toast | Base manager's timeout starts after entry, pauses remaining time, and has different overflow policy. Lawn timeout starts on insertion, resets per hover and closes oldest with its existing fade. Base Alert role is not appropriate for all routine status messages. |
| EditableText, text fields and text area | Snapshot and grouping behavior, UTF-8 graphemes, IME/selection/password, native clipboard and model-only feature set differ. SelectableText requires Base global init and a window selection layer. No competing text owner. |
| ListView, Scroller and ScrollView | Lawn's uniform O(1) geometry, reusable row entities and scroll lifecycle differ from Base's item-size vector, variable-height model and independent scroll machinery. Keep existing scrolling path. |
| AboutDialog link | Base Link owns another focus handle and Enter claim. The existing native link has a different pointer/focus contract. |
| SidebarDivider | Existing immediate capture, double-click default reset, host-only sizing and Resized/Finished events differ from Base's multi-pane layout. New split view remains separate. |
| Animated NavStack | Actual GPUI probe: Enter reaches the focused outgoing view during the pointer-only blocked transition. Immediate adapter only until keyboard/a11y isolation can be proven. |
| Calendar | Idle observation and keyboard selection pass, but moving the keyboard day leaves no projected focused-day item/active descendant in the real tree. Focused day is private and not exposed by CalendarItemState. A style-only facade cannot show or announce it. Defer until the public focus projection is fixed. |

For the blocked inputs, avoid using extra private/undeclared Base APIs,
a second dependency/runtime or an overlay to work around the contracts.
A useful upstream improvement would expose isolated feature initialization,
configurable single-owner activation, and complete accessible state
projection for existing passive controls.

## Qualification procedure

1. Freeze the exact version and test the original entry point first.
2. Verify the actual native GPUI input and accessibility tree, including
   parent/child focus and callback ordering. A model-only test is not a
   substitute for input dispatch.
3. Compare rendered geometry and, for existing appearance, native offscreen
   pixels at 1, 1.5 and 2 scales in light and dark themes where relevant.
4. Check steady-state frame demand, reduced motion, hidden content and
   close/destroy lifecycle. For actual native Wayland surfaces use real
   compositor tests; an offscreen GPU render cannot prove that protocol.
5. Run the full locked GUI and no-default-features suites and inspect the
   selected dependency graph. Keep changes isolated and reproducible.

This matrix is tied to the pinned Base release and Fast backend.
Revisit the relevant contract tests before changing either version.

See [the full Base component inventory](gpui-base-inventory.md) for the
remaining families, source-level boundaries, and next integration gates.
