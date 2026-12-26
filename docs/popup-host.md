# Shared popup presentation (Lawn Toolkit)

## Exact engine and dependency

The GUI feature activates **gpui-base = 1.1.0**, with default features disabled
and only its `gpui-fast` engine enabled. Toolkit continues to pin
`gpui-fast = 0.1.24`. The published Base package is Apache-2.0, from
[Longbridge's gpui-kit source revision 69b14e8f8481e4e675b179c38dfff33e29b304f5](https://github.com/longbridge/gpui-kit/tree/69b14e8f8481e4e675b179c38dfff33e29b304f5/crates/base)
(the published archive's `.cargo_vcs_info.json`). Exact registry package
SHA256:
`3de2f30a2c48143ede7656e7aab45684e39734f2f9eb087f4df2c71ac520c594`.
The [original Apache notice](../licenses/gpui-base-Apache-2.0.txt) is retained.
Toolkit's BSD-3-Clause source license and artwork/material ownership are
unchanged. Base itself enables Fast's default features (font-kit, Wayland,
X11) in its published manifest; Cargo unifies those features with the same
pinned Fast package, not an additional runtime. The proc-macro dependency
`gpui-pre-macros` is not the official GPUI engine. No `gpui-component`,
`gpui-kit` umbrella package or official `gpui` runtime is selected.

The lock adds Base and its required dependencies without replacing an
existing locked package identity/checksum. A consuming application must
resolve its own lock against the same single Fast 0.1.24 and Base 1.1.0
pins. The non-GUI/headless Toolkit feature set does not activate Base.

## One retained state and focus owner

`Menu` and `DropDownPopup` keep their own existing public/content APIs,
open/close state, touch gesture, keyboard/action routing, row geometry,
bubble shape, colors, corner radius and scroll/animation policy. Both
use one `PopupFocus` helper for focus capture/restoration: it stores
the pre-popup focus once for each open session, allows the active
retained content to take focus, and never restores from an unrelated
view which has already taken it. Repeating a dropdown's explicit opening
request keeps the same open session; it still notifies once and measures
again because retained content or the same size callback may have
changed even at an unchanged anchor. The existing retained popup is
updated rather than closing/reopening and restoring/reacquiring focus. Menu's explicit show starts a new menu
selection session as before; its state/callback order is unchanged.

Base's `Popup` owns trigger measurement and a window-local deferred
presentation, while `PopoverState` is an independent Entity and
focus/dismissal owner. Base's `FocusTrapElement` is a modal focus
scope. None should be placed on top of the already retained Lawn
state/controller or pointer-only shell surface. Toolkit deliberately
does not call Base's full `init` (which would install separate theme,
focus-trap and action bindings in this app). Base's low-level
`Positioner`, layer priority and beyond-window policy do not require
those independent providers. Window-local positioning respects the
existing **physical left/top** attachment even if another Base client
sets RTL as its logical layout direction.

`deferred_popup` chooses an explicit scope:

- `PopupScope::WindowOnly`: Base Positioner measures and positions
  the caller's content, choosing a side, flipping and constraining
  it within the current viewport. No focus, input grab, state owner,
  native child window or styling is added. Content keeps its actual
  hit regions. The caller supplies the intended margin; Base enforces
  the viewport margin even for a near-edge popup that otherwise fits.
- `PopupScope::BeyondWindow`: when Base's app policy allows it, preserve
  GPUI Fast's existing `anchored().attach(...)` or point attachment,
  existing flip/slide margins, and `deferred(...).beyond_window()`.
  Main menu and nested submenu keep their original 2 + depth
  priority composed through Base's layer ordering. When the caller
  explicitly disables beyond-window with `set_popups_beyond_window`,
  the same retained menu/dropdown uses the WindowOnly Positioner.
- `deferred_exact_popup`: only for an ordinary window-local popup
  whose owner already determined exact absolute coordinates and
  input handling. Base deferred layer priority without a second
  placement, clamp, rounding or focus pass. The fixed priority 1
  stays below retained Toolkit Menus (2+) for the existing ordinary
  fallback UI. Not a shell surface replacement.

## Why native Wayland must stay native

GPUI Fast 0.1.24 documents `Window::beyond_window_area()` as **None on
Wayland** where the compositor resolves popup placement. Its internal
`Anchored` element records the actual anchor, gravity, offset,
flip/slide mode and resulting placement shift in `AnchoredPlacement`
for the platform (`src/fast/beyond_window/mod.rs`,
`src/elements/anchored.rs`). Base 1.1.0's Positioner only sees a
window/area and falls back to the parent viewport; it cannot attach
that private Fast placement metadata. Turning a beyond-window popup
into a Base-positioned overlay would change geometry on a compositor
whose available output is larger than the little panel or parent.
It could also lose the actual parent identity and cross-surface input
authority. Same-window TestPlatform cannot prove that equivalence.

The separate `native_popup_options` helper preserves the actual parent
handle, anchor rectangle, logical child size, anchor, gravity,
constraint flags, offset and caller-supplied grab/focus flags in
`WindowKind::AnchoredPopup`. It does not create a window itself.
The GPUI platform remains responsible for role creation, serial,
configure/ack, nesting, dismissal and real seat lifecycle. Panel's
existing asynchronous native gate is the only controller for those
children; Dock's native same-layer expanding menu likewise keeps its
own existing presentation/input authority and geometry. Never use
a Base overlay in place of those native routes.

The original `popup_glass::popup_glass` material and update policy remain
unchanged. Native surface owners can still apply the real compositor
material to the actual popup. The retained Toolkit content keeps its
opaque fallback where the backend has no configurable per-popup surface;
no parent-wide or imitated blur is introduced.

## Verification boundaries

The existing GPUI menu/widget behavior tests plus the new tests of Base
WindowOnly presentation, actual logical bounds at simulated 1/1.5/2
scales, nested submenu placement, retained focus and re-anchor,
exact-location ordinary overlays, unchanged native WindowOptions and
stationary frame callbacks exercise actual GPUI TestPlatform (not a
mocked popup model). They do **not** qualify a physical compositor,
Seat revocation, native popup configure/ack placement or real
cross-surface touch/pointer behavior. Those require an available
Wayland session and isolated native runtime tests; retain the native
paths until equivalence is observed.

## Native qualification route for the Panel consumer

The existing [Native Panel integration run 51897381401](https://github.com/os-medusa/lawn-panel/actions/runs/51897381401)
succeeded for **baseline Panel f88f307fd1ea2799f368b933fccc700be277fa67**.
This is not a run of the popup migration. Its disposable compositor is
`ea549f9b44c1774728876da82c3249c24222059e` and the compositor's
separate Toolkit remains `6e6d8d84eb244cd2f2b67abc627f556a378a10b1`.
Do not change those fixture pins to test the Panel client migration.

The Panel client has its own Toolkit pin in both
`.github/workflows/native-e2e.yml` and `scripts/prepare-deps.sh`
(baseline `05facb22b33c24c1bb4f5f166d25b420b448a989`). For a future
authorized cohort run, both must select the actual published combined
Toolkit candidate, with the corresponding client lock. Record and verify
the exact Panel source, Panel Toolkit HEAD and tree, actual built Panel
binary SHA256, and separately the compositor/fixture Toolkit pins and
fixture patch hashes. A run with the old client Toolkit must not count
toward migration acceptance. The existing lane triggers on certain main
branch source pushes; this change does not dispatch or authorize it.

The native fixture already drives a real supervised Panel child over a
private Wayland socket, actual seat/pointer events, one leaf activation,
lease loss and terminal shutdown. Extend its exact test enumeration, when
authorized, with a tall popup constrained at an output edge and a real
nested popup opening/closing. Verify the requested logical dimensions and
actual configure/ack below the panel, scrollbar fit without the one-pixel
resize regression, submenu close leaving the parent popup live, one
permitted leaf activation, seat revocation and parent destruction leaving
no stale child/queued action. Use the real output scale cases supported by
the fixture, not guessed screen coordinates; retain separate TestPlatform
device-pixel geometry tests. Keep all build/protocol logs and actual input
identities. None of these new native cases has run here.
