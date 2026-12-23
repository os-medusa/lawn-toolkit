// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! This exercises real zbus dispatch on **in-process** peers only.
#![cfg(feature = "dbus-test-support")]
use futures_lite::StreamExt;
use lawn_toolkit::base::dbus::{Connection, Object, SignalEmitter};
struct Fixture {
    level: i32,
}
#[zbus::interface(name = "org.lawn.Test")]
impl Fixture {
    #[zbus(out_args("text", "positive"))]
    fn named(&self, text: &str, count: i32) -> (String, bool) {
        (text.into(), count > 0)
    }
    fn interactive(&self, #[zbus(header)] header: zbus::message::Header<'_>) -> bool {
        header
            .primary()
            .flags()
            .contains(zbus::message::Flags::AllowInteractiveAuth)
    }
    fn refuse(&self) -> zbus::fdo::Result<()> {
        Err(zbus::fdo::Error::AccessDenied("refused".into()))
    }
    #[zbus(property)]
    fn level(&self) -> i32 {
        self.level
    }
    #[zbus(property)]
    fn set_level(&mut self, v: i32) {
        self.level = v
    }
    #[zbus(signal)]
    async fn changed(emitter: &SignalEmitter<'_>, name: &str) -> zbus::Result<()>;
}
async fn peers() -> (Connection, Connection) {
    use zbus::{
        Guid,
        connection::{Builder, socket::Channel},
    };
    let (a, b) = Channel::pair();
    let guid = Guid::generate();
    let server = Builder::authenticated_socket(a, guid.clone())
        .unwrap()
        .p2p()
        .unique_name(":1.10")
        .unwrap()
        // Builder waits for the object-server dispatch stream to be ready.
        // Subsequent Object::publish calls use this already-running server.
        .serve_at("/org/lawn/Ready", Fixture { level: 0 })
        .unwrap()
        .build()
        .await
        .unwrap();
    let client = Builder::authenticated_socket(b, guid)
        .unwrap()
        .p2p()
        .unique_name(":1.11")
        .unwrap()
        .build()
        .await
        .unwrap();
    (
        Connection::from_native(server),
        Connection::from_native(client),
    )
}
#[test]
fn calls_named_results_introspection_properties_and_errors() {
    async_io::block_on(async {
        let (s, c) = peers().await;
        let object = Object::publish(&s, "/org/lawn/Test", Fixture { level: 7 })
            .await
            .unwrap();
        let p = c.proxy(":1.10", "/org/lawn/Test", "org.lawn.Test");
        let (text, ok): (String, bool) = p.call("Named", &("hi", 2i32)).await.unwrap();
        assert_eq!(text, "hi");
        assert!(ok);
        assert!(!p.call::<_, bool>("Interactive", &()).await.unwrap());
        let mut interactive = p.clone();
        interactive.set_interactive_authorization_allowed(true);
        assert!(
            interactive
                .call::<_, bool>("Interactive", &())
                .await
                .unwrap()
        );
        let xml = p.introspect().await.unwrap();
        assert!(xml.contains("method name=\"Named\""));
        assert!(xml.contains("name=\"positive\""));
        assert!(xml.contains("readwrite"));
        assert_eq!(
            i32::try_from(p.get_property("Level").await.unwrap()).unwrap(),
            7
        );
        p.set_property("Level", &9i32.into()).await.unwrap();
        assert_eq!(
            i32::try_from(&p.get_all().await.unwrap()["Level"]).unwrap(),
            9
        );
        let e = p.call::<_, ()>("Refuse", &()).await.unwrap_err();
        assert_eq!(e.name, "org.freedesktop.DBus.Error.AccessDenied");
        assert_eq!(e.message, "refused");
        let bad = p.call::<_, String>("Named", &("one",)).await.unwrap_err();
        // zbus sends its native named error for a mismatched wire signature.
        // Preserve the remote name and message rather than renaming it.
        assert_eq!(bad.name, "org.freedesktop.zbus.Error");
        assert!(bad.message.contains("Signature mismatch"), "{bad}");
        object.unpublish().await.unwrap();
        assert!(
            p.call::<_, (String, bool)>("Named", &("", 1i32))
                .await
                .is_err()
        );
    });
}
#[test]
fn signals_and_pending_call_lifetime() {
    async_io::block_on(async {
        let (s, c) = peers().await;
        let _object = Object::publish(&s, "/org/lawn/Test", Fixture { level: 3 })
            .await
            .unwrap();
        let p = c.proxy(":1.10", "/org/lawn/Test", "org.lawn.Test");
        let mut stream = p.signals(Some("Changed")).await.unwrap();
        s.emit_signal("/org/lawn/Test", "org.lawn.Test", "Changed", &("hello",))
            .await
            .unwrap();
        let m = futures_lite::future::or(async { stream.next().await }, async {
            async_io::Timer::after(std::time::Duration::from_secs(2)).await;
            None
        })
        .await
        .unwrap();
        assert_eq!(m.body().deserialize::<String>().unwrap(), "hello");
        drop(stream);
        let (tx, rx) = async_channel::bounded(1);
        let mut slot = p.call_async::<_, (String, bool)>("Named", ("reply", 1i32), move |r| {
            tx.try_send(r).unwrap()
        });
        assert_eq!(rx.recv().await.unwrap().unwrap(), ("reply".into(), true));
        slot.reset();
        assert!(slot.is_null());
    });
}
#[test]
fn deferred_method_call_copies_only_reply_once_and_honor_no_reply() {
    async_io::block_on(async {
        use lawn_toolkit::base::dbus::{Message, MethodCall};
        let (server, _client) = peers().await;
        let message = Message::method_call("/", "Deferred")
            .unwrap()
            .with_flags(zbus::message::Flags::NoReplyExpected)
            .unwrap()
            .build(&())
            .unwrap();
        let pending = MethodCall::new(server, message).unwrap();
        let kept = pending.clone();
        assert!(!pending.is_replied());
        kept.reply(&(2u32,)).await.unwrap();
        assert!(pending.is_replied());
        pending
            .reply_error("org.example.Late", "too late")
            .await
            .unwrap();
    });
}

struct Delayed {
    entered: async_channel::Sender<()>,
    finish: async_channel::Receiver<()>,
}
#[zbus::interface(name = "org.lawn.Delayed")]
impl Delayed {
    async fn later(&self) -> u32 {
        self.entered.send(()).await.unwrap();
        let _ = self.finish.recv().await;
        10
    }
}
#[test]
fn dropping_pending_call_prevents_a_late_callback() {
    async_io::block_on(async {
        let (s, c) = peers().await;
        let (entered, event) = async_channel::bounded(1);
        let (finish, resume) = async_channel::bounded(1);
        let _export = Object::publish(
            &s,
            "/org/lawn/Delayed",
            Delayed {
                entered,
                finish: resume,
            },
        )
        .await
        .unwrap();
        let p = c.proxy(":1.10", "/org/lawn/Delayed", "org.lawn.Delayed");
        let (done, answer) = async_channel::bounded(1);
        let pending = p.call_async::<_, u32>("Later", (), move |result| {
            let _ = done.try_send(result);
        });
        event.recv().await.unwrap();
        drop(pending);
        finish.send(()).await.unwrap();
        assert!(
            answer.recv().await.is_err(),
            "dropped callback unexpectedly ran"
        );
    });
}
