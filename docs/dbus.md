# D-Bus and appearance

Enable the `dbus` Cargo feature. This maps Cutefish's `base/dbus{,_types}`
and `ui/appearance` at b7f50cfaec9c6a78c5591e34afbeadcead5c2765
onto zbus 5.19 and zvariant. There is no toolkit implementation of the wire
protocol or of bus authentication.

Pass a Rust tuple for multiple arguments or results; use `()` for an empty
body, `Vec<u8>` for `ay`, and `VariantMap` for `a{sv}`. Rust typed returns are
`Result<T, Error>`; remote errors retain their bus name and description.
Use `arguments(&message)` for runtime inspection. zvariant validates nested
signatures, copies descriptors on ownership transfer, and handles encoding.
A peer's permission to ask for an interactive authorization prompt is opt-in;
this does not grant authorization.

```rust,ignore
let conn = Connection::open(Bus::Session).await?;
let object = conn.proxy("org.example.App", "/org/example/App", "org.example.App");
let title: String = object.call("Title", &()).await?;
let props = object.get_all().await?;
let subscription = object.on_signal("Changed", |message| { /* queue on UI thread */ }).await?;
// Dropping subscription cancels it; reapplying it registers a fresh listener.
```

Use `#[zbus::interface]` for exported methods, properties, signals, argument
names and introspection, and `Object::publish`/`unpublish` for their lifetime.
Rust's interface declarations are typed rather than Cutefish's runtime member
table: mutating a vtable in a method handler/late republish is not provided.
For a service which must receive calls immediately on startup, use native
`ConnectionBuilder::session()?.serve_at(path, interface)?.name(service)?`
and `build().await` so the dispatch stream is ready before the name is
advertised; wrap the result with `Connection::from_native`. `Object::publish`
adds further interfaces to a running server.
A raw owned `MethodCall` permits a delayed response once; a typed interface
may simply await before returning. Signal streams pin the owner's identity
through zbus; arbitrary match rules use zbus's native match builder. Its
validation rejects invalid names and mutually exclusive path filters. The
shared session/system cache is scoped to the calling thread, not a C++ loop.

The appearance watcher subscribes before reading `GetAll`, skips the upstream
wallpaper/cursor/background notifications, cancels a stale read on a relevant
signal, and delivers the latest snapshot to the caller. Read the initial
snapshot before opening the window when required. `follow` (with `gpui-fast`)
marshals subsequent updates to GPUI. Nothing writes desktop preferences.

Tests use local, in-memory zbus peers with `dbus-test-support`; no names,
services or properties on the system or user's session bus are changed.
A functioning external bus and service-owner handover need desktop testing.

For first-frame synchronization, call `ui::init(cx)`, construct the watcher on a
connection, obtain `watcher.wait_for_settings().await`, then apply
`Theme::set_current(theme_from_properties(Theme::current(cx), &properties), cx)`
on the GUI thread. Keep `watcher.follow(cx)` in app state for later updates.
If the service is unavailable, leave the current theme alone. Use the async
methods inside an async executor; the blocking methods are for synchronous
callers. The separate `ShortcutConventionWatcher` reads
`org.cutefish.Keyboard1.shortcutConvention`, initially false, and refreshes on
a service owner announcement or its shortcutConventionChanged signal.

```sh
cargo test --locked --no-default-features --features dbus-test-support \
    --lib --test dbus_types_test --test dbus_ipc_test
cargo check --locked --features dbus
```
