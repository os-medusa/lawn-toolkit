// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause

use lawn_toolkit::base::{
    event_loop::EventLoop,
    file::write_atomically,
    geometry::{Point, Size},
    local_socket::{LocalServer, LocalSocket},
    settings::{Rect, Settings},
};
use std::{
    cell::{Cell, RefCell},
    io::{Read, Write},
    os::unix::net::{UnixListener, UnixStream},
    rc::Rc,
    time::Duration,
};
#[test]
fn settings_writes_reference_bytes_and_reads_them() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("our.conf");
    {
        let mut s = Settings::new(&p);
        s.set_value("top", "plain");
        s.set_int("General/inGroup", 1);
        s.set_size("WindowSize/Main", Size::new(800, 600));
        s.set_bool("WindowMaximized/Main", true);
        for (n, v) in [
            ("double", 0.07772229381443299),
            ("double2", 1.5),
            ("double3", 1e20),
            ("double4", 100.),
        ] {
            s.set_double(&format!("Values/{n}"), v)
        }
        s.set_int("Values/int", 42);
        s.set_int("Values/negative", -7);
        s.set_bool("Values/bool", false);
        s.set_string_list("Values/list", &["a", "b c", "d,e", " lead", "@x"]);
        s.set_string_list("Values/emptyList", &[] as &[&str]);
        s.set_string_list("Values/oneList", &["solo"]);
        for (k, v) in [
            ("at", "@start"),
            ("quote", "say \"hi\"; ok = yes"),
            ("escapes", "tab\there\nnew\\back"),
            ("unicode", "中文 é"),
            ("control", "a\x01b\x029"),
            ("trailing", "space "),
            ("empty", ""),
        ] {
            s.set_value(&format!("Values/{k}"), v)
        }
        s.set_point("Values/point", Point::new(3, -4));
        s.set_rect(
            "Values/rect",
            Rect {
                x: 1,
                y: 2,
                width: 30,
                height: 40,
            },
        );
        s.set_value("Odd Key/with space", "v");
        s.set_value("Odd Key/semi;colon=", "w");
        s.set_value("Deep/a/b", "nested");
        s.sync().unwrap();
    }
    assert_eq!(
        std::fs::read(&p).unwrap(),
        include_bytes!("fixtures/base_qsettings.conf")
    );
    let s = Settings::new(p);
    assert_eq!(s.size_value("WindowSize/Main"), Some(Size::new(800, 600)));
    assert_eq!(
        s.string_list_value("Values/list", &[]),
        ["a", "b c", "d,e", " lead", "@x"]
    );
    assert_eq!(s.string_value("Values/control", ""), "a\x01b\x029");
    assert_eq!(s.child_keys(""), ["top"]);
    assert_eq!(s.double_value("Values/double3", 0.), 1e20);
}
#[test]
fn settings_unknown_bytes_crlf_and_merge_on_sync() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("prefs");
    {
        let s = Settings::new(&p);
        assert!(!s.contains("x"));
    }
    assert!(!p.exists());
    write_atomically(
        &p,
        br#"[General]
bytes=@ByteArray(\x1\xff)
opaque=@Variant(\x80\0\0raw)
"#,
    )
    .unwrap();
    let mut s = Settings::new(&p);
    assert_eq!(s.bytes_value("bytes"), Some(vec![1, 255]));
    s.set_int("Ours/a", 1);
    {
        let mut other = Settings::new(&p);
        other.set_value("Theirs/b", "external");
    }
    s.sync().unwrap();
    let mut other = Settings::new(&p);
    assert_eq!(other.string_value("Theirs/b", ""), "external");
    assert_eq!(
        s.raw_value("opaque"),
        Some(br"@Variant(\x80\0\0raw)" as &[u8])
    );
    other.set_string_list("Desks/Names", &["", "", "Music"]);
    other.set_value("X/中文", "ø");
    other.remove("Ours");
    other.sync().unwrap();
    s.reload();
    assert_eq!(s.string_value("X/中文", ""), "ø");
    assert!(!s.contains("Ours/a"));
    assert_eq!(s.string_list_value("Desks/Names", &[]), ["", "", "Music"]);
    write_atomically(&p, b"[Group]\r\nlong=first \\\r\nsecond\r\nnext=x\r\n").unwrap();
    s.reload();
    assert_eq!(s.string_value("Group/long", ""), "first second");
}
#[test]
fn local_socket_large_write_read_and_disconnect() {
    let ev = EventLoop::new().unwrap();
    let s = LocalSocket::new(&ev);
    let (a, mut b) = UnixStream::pair().unwrap();
    s.adopt(a).unwrap();
    let bytes = vec![b'x'; 1 << 20];
    assert!(s.write(&bytes));
    let size = bytes.len();
    let worker = std::thread::spawn(move || {
        let mut buf = vec![0; size];
        b.read_exact(&mut buf).unwrap();
        assert!(buf.iter().all(|b| *b == b'x'));
        b.write_all(b"reply").unwrap()
    });
    let result = Rc::new(RefCell::new(vec![]));
    let c = result.clone();
    s.on_ready_read(move |s| c.borrow_mut().extend(s.read_all()));
    let weak = Rc::downgrade(&ev);
    s.on_disconnected(move |_| weak.upgrade().unwrap().quit(7));
    ev.start_timer(Duration::from_secs(3), false, |ev| ev.quit(-1))
        .unwrap();
    assert_eq!(ev.run().unwrap(), 7);
    worker.join().unwrap();
    assert_eq!(&*result.borrow(), b"reply");
    assert!(!s.is_connected());
    assert!(!s.write(b"late"));
}
#[test]
#[ignore = "requires pathname Unix bind; run explicitly on an unrestricted Linux test host"]
fn local_server_stale_vs_live_and_owned_connection() {
    let ev = EventLoop::new().unwrap();
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("s");
    drop(UnixListener::bind(&p).unwrap());
    let server = LocalServer::new(&ev);
    server.listen(&p).unwrap();
    let other = LocalServer::new(&ev);
    assert!(!other.listen(&p).is_ok());
    let probes = Rc::new(Cell::new(0));
    let c = probes.clone();
    server.on_new_connection(move |_| c.set(c.get() + 1));
    ev.dispatch().unwrap();
    let accepted = Rc::new(RefCell::new(None));
    let save = accepted.clone();
    server.on_new_connection(move |c| *save.borrow_mut() = Some(c));
    let client = LocalSocket::new(&ev);
    client.connect_to_path(&p).unwrap();
    client.write(b"hello");
    ev.dispatch().unwrap();
    let mut buf = [0; 5];
    accepted
        .borrow_mut()
        .as_mut()
        .unwrap()
        .read_exact(&mut buf)
        .unwrap();
    assert_eq!(&buf, b"hello");
    server.close();
    assert!(!p.exists());
}
