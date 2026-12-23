// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! Cached org.cutefish.Keyboard1 shortcutConvention. Before the service
//! returns a value (including when there is no session bus) the answer is
//! false. The session's signal/NameOwnerChanged bridge can call update after
//! refreshing the property. The optional watcher below subscribes via zbus.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ShortcutConvention {
    command: bool,
}
impl ShortcutConvention {
    pub const SERVICE: &'static str = "org.cutefish.Keyboard1";
    pub const PATH: &'static str = "/org/cutefish/Keyboard1";
    pub const PROPERTY: &'static str = "shortcutConvention";
    pub const CHANGED: &'static str = "shortcutConventionChanged";
    pub fn command_keys(self) -> bool {
        self.command
    }
    /// An error doesn't reset the last successful property value.
    pub fn update(&mut self, value: Option<&str>) {
        if let Some(value) = value {
            self.command = value == "command"
        }
    }
}

#[cfg(feature = "dbus")]
mod watcher {
    use super::ShortcutConvention;
    use crate::base::dbus::{Connection, Reply, Slot};
    use std::sync::{Arc, Mutex};
    pub struct ShortcutConventionWatcher {
        model: Arc<Mutex<ShortcutConvention>>,
        _signal: Slot,
        _owner: Slot,
        _pending: Arc<Mutex<Option<Slot>>>,
    }
    impl ShortcutConventionWatcher {
        pub async fn new(connection: &Connection) -> Reply<Self> {
            let name = ShortcutConvention::SERVICE;
            let proxy = connection.proxy(name, ShortcutConvention::PATH, name);
            let model = Arc::new(Mutex::new(ShortcutConvention::default()));
            let pending = Arc::new(Mutex::new(None));
            let refresh = {
                let c = connection.clone();
                let p = proxy.clone();
                let pending = pending.clone();
                let model = model.clone();
                Arc::new(move || {
                    let p = p.clone();
                    let model = model.clone();
                    let mut slot = pending.lock().unwrap();
                    slot.take();
                    *slot = Some(c.spawn(async move {
                        if let Ok(v) = p.get_property(ShortcutConvention::PROPERTY).await {
                            model
                                .lock()
                                .unwrap()
                                .update(Some(<&str>::try_from(&v).unwrap_or_default()));
                        }
                    }));
                })
            };
            let notify = refresh.clone();
            let signal = proxy
                .on_signal(ShortcutConvention::CHANGED, move |_| notify())
                .await?;
            let owner = connection
                .watch_name(name, move |name| {
                    if !name.is_empty() {
                        refresh()
                    }
                })
                .await?;
            Ok(Self {
                model,
                _signal: signal,
                _owner: owner,
                _pending: pending,
            })
        }
        pub fn command_keys(&self) -> bool {
            self.model.lock().unwrap().command_keys()
        }
    }
}
#[cfg(feature = "dbus")]
pub use watcher::ShortcutConventionWatcher;
