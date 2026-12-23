// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! Cutefish IPC over zbus. Native typed bodies (including multi-value tuples)
//! replace variadic C++ append/read. Dropping a stream or Slot unregisters it;
//! the transport, owner filtering, marshalling and fds belong to zbus.
use super::dbus_types::{DynamicDeserialize, DynamicType, Variant, VariantMap};
use futures_lite::{StreamExt, future};
use serde::Serialize;
use std::{cell::RefCell, fmt, time::Duration};
pub use zbus::blocking;
pub use zbus::connection::Builder as ConnectionBuilder;
pub use zbus::fdo::{RequestNameFlags, RequestNameReply};
pub use zbus::object_server::{Interface, SignalEmitter};
pub use zbus::proxy::{MethodFlags, SignalStream};
pub use zbus::zvariant;
pub use zbus::{Message, MessageStream, interface};
pub type Reply<T> = Result<T, Error>;
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Error {
    pub name: String,
    pub message: String,
}
impl Error {
    fn new(name: &str, message: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            message: message.into(),
        }
    }
    fn disconnected() -> Self {
        Self::new(
            "org.freedesktop.DBus.Error.Disconnected",
            "No bus connection",
        )
    }
    fn timeout() -> Self {
        Self::new(
            "org.freedesktop.DBus.Error.Timeout",
            "Method call timed out",
        )
    }
}
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.name, self.message)
    }
}
impl std::error::Error for Error {}
impl From<zbus::Error> for Error {
    fn from(e: zbus::Error) -> Self {
        match e {
            zbus::Error::MethodError(name, msg, _) => {
                Self::new(name.as_str(), msg.unwrap_or_default())
            }
            zbus::Error::InputOutput(err) if err.kind() == std::io::ErrorKind::TimedOut => {
                Self::timeout()
            }
            zbus::Error::InputOutput(err)
                if matches!(
                    err.kind(),
                    std::io::ErrorKind::BrokenPipe | std::io::ErrorKind::ConnectionReset
                ) =>
            {
                Self::new("org.freedesktop.DBus.Error.Disconnected", err.to_string())
            }
            zbus::Error::Names(_) | zbus::Error::Variant(_) | zbus::Error::InvalidMatchRule => {
                Self::new("org.freedesktop.DBus.Error.InvalidArgs", e.to_string())
            }
            _ => Self::new("org.freedesktop.DBus.Error.Failed", e.to_string()),
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bus {
    Session,
    System,
}
#[derive(Clone, Debug)]
pub struct Connection(zbus::Connection);
thread_local! {static SESSION:RefCell<Option<Connection>>=const{RefCell::new(None)};static SYSTEM:RefCell<Option<Connection>>=const{RefCell::new(None)};}
impl Connection {
    pub fn from_native(z: zbus::Connection) -> Self {
        Self(z)
    }
    pub fn native(&self) -> &zbus::Connection {
        &self.0
    }
    pub async fn open(bus: Bus) -> Reply<Self> {
        let b = match bus {
            Bus::Session => zbus::connection::Builder::session()?,
            Bus::System => zbus::connection::Builder::system()?,
        };
        Ok(Self(b.build().await?))
    }
    pub async fn address(address: &str) -> Reply<Self> {
        Ok(Self(
            zbus::connection::Builder::address(address)?.build().await?,
        ))
    }
    /// Shared per calling thread. open() above always opens its own connection.
    pub fn session() -> Reply<Self> {
        Self::shared(Bus::Session)
    }
    pub fn system() -> Reply<Self> {
        Self::shared(Bus::System)
    }
    fn shared(bus: Bus) -> Reply<Self> {
        let key = if bus == Bus::Session {
            &SESSION
        } else {
            &SYSTEM
        };
        key.with(|s| {
            if let Some(c) = s.borrow().as_ref() {
                return Ok(c.clone());
            }
            let c = async_io::block_on(Self::open(bus))?;
            *s.borrow_mut() = Some(c.clone());
            Ok(c)
        })
    }
    pub fn unique_name(&self) -> &str {
        self.0.unique_name().map_or("", |s| s.as_str())
    }
    pub fn proxy(&self, service: &str, path: &str, interface: &str) -> Proxy {
        Proxy::new(Some(self.clone()), service, path, interface)
    }
    pub async fn request_name(&self, name: &str) -> Reply<bool> {
        self.request_name_with_flags(name, 4).await
    }
    pub async fn request_name_with_flags(&self, name: &str, flags: u32) -> Reply<bool> {
        let mut f = Default::default();
        for (bit, flag) in [
            (1, RequestNameFlags::AllowReplacement),
            (2, RequestNameFlags::ReplaceExisting),
            (4, RequestNameFlags::DoNotQueue),
        ] {
            if flags & bit != 0 {
                f |= flag;
            }
        }
        match self.0.request_name_with_flags(name, f).await {
            Ok(r) => Ok(matches!(
                r,
                RequestNameReply::PrimaryOwner | RequestNameReply::AlreadyOwner
            )),
            Err(zbus::Error::NameTaken) => Ok(false),
            Err(e) => Err(e.into()),
        }
    }
    pub async fn release_name(&self, name: &str) -> Reply<bool> {
        Ok(self.0.release_name(name).await?)
    }
    pub async fn emit_signal<B: Serialize + DynamicType>(
        &self,
        path: &str,
        interface: &str,
        member: &str,
        body: &B,
    ) -> Reply<()> {
        Ok(self
            .0
            .emit_signal(None::<&str>, path, interface, member, body)
            .await?)
    }
    pub async fn subscribe(&self, rule: &MatchRule) -> Reply<MessageStream> {
        Ok(MessageStream::for_match_rule(rule.build()?, &self.0, None).await?)
    }
    pub async fn watch_name(
        &self,
        name: &str,
        mut callback: impl FnMut(&str) + Send + 'static,
    ) -> Reply<NameWatch> {
        let db = self.proxy(
            "org.freedesktop.DBus",
            "/org/freedesktop/DBus",
            "org.freedesktop.DBus",
        );
        let rule = MatchRule {
            sender: db.service.clone(),
            path: db.path.clone(),
            interface: db.interface.clone(),
            member: "NameOwnerChanged".into(),
            arg0: name.into(),
            ..Default::default()
        };
        let mut updates = self.subscribe(&rule).await?;
        let name = name.to_owned();
        Ok(self.spawn(async move {
            enum Initial {
                Changed(Option<zbus::Result<Message>>),
                Owner(String),
            }
            let first = future::or(async { Initial::Changed(updates.next().await) }, async {
                Initial::Owner(
                    db.call::<_, String>("GetNameOwner", &(name.as_str(),))
                        .await
                        .unwrap_or_default(),
                )
            })
            .await;
            let owner = |m: Message| {
                m.body()
                    .deserialize::<(String, String, String)>()
                    .ok()
                    .map(|(_, _, new)| new)
            };
            match first {
                Initial::Owner(s) => callback(&s),
                Initial::Changed(Some(Ok(m))) => {
                    if let Some(s) = owner(m) {
                        callback(&s)
                    }
                }
                Initial::Changed(_) => return,
            }
            while let Some(Ok(m)) = updates.next().await {
                if let Some(s) = owner(m) {
                    callback(&s)
                }
            }
        }))
    }
    /// Keep the returned Slot while callbacks are wanted. The task runs on
    /// zbus's executor, not the UI thread; marshal UI changes through GPUI.
    pub fn spawn(&self, f: impl std::future::Future<Output = ()> + Send + 'static) -> Slot {
        Slot(Some(self.0.executor().spawn(f, "lawn-dbus")))
    }
}
#[must_use = "dropping the slot cancels its callback"]
#[derive(Default)]
pub struct Slot(Option<zbus::Task<()>>);
impl Slot {
    pub fn reset(&mut self) {
        self.0.take();
    }
    pub fn is_null(&self) -> bool {
        self.0.is_none()
    }
}
pub type NameWatch = Slot;
pub type Match = Slot;
pub type PendingCall = Slot;
#[derive(Clone, Debug, Default)]
pub struct MatchRule {
    pub sender: String,
    pub path: String,
    pub path_namespace: String,
    pub interface: String,
    pub member: String,
    pub arg0: String,
}
impl MatchRule {
    pub fn build(&self) -> Reply<zbus::OwnedMatchRule> {
        let mut r = zbus::MatchRule::builder().msg_type(zbus::message::Type::Signal);
        if !self.sender.is_empty() {
            r = r.sender(self.sender.as_str())?
        }
        if !self.path.is_empty() {
            r = r.path(self.path.as_str())?
        }
        if !self.path_namespace.is_empty() {
            if !self.path.is_empty() {
                return Err(Error::new(
                    "org.freedesktop.DBus.Error.InvalidArgs",
                    "Both path and path_namespace given",
                ));
            }
            r = r.path_namespace(self.path_namespace.as_str())?
        }
        if !self.interface.is_empty() {
            r = r.interface(self.interface.as_str())?
        }
        if !self.member.is_empty() {
            r = r.member(self.member.as_str())?
        }
        if !self.arg0.is_empty() {
            r = r.arg(0, self.arg0.as_str())?
        }
        Ok(r.build().into())
    }
}
#[derive(Clone, Default)]
pub struct Proxy {
    connection: Option<Connection>,
    service: String,
    path: String,
    interface: String,
    timeout: Duration,
    interactive: bool,
}
impl Proxy {
    pub fn new(connection: Option<Connection>, service: &str, path: &str, interface: &str) -> Self {
        Self {
            connection,
            service: service.into(),
            path: path.into(),
            interface: interface.into(),
            ..Default::default()
        }
    }
    pub fn is_valid(&self) -> bool {
        self.connection.is_some()
    }
    pub fn service(&self) -> &str {
        &self.service
    }
    pub fn path(&self) -> &str {
        &self.path
    }
    pub fn interface(&self) -> &str {
        &self.interface
    }
    pub fn set_timeout(&mut self, d: Duration) {
        self.timeout = d
    }
    pub fn set_interactive_authorization_allowed(&mut self, v: bool) {
        self.interactive = v
    }
    async fn inner(&self) -> Reply<zbus::Proxy<'static>> {
        let c = self.connection.as_ref().ok_or_else(Error::disconnected)?;
        Ok(zbus::proxy::Builder::new(c.native())
            .destination(self.service.clone())?
            .path(self.path.clone())?
            .interface(self.interface.clone())?
            .cache_properties(zbus::proxy::CacheProperties::No)
            .build()
            .await?)
    }
    pub async fn call<B: Serialize + DynamicType, R: for<'a> DynamicDeserialize<'a>>(
        &self,
        method: &str,
        body: &B,
    ) -> Reply<R> {
        let proxy = self.inner().await?;
        let flags = if self.interactive {
            MethodFlags::AllowInteractiveAuth.into()
        } else {
            Default::default()
        };
        let call = async {
            proxy
                .call_with_flags::<_, _, R>(method, flags, body)
                .await?
                .ok_or_else(|| Error::new("org.freedesktop.DBus.Error.NoReply", "No reply"))
        };
        let timeout = if self.timeout.is_zero() {
            Duration::from_secs(25)
        } else {
            self.timeout
        };
        future::or(call, async {
            async_io::Timer::after(timeout).await;
            Err(Error::timeout())
        })
        .await
    }
    pub fn call_blocking<B: Serialize + DynamicType, R: for<'a> DynamicDeserialize<'a>>(
        &self,
        method: &str,
        body: &B,
    ) -> Reply<R> {
        async_io::block_on(self.call(method, body))
    }
    pub fn call_async<B, R>(
        &self,
        method: &str,
        body: B,
        done: impl FnOnce(Reply<R>) + Send + 'static,
    ) -> PendingCall
    where
        B: Serialize + DynamicType + Send + Sync + 'static,
        R: for<'a> DynamicDeserialize<'a> + Send + 'static,
    {
        let Some(conn) = &self.connection else {
            return Slot::default();
        };
        let p = self.clone();
        let method = method.to_owned();
        conn.spawn(async move {
            done(p.call(&method, &body).await);
        })
    }
    pub async fn send<B: Serialize + DynamicType>(&self, method: &str, body: &B) -> Reply<()> {
        let f = if self.interactive {
            MethodFlags::AllowInteractiveAuth | MethodFlags::NoReplyExpected
        } else {
            MethodFlags::NoReplyExpected.into()
        };
        self.inner()
            .await?
            .call_with_flags::<_, _, ()>(method, f, body)
            .await?;
        Ok(())
    }
    fn properties(&self) -> Self {
        Self {
            interface: "org.freedesktop.DBus.Properties".into(),
            ..self.clone()
        }
    }
    pub async fn get_property(&self, name: &str) -> Reply<Variant> {
        self.properties()
            .call("Get", &(&self.interface, name))
            .await
    }
    pub async fn get_all(&self) -> Reply<VariantMap> {
        self.properties().call("GetAll", &(&self.interface,)).await
    }
    pub async fn set_property(&self, name: &str, value: &Variant) -> Reply<()> {
        self.properties()
            .call("Set", &(&self.interface, name, value))
            .await
    }
    /// The proxy filters out signals from a different owner with an identical
    /// path/interface. Dropping the returned stream unregisters the match.
    pub async fn signals(&self, member: Option<&str>) -> Reply<SignalStream<'static>> {
        let proxy = self.inner().await?;
        Ok(match member {
            Some(m) => proxy.receive_signal(m.to_owned()).await?,
            None => proxy.receive_all_signals().await?,
        })
    }
    pub async fn on_signal(
        &self,
        member: &str,
        mut callback: impl FnMut(Message) + Send + 'static,
    ) -> Reply<Match> {
        let mut stream = self.signals(Some(member)).await?;
        Ok(self.connection.as_ref().unwrap().spawn(async move {
            while let Some(msg) = stream.next().await {
                callback(msg)
            }
        }))
    }
    pub async fn on_properties_changed(
        &self,
        mut callback: impl FnMut(VariantMap, Vec<String>) + Send + 'static,
    ) -> Reply<Match> {
        let interface = self.interface.clone();
        self.properties()
            .on_signal("PropertiesChanged", move |m| {
                if let Ok((target, changed, invalid)) =
                    m.body().deserialize::<(String, VariantMap, Vec<String>)>()
                    && target == interface
                {
                    callback(changed, invalid)
                }
            })
            .await
    }
    pub async fn introspect(&self) -> Reply<String> {
        let p = Self {
            interface: "org.freedesktop.DBus.Introspectable".into(),
            ..self.clone()
        };
        p.call("Introspect", &()).await
    }
}
/// The typed zbus interface macro supplies the vtable, introspection, standard
/// properties and named errors; no second object-server engine. Unpublish
/// explicitly before replacing the same path/interface.
pub struct Object<I: Interface> {
    connection: Connection,
    path: String,
    published: bool,
    marker: std::marker::PhantomData<I>,
}
impl<I: Interface> Object<I> {
    pub async fn publish(connection: &Connection, path: &str, interface: I) -> Reply<Self> {
        if !connection
            .native()
            .object_server()
            .at(path, interface)
            .await?
        {
            return Err(Error::new(
                "org.freedesktop.DBus.Error.ObjectPathInUse",
                "Interface already exported",
            ));
        }
        Ok(Self {
            connection: connection.clone(),
            path: path.into(),
            published: true,
            marker: std::marker::PhantomData,
        })
    }
    pub async fn unpublish(mut self) -> Reply<()> {
        self.connection
            .native()
            .object_server()
            .remove::<I, _>(self.path.as_str())
            .await?;
        self.published = false;
        Ok(())
    }
}
impl<I: Interface> Drop for Object<I> {
    fn drop(&mut self) {
        if self.published {
            let c = self.connection.clone();
            let p = self.path.clone();
            self.connection
                .native()
                .executor()
                .spawn(
                    async move {
                        let _ = c.native().object_server().remove::<I, _>(p.as_str()).await;
                    },
                    "lawn-dbus-unpublish",
                )
                .detach();
        }
    }
}

/// A raw incoming method may be held for a later response. Copies share the
/// one-reply flag, and calls marked NoReplyExpected send nothing.
#[derive(Clone)]
pub struct MethodCall {
    connection: Connection,
    message: Message,
    replied: std::sync::Arc<std::sync::atomic::AtomicBool>,
}
impl MethodCall {
    pub fn new(connection: Connection, message: Message) -> Reply<Self> {
        if message.message_type() != zbus::message::Type::MethodCall {
            return Err(Error::new(
                "org.freedesktop.DBus.Error.InvalidArgs",
                "Invalid method call",
            ));
        }
        Ok(Self {
            connection,
            message,
            replied: Default::default(),
        })
    }
    pub fn message(&self) -> &Message {
        &self.message
    }
    pub fn is_replied(&self) -> bool {
        self.replied.load(std::sync::atomic::Ordering::Acquire)
    }
    fn take_reply(&self) -> bool {
        !self.replied.swap(true, std::sync::atomic::Ordering::AcqRel)
            && !self
                .message
                .primary_header()
                .flags()
                .contains(zbus::message::Flags::NoReplyExpected)
    }
    pub async fn reply<B: Serialize + DynamicType>(&self, body: &B) -> Reply<()> {
        if self.take_reply() {
            self.connection
                .native()
                .reply(&self.message.header(), body)
                .await?;
        }
        Ok(())
    }
    pub async fn reply_error(&self, name: &str, message: &str) -> Reply<()> {
        if self.take_reply() {
            self.connection
                .native()
                .reply_error(&self.message.header(), name, &(message,))
                .await?;
        }
        Ok(())
    }
}
impl Connection {
    pub async fn send(&self, message: &Message) -> Reply<()> {
        Ok(self.native().send(message).await?)
    }
    pub async fn on_signal(
        &self,
        rule: &MatchRule,
        mut f: impl FnMut(Message) + Send + 'static,
    ) -> Reply<Match> {
        let mut stream = self.subscribe(rule).await?;
        Ok(self.spawn(async move {
            while let Some(Ok(m)) = stream.next().await {
                f(m)
            }
        }))
    }
}
impl Proxy {
    pub async fn property<T: TryFrom<Variant>>(&self, name: &str) -> Reply<Option<T>> {
        Ok(T::try_from(self.get_property(name).await?).ok())
    }
    pub fn get_property_async(
        &self,
        name: &str,
        done: impl FnOnce(Reply<Variant>) + Send + 'static,
    ) -> PendingCall {
        self.properties()
            .call_async("Get", (self.interface.clone(), name.to_owned()), done)
    }
    pub fn get_all_async(
        &self,
        done: impl FnOnce(Reply<VariantMap>) + Send + 'static,
    ) -> PendingCall {
        self.properties()
            .call_async("GetAll", (self.interface.clone(),), done)
    }
    pub fn set_property_async(
        &self,
        name: &str,
        value: Variant,
        done: impl FnOnce(Reply<()>) + Send + 'static,
    ) -> PendingCall {
        self.properties().call_async(
            "Set",
            (self.interface.clone(), name.to_owned(), value),
            done,
        )
    }
}
