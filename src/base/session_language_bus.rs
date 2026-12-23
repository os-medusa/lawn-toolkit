// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! Language service signal subscription. All app state is updated on the
//! receiver's thread; the bus worker neither sets a locale nor touches GPUI.
use super::{
    dbus::{Connection, Error, Proxy, Reply, Slot},
    session_language::{Environment, SessionLanguage},
};
use futures_lite::{StreamExt, future};
use std::collections::HashMap;
pub struct SessionLanguageWatch {
    rx: async_channel::Receiver<Reply<Environment>>,
    _slot: Slot,
}
impl SessionLanguageWatch {
    pub async fn new(connection: &Connection) -> Reply<Self> {
        Self::start(
            connection,
            connection.proxy(
                SessionLanguage::SERVICE,
                SessionLanguage::PATH,
                SessionLanguage::INTERFACE,
            ),
        )
        .await
    }
    pub(crate) async fn start(c: &Connection, p: Proxy) -> Reply<Self> {
        let mut signals = p.signals(Some("languageChanged")).await?;
        let (tx, rx) = async_channel::bounded(1);
        let slot = c.spawn(async move {
            // The original doesn't perform an initial Get. It reads settings
            // on construction and asks for the environment only on the signal.
            'watch: while signals.next().await.is_some() {
                loop {
                    enum Next<T> {
                        Signal(bool),
                        Reply(T),
                    }
                    match future::or(
                        async { Next::Signal(signals.next().await.is_some()) },
                        async { Next::Reply(p.get_property("environment").await) },
                    )
                    .await
                    {
                        Next::Signal(true) => continue, // supersede previous call
                        Next::Signal(false) => break 'watch,
                        Next::Reply(r) => {
                            let reply = r.and_then(|v| {
                                HashMap::<String, String>::try_from(v)
                                    .map(|m| m.into_iter().collect())
                                    .map_err(|e| Error {
                                        name: "org.freedesktop.DBus.Error.InvalidArgs".into(),
                                        message: e.to_string(),
                                    })
                            });
                            if tx.force_send(reply).is_err() {
                                break 'watch;
                            }
                            break;
                        }
                    }
                }
            }
        });
        Ok(Self { rx, _slot: slot })
    }
    /// A property error still calls for checking the region preferences.
    pub async fn next(&self) -> Option<Reply<Environment>> {
        self.rx.recv().await.ok()
    }
    pub fn try_next(&self) -> Option<Reply<Environment>> {
        self.rx.try_recv().ok()
    }
}
#[cfg(all(test, feature = "dbus-test-support"))]
mod tests {
    use super::*;
    use std::sync::{Arc, RwLock};
    struct Language(Arc<RwLock<HashMap<String, String>>>);
    #[zbus::interface(name = "org.cutefish.Services.Language")]
    impl Language {
        #[zbus(property, name = "environment")]
        fn environment(&self) -> HashMap<String, String> {
            self.0.read().unwrap().clone()
        }
    }
    #[test]
    fn original_language_changed_fetches_typed_environment_only_after_signal() {
        futures_lite::future::block_on(async {
            let (a, b) = zbus::connection::socket::Channel::pair();
            let guid = zbus::Guid::generate();
            let entries = Arc::new(RwLock::new(HashMap::new()));
            let s = Connection::from_native(
                zbus::connection::Builder::authenticated_socket(a, guid.clone())
                    .unwrap()
                    .p2p()
                    .unique_name(":1.70")
                    .unwrap()
                    .serve_at(SessionLanguage::PATH, Language(entries.clone()))
                    .unwrap()
                    .build()
                    .await
                    .unwrap(),
            );
            let c = Connection::from_native(
                zbus::connection::Builder::authenticated_socket(b, guid)
                    .unwrap()
                    .p2p()
                    .unique_name(":1.71")
                    .unwrap()
                    .build()
                    .await
                    .unwrap(),
            );
            let w = SessionLanguageWatch::start(
                &c,
                c.proxy(":1.70", SessionLanguage::PATH, SessionLanguage::INTERFACE),
            )
            .await
            .unwrap();
            assert!(w.try_next().is_none());
            entries
                .write()
                .unwrap()
                .insert("LANGUAGE".into(), "ru".into());
            s.emit_signal(
                SessionLanguage::PATH,
                SessionLanguage::INTERFACE,
                "languageChanged",
                &(),
            )
            .await
            .unwrap();
            let update = future::or(w.next(), async {
                async_io::Timer::after(std::time::Duration::from_secs(4)).await;
                None
            })
            .await
            .unwrap()
            .unwrap();
            assert_eq!(update.get("LANGUAGE").map(String::as_str), Some("ru"));
        });
    }
}
