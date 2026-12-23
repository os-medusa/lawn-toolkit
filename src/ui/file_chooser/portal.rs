// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! Native XDG Portal FileChooser and Request interfaces. Keep the low-level
//! reply rather than ashpd's SelectedFiles, which omits current_filter and
//! cannot return its Request handle until Response has arrived.
use super::*;
pub use ashpd::WindowIdentifier;
use futures_lite::StreamExt;
use std::{collections::HashMap, os::unix::ffi::OsStrExt, path::Path};
use zbus::zvariant::{OwnedObjectPath, OwnedValue, Structure, Value};
use zbus::{Connection, MatchRule, MessageStream, message::Type};

const SERVICE: &str = "org.freedesktop.portal.Desktop";
const PATH: &str = "/org/freedesktop/portal/desktop";
const FILE_CHOOSER: &str = "org.freedesktop.portal.FileChooser";
const REQUEST: &str = "org.freedesktop.portal.Request";
type FilterTuple = (String, Vec<(u32, String)>);
type ChoiceTuple = (String, String, Vec<(String, String)>, String);
type Options = HashMap<&'static str, Value<'static>>;
type Results = HashMap<String, OwnedValue>;
fn platform(e: impl std::fmt::Display) -> FileChooserError {
    FileChooserError::Platform(e.to_string())
}

#[derive(Debug, PartialEq, Eq)]
pub struct Selection {
    pub paths: Vec<PathBuf>,
    /// Name returned by the portal, not the requested initial filter.
    /// Empty if the portal supplied no current_filter.
    pub current_filter: String,
    pub choices: Vec<(String, String)>,
}
fn filter(f: &Filter) -> FilterTuple {
    let rules = f
        .mime_types
        .iter()
        .map(|m| (1, m.clone()))
        .chain(f.patterns.iter().map(|p| (0, p.clone())))
        .collect();
    (f.name.clone(), rules)
}
fn choice(c: &Choice) -> ChoiceTuple {
    (
        c.id.clone(),
        c.label.clone(),
        c.options.clone(),
        c.selected.clone(),
    )
}
fn path_bytes(p: &Path) -> Vec<u8> {
    let mut b = p.as_os_str().as_bytes().to_vec();
    b.push(0);
    b
}
fn options(c: &FileChooser, token: String) -> Options {
    let mut o = Options::new();
    o.insert("handle_token", Value::new(token));
    o.insert("modal", Value::new(c.modal));
    if c.mode != Mode::SaveFile {
        o.insert("multiple", Value::new(c.mode == Mode::OpenFiles));
        o.insert("directory", Value::new(c.mode == Mode::OpenFolder));
    }
    if !c.accept_label.is_empty() {
        o.insert("accept_label", Value::new(c.accept_label.clone()));
    }
    if !c.filters.is_empty() {
        o.insert(
            "filters",
            Value::new(c.filters.iter().map(filter).collect::<Vec<_>>()),
        );
        // Same ordering as the source: the last matching filter takes precedence.
        if let Some(f) = c.filters.iter().rfind(|f| f.name == c.current_filter) {
            o.insert("current_filter", Value::new(filter(f)));
        }
    }
    if !c.choices.is_empty() {
        o.insert(
            "choices",
            Value::new(c.choices.iter().map(choice).collect::<Vec<_>>()),
        );
    }
    if let Some(p) = c
        .current_folder
        .as_deref()
        .filter(|p| !p.as_os_str().is_empty())
    {
        o.insert("current_folder", Value::new(path_bytes(p)));
    }
    if c.mode == Mode::SaveFile
        && let Some(p) = c
            .current_file
            .as_deref()
            .filter(|p| !p.as_os_str().is_empty())
    {
        if p.exists() {
            o.insert("current_file", Value::new(path_bytes(p)));
        }
        if let Some(s) = p.file_name().and_then(|s| s.to_str()) {
            o.insert("current_name", Value::new(s.to_owned()));
        }
    }
    o
}
fn selection(code: u32, mut results: Results) -> Result<Option<Selection>, FileChooserError> {
    if code == 1 {
        return Ok(None);
    }
    if code != 0 {
        return Err(platform(format!(
            "File chooser portal returned response {code}"
        )));
    }
    let paths = results
        .remove("uris")
        .and_then(|v| Vec::<String>::try_from(v).ok())
        .unwrap_or_default()
        .iter()
        .filter_map(|u| local_path(u))
        .collect();
    let current_filter = results
        .remove("current_filter")
        .and_then(|v| Structure::try_from(v).ok())
        .and_then(|v| FilterTuple::try_from(v).ok())
        .map(|f| f.0)
        .unwrap_or_default();
    let choices = results
        .remove("choices")
        .and_then(|v| Vec::<(String, String)>::try_from(v).ok())
        .unwrap_or_default();
    Ok(Some(Selection {
        paths,
        current_filter,
        choices,
    }))
}

/// An actual outstanding Request returned by the desktop portal. Hold it
/// until Response or call Close. Dropping the Rust value alone does not
/// imply that the native picker was closed.
pub struct PortalRequest {
    connection: Connection,
    service: String,
    path: OwnedObjectPath,
    sender: Option<String>,
    stream: MessageStream,
    finished: bool,
    // A real exported Wayland parent may be dropped only after the request.
    _parent: Option<WindowIdentifier>,
}
impl PortalRequest {
    pub fn path(&self) -> &str {
        self.path.as_str()
    }
    /// Wait on the already-subscribed signal. A UI host can race this borrowed
    /// future against its own close action; dropping the wait future leaves
    /// the request handle intact.
    pub async fn response(&mut self) -> Result<Option<Selection>, FileChooserError> {
        if self.finished {
            return Err(platform("File chooser response was already consumed"));
        }
        while let Some(message) = self.stream.next().await {
            let message = message.map_err(platform)?;
            let header = message.header();
            if !header
                .path()
                .is_some_and(|p| p.as_str() == self.path.as_str())
            {
                continue;
            }
            if let Some(sender) = &self.sender
                && !header.sender().is_some_and(|s| s.as_str() == sender)
            {
                continue;
            }
            self.finished = true;
            let (code, results): (u32, Results) = message.body().deserialize().map_err(platform)?;
            return selection(code, results);
        }
        Err(platform(
            "File chooser response stream ended before a response",
        ))
    }
    /// Explicitly dismiss the native dialog; XDG Request.Close emits no
    /// Response. Consumes the request, matching the original close/reset.
    pub async fn close(self) -> Result<(), FileChooserError> {
        if self.finished {
            return Ok(());
        }
        // Close must target the owner who answered the original method, not a
        // different service that later acquired the well-known name.
        self.connection
            .call_method(
                Some(self.sender.as_deref().unwrap_or(&self.service)),
                self.path.as_str(),
                Some(REQUEST),
                "Close",
                &(),
            )
            .await
            .map_err(platform)?;
        Ok(())
    }
}

fn request_prefix(connection: &Connection) -> Result<String, FileChooserError> {
    let name = connection
        .unique_name()
        .ok_or_else(|| platform("D-Bus connection has no unique name"))?;
    Ok(format!(
        "{PATH}/request/{}",
        name.as_str().trim_start_matches(':').replace('.', "_")
    ))
}
async fn subscribe(
    connection: &Connection,
    service: &str,
    path: &str,
    namespace: bool,
) -> Result<MessageStream, FileChooserError> {
    let b = MatchRule::builder()
        .msg_type(Type::Signal)
        .sender(service)
        .map_err(platform)?
        .interface(REQUEST)
        .map_err(platform)?
        .member("Response")
        .map_err(platform)?;
    let rule = if namespace {
        b.path_namespace(path)
    } else {
        b.path(path)
    }
    .map_err(platform)?
    .build();
    MessageStream::for_match_rule(rule, connection, Some(32))
        .await
        .map_err(platform)
}

impl FileChooser {
    /// Open with a native portal and return its Request before the user answers.
    pub async fn begin_portal(
        &self,
        parent: Option<WindowIdentifier>,
    ) -> Result<PortalRequest, FileChooserError> {
        let bus = Connection::session().await.map_err(platform)?;
        self.begin_on(&bus, SERVICE, parent).await
    }
    /// Reuse an already-owned session bus rather than opening another one.
    pub async fn begin_portal_on(
        &self,
        connection: &Connection,
        parent: Option<WindowIdentifier>,
    ) -> Result<PortalRequest, FileChooserError> {
        self.begin_on(connection, SERVICE, parent).await
    }
    async fn begin_on(
        &self,
        connection: &Connection,
        service: &str,
        parent: Option<WindowIdentifier>,
    ) -> Result<PortalRequest, FileChooserError> {
        let prefix = request_prefix(connection)?;
        let token = format!("cutefish{}", uuid::Uuid::new_v4().simple());
        let expected = format!("{prefix}/{token}");
        // Register before sending: even a response arriving before the method's
        // reply cannot be missed. A namespace under our unique sender supports
        // portal implementations returning an alternate path for this client.
        let mut stream = subscribe(connection, service, &prefix, true).await?;
        let opts = options(self, token);
        let method = if self.mode == Mode::SaveFile {
            "SaveFile"
        } else {
            "OpenFile"
        };
        let parent_id = parent.as_ref().map(ToString::to_string).unwrap_or_default();
        let reply = connection
            .call_method(
                Some(service),
                PATH,
                Some(FILE_CHOOSER),
                method,
                &(parent_id, self.title(), opts),
            )
            .await
            .map_err(platform)?;
        let path: OwnedObjectPath = reply.body().deserialize().map_err(platform)?;
        let sender = reply.header().sender().map(|s| s.as_str().to_owned());
        if path.as_str() != expected && !path.as_str().starts_with(&format!("{prefix}/")) {
            // Older portal implementations can return a path outside the
            // token-derived namespace. Follow their actual reply path as upstream
            // does, acknowledging the legacy reply-before-listen race there.
            stream = subscribe(
                connection,
                sender.as_deref().unwrap_or(service),
                path.as_str(),
                false,
            )
            .await?;
        }
        Ok(PortalRequest {
            connection: connection.clone(),
            service: service.to_owned(),
            path,
            sender,
            stream,
            finished: false,
            _parent: parent,
        })
    }
    /// Convenience: wait for the normal response. Use begin_portal for explicit
    /// Close. No synthetic selected filter or local-only cancellation.
    pub async fn open_portal(
        &self,
        parent: Option<WindowIdentifier>,
    ) -> Result<Option<Selection>, FileChooserError> {
        self.begin_portal(parent).await?.response().await
    }
}

#[cfg(all(test, feature = "dbus-test-support"))]
mod tests {
    use super::*;
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };
    use zbus::{
        Guid,
        connection::{Builder, socket::Channel},
        object_server::SignalEmitter,
    };
    fn sig(v: &Value<'_>) -> String {
        v.value_signature().to_string()
    }
    #[test]
    fn original_options_encode_exact_portal_types() {
        let c = FileChooser {
            mode: Mode::OpenFiles,
            modal: false,
            accept_label: "Pick".into(),
            current_folder: Some("/tmp/path".into()),
            filters: vec![Filter {
                name: "Image".into(),
                patterns: vec!["*.png".into()],
                mime_types: vec!["image/png".into()],
            }],
            current_filter: "Image".into(),
            choices: vec![Choice {
                id: "extras".into(),
                label: "Extra".into(),
                options: vec![("a".into(), "A".into())],
                selected: "a".into(),
            }],
            ..Default::default()
        };
        let opts = options(&c, "token".into());
        assert_eq!(sig(&opts["filters"]), "a(sa(us))");
        assert_eq!(sig(&opts["current_filter"]), "(sa(us))");
        assert_eq!(sig(&opts["choices"]), "a(ssa(ss)s)");
        assert_eq!(sig(&opts["current_folder"]), "ay");
        assert!(bool::try_from(&opts["multiple"]).unwrap());
        assert!(!bool::try_from(&opts["directory"]).unwrap());
        assert!(!bool::try_from(&opts["modal"]).unwrap());
        assert_eq!(
            filter(&c.filters[0]).1,
            vec![(1, "image/png".into()), (0, "*.png".into())]
        );
        assert!(!opts.contains_key("current_file"));
        let path = std::path::PathBuf::from("/tmp/lawn-save-suggested.txt");
        let c = FileChooser {
            mode: Mode::SaveFile,
            current_file: Some(path),
            ..Default::default()
        };
        let o = options(&c, "t".into());
        assert!(o.contains_key("current_name"));
        assert_eq!(path_bytes(Path::new("/tmp/path")), b"/tmp/path\0");
        assert!(!o.contains_key("multiple") && !o.contains_key("directory"));
    }
    struct Handle(Arc<AtomicUsize>);
    #[zbus::interface(name = "org.freedesktop.portal.Request")]
    impl Handle {
        fn close(&self) {
            self.0.fetch_add(1, Ordering::SeqCst);
        }
    }
    struct Fixture(Arc<AtomicUsize>);
    #[zbus::interface(name = "org.freedesktop.portal.FileChooser")]
    impl Fixture {
        async fn open_file(
            &self,
            parent: &str,
            title: &str,
            options: Results,
            #[zbus(signal_emitter)] emitter: SignalEmitter<'_>,
        ) -> zbus::fdo::Result<OwnedObjectPath> {
            assert_eq!(parent, "");
            let token = String::try_from(options["handle_token"].try_clone().unwrap()).unwrap();
            let path = OwnedObjectPath::try_from(format!(
                "{PATH}/request/1_11/{token}{}",
                if title == "Alternate" { "legacy" } else { "" }
            ))
            .unwrap();
            let bus = emitter.connection();
            if title == "Close" {
                bus.object_server()
                    .at(path.clone(), Handle(self.0.clone()))
                    .await
                    .unwrap();
                return Ok(path);
            }
            let results = HashMap::from([
                (
                    "uris",
                    Value::new(vec![
                        "file:///tmp/a%20b.png",
                        "https://invalid.example/ignored",
                    ]),
                ),
                (
                    "current_filter",
                    Value::new(("Images", vec![(0u32, "*.png")])),
                ),
                ("choices", Value::new(vec![("extras", "a")])),
            ]);
            // Response deliberately arrives before the method's return.
            bus.emit_signal(
                None::<&str>,
                path.as_str(),
                REQUEST,
                "Response",
                &(if title == "Reject" { 1u32 } else { 0u32 }, results),
            )
            .await
            .unwrap();
            Ok(path)
        }
        async fn save_file(
            &self,
            parent: &str,
            title: &str,
            options: Results,
            #[zbus(signal_emitter)] emitter: SignalEmitter<'_>,
        ) -> zbus::fdo::Result<OwnedObjectPath> {
            assert_eq!(title, "Save");
            assert!(!options.contains_key("multiple") && !options.contains_key("directory"));
            assert_eq!(
                String::try_from(options["current_name"].try_clone().unwrap()).unwrap(),
                "suggested.txt"
            );
            self.open_file(parent, title, options, emitter).await
        }
    }
    async fn peer(closings: Arc<AtomicUsize>) -> (Connection, Connection) {
        let (a, b) = Channel::pair();
        let guid = Guid::generate();
        let s = Builder::authenticated_socket(a, guid.clone())
            .unwrap()
            .p2p()
            .unique_name(":1.10")
            .unwrap()
            .serve_at(PATH, Fixture(closings))
            .unwrap()
            .build()
            .await
            .unwrap();
        let c = Builder::authenticated_socket(b, guid)
            .unwrap()
            .p2p()
            .unique_name(":1.11")
            .unwrap()
            .build()
            .await
            .unwrap();
        (s, c)
    }
    #[test]
    fn peer_returns_actual_filter_early_response_alternate_path_and_close() {
        async_io::block_on(async {
            let close = Arc::new(AtomicUsize::new(0));
            let (_server, c) = peer(close.clone()).await;
            for title in ["Accept", "Alternate", "Reject", "Save", "Close"] {
                let chooser = FileChooser {
                    title: title.into(),
                    mode: if title == "Save" {
                        Mode::SaveFile
                    } else {
                        Mode::OpenFile
                    },
                    current_file: if title == "Save" {
                        Some("/tmp/suggested.txt".into())
                    } else {
                        None
                    },
                    current_filter: "All files".into(),
                    filters: vec![
                        Filter {
                            name: "All files".into(),
                            patterns: vec!["*".into()],
                            mime_types: vec![],
                        },
                        Filter {
                            name: "Images".into(),
                            patterns: vec!["*.png".into()],
                            mime_types: vec![],
                        },
                    ],
                    ..Default::default()
                };
                let mut request = chooser.begin_on(&c, ":1.10", None).await.unwrap();
                if title == "Close" {
                    // Poll an outstanding response, cancel only the borrowed wait
                    // future, then send the real Close to the portal handle.
                    let interrupted = futures_lite::future::race(request.response(), async {
                        async_io::Timer::after(std::time::Duration::from_millis(1)).await;
                        Err(platform("client close action"))
                    })
                    .await;
                    assert_eq!(interrupted, Err(platform("client close action")));
                    request.close().await.unwrap();
                    assert_eq!(close.load(Ordering::SeqCst), 1);
                } else {
                    let response = futures_lite::future::race(request.response(), async {
                        async_io::Timer::after(std::time::Duration::from_secs(3)).await;
                        Err(platform("response timeout"))
                    })
                    .await
                    .unwrap();
                    if title == "Reject" {
                        assert!(response.is_none())
                    } else {
                        assert_eq!(
                            response.unwrap(),
                            Selection {
                                paths: vec!["/tmp/a b.png".into()],
                                current_filter: "Images".into(),
                                choices: vec![("extras".into(), "a".into())]
                            }
                        );
                    }
                    assert!(request.response().await.is_err());
                    // Closing a fully answered request is a no-op.
                    request.close().await.unwrap();
                }
            }
        })
    }
}
