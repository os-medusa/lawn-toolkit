# Dialogs, file chooser and bottom-of-window notifications

Initialize Lawn with `ui::init(cx)`. Construct each GPUI view with `cx.new`.
The following APIs port Cutefish Toolkit b7f50cfa; coordinate constants are
logical pixels.

* `DialogWindow::new(title, 400., cx)` wraps a view with a centered title
  and native window controls. Use `set_content_view(view.into(), measure)`,
  where `measure(width, window, app)` returns the content height at that
  width. Edge-to-edge content, a back button, or fixed height are optional.
  Call `DialogWindow::show(entity, parent, cx)` and await or retain the task.
* `ConfirmDialog::new(title, explanation, cx)`: subscribe to its
  `Decision::Accepted` / `Rejected` event, then call `ConfirmDialog::show`.
  As in Cutefish, Enter confirms even when Cancel has focus, Escape rejects,
  and Space activates the focused button on release. Default Confirm/Cancel
  captions are translated on redraw, while explicit captions are preserved; a
  host observing session-language changes should notify the dialog. The 260-wide alert
  stacks long buttons confirm-first. Destructive alerts initially focus
  Cancel when visible; a lone confirm button uses the close control.
* `AboutDialog::new(cx)`: specify name, description, icon source, link and
  optional callbacks. Repeated `AboutDialog::show` raises the existing
  window. Default link and icon sizing are upstream's; the link is not sent
  to a browser until clicked. The underlying source uses 280, not 300, for
  its width.
* `Toast::new()`: add the entity last in the window root's relative overlay
  container. `show(message, timeout, action_text, action, window, cx)`
  appends a bubble. Hover pauses its deadline; leaving restarts the full
  delay. Short/normal/long are 4/7/12 s; the interpolated slide and fade take
  400 ms. At most three older bubbles remain open when adding a new one.
* `FileChooser::open(cx)` invokes GPUI's native open-file(s), folder, or save
  prompt. The returned task yields selected local paths, cancellation
  (`None`), or a platform error. Rust path values are never shell commands.
  Options the basic backend cannot represent return
  `FileChooserError::Unsupported`; they are not silently ignored.
* On Linux, enable `file-portal` to use `open_portal(exported_parent)`.
  It uses ashpd (also used by the GPUI Linux backend) to pass title, accept
  label, glob and MIME filters, initial filter, custom choices, starting
  folder/name/file and modality to the XDG desktop portal. Paths and choice
  selections are returned. An explicit XDG/Wayland/X11 `WindowIdentifier`
  identifies the parent; use `None` for a deliberately unparented chooser.
  ashpd does not deserialize the *selected* filter and does not expose the
  outstanding request before the answer. Only user/portal cancellation can
  be observed; do not claim that dropping a task dismisses the native UI.

GPUI's regular `WindowKind::Dialog` implements OS parenting to the active
window. Call show from the active parent. Actual window-manager policies are
platform-dependent. `ConfirmDialog::blur` is opt-in native whole-window blur:
enable it only on a backend/compositor known to support that appearance. The
default is the opaque AlertBackground. No custom glass shader is simulated.

Cutefish `StatusItem` needs the compositor's `cutefish_status_item_manager_v1`
which is absent from the GPUI Fast 0.1.24 public API. No shell status surface,
notifier-item fallback, fake tray or application window is substituted.
