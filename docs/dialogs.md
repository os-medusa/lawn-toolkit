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
  It sends the original XDG FileChooser methods using the existing zbus
  transport, retaining ashpd's native `WindowIdentifier` export type.
  Title, accept label, glob and MIME filters, initial filter, custom choices,
  starting folder/name/file and modality use the original portal wire types.
  The selected local paths, actual returned `current_filter` name (or empty
  if absent), and choice selections are returned. Use `None` for a
  deliberately unparented dialog.
* `begin_portal(parent).await` exposes a `PortalRequest` immediately after
  the portal's method reply, while its dialog remains outstanding.
  `begin_portal_on(connection, parent)` accepts the application's native
  session zbus connection. The request listens for its Response before the
  method call: a fast response on the token path (including an alternate
  path in the current client's namespace) is not missed. The original
  legacy outside-namespace path fallback subscribes after that path is
  known and cannot guarantee an earlier signal on such a path.
  Await `request.response()` or explicitly send `request.close().await`.
  A host can race the borrowed response future against a close action and
  then call Close; programmatic Close consumes the handle, not a fake
  rejection callback. Dropping a task/handle does **not** send Close.
  The request is available after the D-Bus opening-method reply, not during
  initial bus/portal activation. An exported parent is held through the
  request. No native desktop portal session was required by the in-process
  peer tests.

GPUI's regular `WindowKind::Dialog` implements OS parenting to the active
window. Call show from the active parent. Actual window-manager policies are
platform-dependent. `ConfirmDialog::blur` is opt-in native whole-window blur:
enable it only on a backend/compositor known to support that appearance. The
default is the opaque AlertBackground. No custom glass shader is simulated.

Cutefish `StatusItem` needs the compositor's `cutefish_status_item_manager_v1`
which is absent from the GPUI Fast 0.1.24 public API. No shell status surface,
notifier-item fallback, fake tray or application window is substituted.
