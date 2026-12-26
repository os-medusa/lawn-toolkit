# Navigation stack

`ui::nav_stack::FocusNavHost` is a new single-window navigation
host for reversible pages. gpui-base's NavStackState is the sole history
and page-mounting owner. The Lawn adapter handles the keyboard focus
handoff between pages. This does not replace the existing NavigationButtons
or native DialogWindow. Compose it with a toolbar/back button if needed.

```rust
use lawn_toolkit::ui::nav_stack::FocusNavHost;
let navigation = cx.new(FocusNavHost::new);
navigation.update(cx, |stack, cx| {
    // A page can supply a preferred, currently owned focus handle.
    stack.push(page, preferred_focus.as_ref(), window, cx);
});
```

Render the navigation entity as a child of your application. Use
`depth`, `current`, `can_back`, `can_forward` to drive UI and
`push`, `pop`, `forward`, `replace`, `clear` for changes.
Use `on_navigate` to subscribe directly to the underlying Base `NavStackEvent`.
There is no second history-event publisher. A no-op Back at root or an unavailable Forward
does not move focus or emit a new navigation event.

## Retained browser-style history

Back does not destroy the previous top page: it unmounts the view and
retains the same live entity in the forward history, including a draft
or view-local state. Forward reuses it. Pushing a new page discards the
forward branch; replace preserves that branch as Base's History defines.
Base's history cap is 1000 entries and may evict the oldest; clear removes
both branches. A page's task disposal/draft cancellation is **not** implied
by navigating back. Clients must explicitly handle those lifecycle rules.

## Focus and transitions

If focus is already inside the navigation host, a change moves it to
a non-tab-stop host anchor before unmounting the old page. A deferred
restoration checks the generation, current entity, whether the anchor
still owns focus, and whether the weak preferred handle is rendered
inside the new subtree. A stale target or a handle outside the stack
is ignored. Focus already outside the host is left alone. An initial
push is silent with respect to outside focus; the caller may focus its
new page explicitly if that is the desired UI policy.

Changes are intentionally immediate in this release. The pinned Base
animated stack mounts the exiting page and blocks pointer input, but
an actual GPUI probe verified that it can still deliver Enter to the
exiting focused page and leave stale focus after settling. Do not turn
on animation until keyboard and accessibility isolation of both pages
can be guaranteed. The immediate adapter has no independent frame
scheduler or global bindings.
