// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause

use lawn_toolkit::base::{
    event_loop::*,
    file::{self, write_atomically},
    file_watcher::FileWatch,
    process::Process,
    timer::Timer,
};
use std::{
    cell::{Cell, RefCell},
    ffi::OsString,
    io::{Read, Write},
    os::{fd::AsFd, unix::net::UnixStream},
    rc::Rc,
    time::Duration,
};
#[test]
fn loop_handle_posts_on_owner_and_drops_after_shutdown() {
    let ev = EventLoop::new().unwrap();
    let outer = std::thread::current().id();
    let h = ev.handle();
    let h2 = h.clone();
    std::thread::spawn(move || {
        assert!(h2.post(move |l| {
            assert_eq!(std::thread::current().id(), outer);
            l.quit(12)
        }))
    })
    .join()
    .unwrap();
    assert_eq!(ev.run().unwrap(), 12);
    drop(ev);
    assert!(!h.post(|_| panic!()));
}
#[test]
fn dispatch_received_defers_new_tasks_and_hooks_can_unwatch() {
    let ev = EventLoop::new().unwrap();
    let (a, mut b) = UnixStream::pair().unwrap();
    let hits = Rc::new(Cell::new(0));
    let hits2 = hits.clone();
    let id = Rc::new(Cell::new(0));
    let id2 = id.clone();
    let read = a.try_clone().unwrap();
    id.set(
        ev.watch(a.as_fd(), libc::EPOLLIN as u32, move |l, _| {
            let mut data = [0];
            (&read).read_exact(&mut data).unwrap();
            l.unwatch(id2.get());
            let h = hits2.clone();
            l.post(move |_| h.set(1));
        })
        .unwrap(),
    );
    b.write_all(b"x").unwrap();
    ev.dispatch_received().unwrap();
    assert_eq!(hits.get(), 0);
    ev.dispatch().unwrap();
    assert_eq!(hits.get(), 1);
}
#[test]
fn timer_expiry_restarts_stops_and_changes_single_shot() {
    let ev = EventLoop::new().unwrap();
    let t = Timer::new(&ev);
    let seen = Rc::new(Cell::new(0));
    let seen2 = seen.clone();
    let weak = Rc::downgrade(&ev);
    t.on_timeout(move |t| {
        let n = seen2.get() + 1;
        seen2.set(n);
        if n == 1 {
            t.set_single_shot(true)
        } else {
            assert!(!t.is_active());
            weak.upgrade().unwrap().quit(0)
        }
    });
    t.start_with(Duration::from_secs(1)).unwrap();
    t.start_with(Duration::from_millis(3)).unwrap();
    ev.start_timer(Duration::from_secs(2), false, |e| e.quit(2))
        .unwrap();
    assert_eq!(ev.run().unwrap(), 0);
    assert_eq!(seen.get(), 2);
}
#[test]
fn watcher_survives_atomic_replacements_and_directory_callbacks() {
    let ev = EventLoop::new().unwrap();
    let t = tempfile::tempdir().unwrap();
    let p = t.path().join("target");
    let n = Rc::new(Cell::new(0));
    let c = n.clone();
    let mut watch = FileWatch::file(&ev, &p, move || c.set(c.get() + 1)).unwrap();
    let names = Rc::new(RefCell::new(Vec::new()));
    let n2 = names.clone();
    let _dir = FileWatch::directory(
        &ev,
        t.path(),
        move |s| n2.borrow_mut().push(s.to_owned()),
        None,
    )
    .unwrap();
    for s in ["first", "second"] {
        let before = n.get();
        write_atomically(&p, s).unwrap();
        ev.dispatch().unwrap();
        assert!(n.get() > before);
    }
    assert!(names.borrow().iter().any(|s| s == "target"));
    let before = n.get();
    write_atomically(t.path().join("other"), "skip").unwrap();
    ev.dispatch().unwrap();
    assert_eq!(n.get(), before);
    watch.reset();
    write_atomically(&p, "third").unwrap();
    ev.dispatch().unwrap();
    assert_eq!(n.get(), before);
}
#[test]
fn subprocess_streaming_big_input_output_and_echo() {
    let ev = EventLoop::new().unwrap();
    let p = Process::new(&ev);
    let data = vec![b'a'; 300000];
    p.set_standard_input(&data);
    p.set_standard_input_open(true);
    let finish = Rc::new(Cell::new(None));
    let f = finish.clone();
    p.on_finished(move |_, c, k| f.set(Some((c, k))));
    p.start("cat", &[] as &[&str]).unwrap();
    assert!(p.write_standard_input(b"tail"));
    p.close_standard_input();
    assert!(!p.write_standard_input(b"late"));
    assert!(p.wait_for_finished(Duration::from_secs(5)).unwrap());
    assert_eq!(p.standard_output(), [data.as_slice(), b"tail"].concat());
    assert_eq!(finish.get(), Some((0, false)));
    assert!(p.standard_error().is_empty());
}
#[test]
fn subprocess_exit_output_context_and_failures() {
    let ev = EventLoop::new().unwrap();
    let p = Process::new(&ev);
    assert!(p.start("nonexistent-lawn-command", &[] as &[&str]).is_err());
    assert!(!p.is_running());
    p.set_environment(vec![("MY_TEST".into(), OsString::from("value"))]);
    p.set_working_directory("/tmp");
    let seen = Rc::new(RefCell::new(Vec::<u8>::new()));
    let s = seen.clone();
    p.on_standard_error(move |_, b| s.borrow_mut().extend_from_slice(b));
    let weak = Rc::downgrade(&ev);
    p.on_finished(move |_, code, sig| {
        assert!(!sig);
        weak.upgrade().unwrap().quit(code)
    });
    p.start(
        "/bin/sh",
        &[
            "-c",
            "printf '%s:%s:' \"$MY_TEST\" \"${HOME:-none}\"; pwd; printf err >&2; exit 3",
        ],
    )
    .unwrap();
    assert_eq!(ev.run().unwrap(), 3);
    assert_eq!(p.standard_output(), b"value:none:/tmp\n");
    assert_eq!(&*seen.borrow(), b"err");
}
#[test]
fn subprocess_times_out_signals_and_oom_only_negative() {
    let ev = EventLoop::new().unwrap();
    let p = Process::new(&ev);
    let result = Rc::new(Cell::new(None));
    let r = result.clone();
    p.on_finished(move |_, c, k| r.set(Some((c, k))));
    p.start("sleep", &["4"]).unwrap();
    assert!(!p.wait_for_finished(Duration::from_millis(5)).unwrap());
    assert!(p.terminate());
    assert!(p.wait_for_finished(Duration::from_secs(2)).unwrap());
    assert_eq!(result.get(), Some((libc::SIGTERM, true)));
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("score");
    let c = std::ffi::CString::new(path.as_os_str().as_encoded_bytes()).unwrap();
    for (s, want) in [("-20\n", "0"), ("0\n", "0\n"), ("20\n", "20\n")] {
        write_atomically(&path, s).unwrap();
        lawn_toolkit::base::process::drop_oom_protection(&c);
        assert_eq!(file::read(&path).unwrap(), want.as_bytes());
    }
}
