// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! Read-only appearance settings from cutefish-services. The original service
//! name and wire properties are intentionally unchanged.
use super::theme::{Theme, accent};
use crate::base::{
    dbus::{Connection, Error, Reply, Slot},
    dbus_types::VariantMap,
};
use futures_lite::{StreamExt, future};
pub const SERVICE: &str = "org.cutefish.Services";
pub const PATH: &str = "/org/cutefish/Services/Appearance";
pub const INTERFACE: &str = "org.cutefish.Services.Appearance";
pub fn affects_theme(member: &str) -> bool {
    !member.is_empty()
        && !["allpaper", "ursor", "ackground"]
            .iter()
            .any(|s| member.contains(s))
}
/// Unknown keys and mistyped properties are ignored. Properties omitted by
/// the service retain their old font/mode/flags; the original resets its
/// accent index to blue before every GetAll reply.
pub fn theme_from_properties(current: &Theme, properties: &VariantMap) -> Theme {
    let boolean = |k: &str, fallback| {
        properties
            .get(k)
            .and_then(|v| bool::try_from(v).ok())
            .unwrap_or(fallback)
    };
    let string = |k: &str| properties.get(k).and_then(|v| <&str>::try_from(v).ok());
    let mut theme = if boolean("isDarkMode", current.dark_mode) {
        Theme::dark()
    } else {
        Theme::light()
    };
    let accents = [
        accent::BLUE,
        accent::RED,
        accent::GREEN,
        accent::PURPLE,
        accent::PINK,
        accent::ORANGE,
        accent::GREY,
    ];
    let index = properties
        .get("accentColor")
        .and_then(|v| i32::try_from(v).ok())
        .unwrap_or(0);
    if let Ok(index) = usize::try_from(index)
        && let Some(c) = accents.get(index)
    {
        theme.highlight = *c
    }
    theme.font_point_size = properties
        .get("systemFontPointSize")
        .and_then(|v| f64::try_from(v).ok())
        .filter(|n| *n > 0.)
        .unwrap_or(current.font_point_size);
    theme.font_family = string("systemFont")
        .unwrap_or(&current.font_family)
        .to_owned();
    theme.fixed_font_family = string("systemFixedFont")
        .unwrap_or(&current.fixed_font_family)
        .to_owned();
    theme.icon_theme = string("iconTheme")
        .filter(|v| !v.is_empty())
        .unwrap_or(&current.icon_theme)
        .to_owned();
    theme.continuous_corners = boolean("continuousCorners", current.continuous_corners);
    theme.colored_window_controls =
        boolean("coloredWindowControls", current.colored_window_controls);
    theme
}
pub struct AppearanceWatcher {
    updates: async_channel::Receiver<Reply<VariantMap>>,
    _task: Slot,
}
impl AppearanceWatcher {
    /// Install the signal match before querying. Settings may arrive while
    /// the caller does other work, but are not applied behind its back.
    pub async fn new(connection: &Connection) -> Reply<Self> {
        let proxy = connection.proxy(SERVICE, PATH, INTERFACE);
        Self::start(connection, proxy).await
    }
    async fn start(connection: &Connection, proxy: crate::base::dbus::Proxy) -> Reply<Self> {
        let mut signals = proxy.signals(None).await?;
        let (out, updates) = async_channel::bounded(1);
        let task = connection.spawn(async move {
            enum Next {
                Refresh,
                Closed,
                Reply(Reply<VariantMap>),
            }
            loop {
                let watch = async {
                    loop {
                        match signals.next().await {
                            Some(signal) => {
                                if signal
                                    .header()
                                    .member()
                                    .is_some_and(|m| affects_theme(m.as_str()))
                                {
                                    return Next::Refresh;
                                }
                            }
                            None => return Next::Closed,
                        }
                    }
                };
                // A relevant change supersedes an outstanding GetAll.
                match future::or(watch, async { Next::Reply(proxy.get_all().await) }).await {
                    Next::Refresh => continue,
                    Next::Closed => break,
                    Next::Reply(reply) => {
                        if (reply.is_ok() || out.is_empty()) && out.force_send(reply).is_err() {
                            break;
                        }
                    }
                }
                loop {
                    match signals.next().await {
                        None => return,
                        Some(m) => {
                            if m.header()
                                .member()
                                .is_some_and(|v| affects_theme(v.as_str()))
                            {
                                break;
                            }
                        }
                    }
                }
            }
        });
        Ok(Self {
            updates,
            _task: task,
        })
    }
    /// No manual advance is needed: the native bus executor is already running.
    /// Pull the next reply only when the host is ready to apply it.
    pub fn try_settings(&self) -> Option<Reply<VariantMap>> {
        self.updates.try_recv().ok()
    }
    pub async fn wait_for_settings(&self) -> Reply<VariantMap> {
        self.updates.recv().await.map_err(|_| Error {
            name: "org.freedesktop.DBus.Error.Disconnected".into(),
            message: "Appearance watcher closed".into(),
        })?
    }
    pub fn wait_for_settings_blocking(&self) -> Reply<VariantMap> {
        async_io::block_on(self.wait_for_settings())
    }
    /// Updates GPUI's theme on the UI thread only. Keep the returned task;
    /// dropping it ends the subscription. Await/apply the first settings before
    /// opening a window when the first frame must already use the new theme.
    #[cfg(feature = "gpui-fast")]
    pub fn follow(self, cx: &mut gpui::App) -> gpui::Task<()> {
        cx.spawn(async move |cx| {
            while let Ok(reply) = self.updates.recv().await {
                if let Ok(props) = reply {
                    cx.update(|cx| {
                        let theme = theme_from_properties(Theme::current(cx), &props);
                        Theme::set_current(theme, cx)
                    })
                }
            }
        })
    }
}

#[cfg(all(test, feature = "dbus-test-support"))]
mod tests {
    use super::*;
    use std::sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    };
    struct Settings(Arc<AtomicBool>);
    #[zbus::interface(name = "org.cutefish.Services.Appearance")]
    impl Settings {
        #[zbus(property, name = "isDarkMode")]
        fn dark(&self) -> bool {
            self.0.load(Ordering::Acquire)
        }
        #[zbus(property, name = "accentColor")]
        fn accent(&self) -> i32 {
            2
        }
    }
    #[test]
    fn read_before_first_frame_and_refresh_after_service_signal() {
        async_io::block_on(async {
            let (a, b) = zbus::connection::socket::Channel::pair();
            let guid = zbus::Guid::generate();
            let dark = Arc::new(AtomicBool::new(false));
            let s = Connection::from_native(
                zbus::connection::Builder::authenticated_socket(a, guid.clone())
                    .unwrap()
                    .p2p()
                    .unique_name(":1.10")
                    .unwrap()
                    .serve_at(PATH, Settings(dark.clone()))
                    .unwrap()
                    .build()
                    .await
                    .unwrap(),
            );
            let c = Connection::from_native(
                zbus::connection::Builder::authenticated_socket(b, guid)
                    .unwrap()
                    .p2p()
                    .unique_name(":1.11")
                    .unwrap()
                    .build()
                    .await
                    .unwrap(),
            );
            let watcher = AppearanceWatcher::start(&c, c.proxy(":1.10", PATH, INTERFACE))
                .await
                .unwrap();
            let first =
                theme_from_properties(&Theme::light(), &watcher.wait_for_settings().await.unwrap());
            assert!(!first.dark_mode);
            assert_eq!(first.highlight, accent::GREEN);
            dark.store(true, Ordering::Release);
            s.emit_signal(PATH, INTERFACE, "darkModeChanged", &())
                .await
                .unwrap();
            let reply = future::or(async { Some(watcher.wait_for_settings().await) }, async {
                async_io::Timer::after(std::time::Duration::from_secs(2)).await;
                None
            })
            .await
            .expect("appearance update");
            assert!(theme_from_properties(&first, &reply.unwrap()).dark_mode);
        });
    }
}
