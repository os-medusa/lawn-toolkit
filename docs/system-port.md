# Linux base services and application discovery

Ported from `cutefish-toolkit` at `b7f50cfaec9c6a78c5591e34afbeadcead5c2765`. BSD-3-Clause; original attribution is retained in each Rust module. The code does not provide a compositor or render effects itself.

| Original modules | Rust counterpart and scope |
| --- | --- |
| event_loop, timer | Linux epoll and close-on-exec owned descriptors, monotonic timerfd, eventfd cross-thread wakeups, local posts, prepare/destroy hooks, running/quit and interval timers. Callbacks execute on the dispatching thread. `EventLoop::fd` and `dispatch_received` allow an outer event loop to drive the native sources; GUI applications must not replace GPUI's main loop with a second blocking loop. No automatic GPUI attachment is claimed here. |
| thread_pool | Lazy, bounded number of native workers, FIFO pending queue; results are posted to their original event loop and may use non-Send UI state. Job drop cancels delivery rather than killing a worker. |
| process | Direct argv through std::process::Command, asynchronous and synchronous operation, pidfd status/termination, independent stdout/stderr, queued stdin, cwd, environment overrides, optional fd 3, forwarded I/O and child OOM adjustment. Detached children use a new session and a reaper thread instead of exposing `fork` to callers. Linux kernels must support pidfd and close_range; I/O/setup failures are Results. |
| file_watcher, local_socket | Shared inotify instance per loop, parent watches for replaced files, directory names and overflow callbacks; Unix streams with queued writes/back-pressure and event callbacks; Unix listeners with stale socket handling. The pathname listener test requires a host permitting AF_UNIX bind (see below). Closing a listener avoids removing a newly replaced same-name filesystem entry. |
| settings | Qt-compatible INI read/write and raw values, escaped keys, string lists, booleans, numbers, geometry and unreadable/unknown variants. Atomic merge with external modifications. The original QSettings-generated golden fixture is checked byte-for-byte. |
| logging | Categories, filter rule precedence, lazy message formatting, handlers and fatal behavior. Rust format strings and RAII log stream replace printf varargs and C++ stream operators. |
| mime_database, mime_detection | XDG shared-mime-info types, aliases, parents, globs2, binary magic, icons and content/name/file selection. No shell invocation or custom replacement database. |
| application_bundle | Recognizes .app layouts, reads real binary/XML plists, enumerates document and URL types using the original uniform-type table, expands the registered runner command, and exposes installed bundle search paths. |
| application_registry | Worker scans desktop directories recursively and bundle directories one level deep, masks duplicates in search order, localizes names, sorts menu entries with ICU, watches missing directories and uninstalled bundles, resolves windows with the original rank/visibility rules. Set a per-loop registry in tests. Language notifications require the dbus feature. |
| mime_apps | Config/application search priority, line-preserving MIME/terminal edits, common pid lockfile and atomic write, added/removed/parent/alias handling and earliest-installed sorting, URI validation, deferred startup and activation token forwarding. With the dbus feature an available AppRuntime gets the launch request; missing bus or D-Bus error falls back to the desktop entry's argv. A successful AppRuntime reply is interpreted by its leading uint32 PID (trailing arguments are permitted). Zero, a missing PID or a wrong-typed PID is not retried; only a failed D-Bus call or timeout triggers the detached-command fallback. No shell command is built. |
| desktop_entry | `display_language` reads the existing services settings or falls back to system Locale. Explicit `parse_in_language` still accepts an override. The Cutefish settings paths, protocol names, and desktop IDs are kept for compatibility. |

Rust uses Rc/Weak and RAII instead of raw owner pointers in the foreground; std::io::Result and Option replace sentinel values. Paths use PathBuf, but the original desktop and plist text formats are assumed to be UTF-8. Registry sorting uses ICU4X datasets; exact sorting can vary across ICU/CLDR releases. Corrupt cyclic MIME parent data cannot cause endless traversal. There is no test claim here for a real session bus, compositor, or complete shell.

Run the headless integration targets:

```sh
cargo test --locked --no-default-features --test model_suite base_
cargo check --locked --no-default-features --features dbus
```

The file watcher tests create/replace actual files, the process tests launch real children, and back-pressure is exercised with a real connected Unix socketpair. The local server listen/connect/stale-path scenario is implemented but was not verified here: even a plain std::os::unix::net::UnixListener::bind in the test fixture was denied by the test host. To exercise that separate capability on an ordinary Linux desktop:

```sh
cargo test --locked --no-default-features --test model_suite base_settings_socket_test::local_server_stale_vs_live_and_owned_connection -- --ignored --exact
```
