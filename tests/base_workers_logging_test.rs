// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause

use lawn_toolkit::base::{
    event_loop::EventLoop,
    logging::{self, LogCategory, LogLevel::*},
    thread_pool::ThreadPool,
};
use std::{
    cell::RefCell,
    rc::Rc,
    sync::{Arc, Mutex, mpsc},
    time::Duration,
};
#[test]
fn foreground_result_supports_non_send_state_and_detach() {
    let ev = EventLoop::new().unwrap();
    let pool = ThreadPool::new(1);
    let owner = std::thread::current().id();
    let result = Rc::new(RefCell::new(vec![]));
    let r = result.clone();
    let weak = Rc::downgrade(&ev);
    let mut j = pool.run(
        &ev,
        move || {
            assert_ne!(std::thread::current().id(), owner);
            Box::new(42)
        },
        move |v| {
            assert_eq!(std::thread::current().id(), owner);
            r.borrow_mut().push(*v);
            weak.upgrade().unwrap().quit(3)
        },
    );
    assert!(j.is_pending());
    j.detach();
    ev.start_timer(Duration::from_secs(3), false, |e| e.quit(4))
        .unwrap();
    assert_eq!(ev.run().unwrap(), 3);
    assert_eq!(&*result.borrow(), &[42]);
}
#[test]
fn pool_cancel_drops_result_not_work_and_shutdown_drops_queue() {
    let ev = EventLoop::new().unwrap();
    let pool = ThreadPool::new(1);
    let (tx, rx) = mpsc::channel();
    let job = pool.run(&ev, move || tx.send(1).unwrap(), |_| panic!("cancelled"));
    drop(job);
    assert_eq!(rx.recv_timeout(Duration::from_secs(3)).unwrap(), 1);
    pool.shutdown();
    ev.dispatch().unwrap();
    let (tx, rx) = mpsc::channel();
    pool.post(move || tx.send(()).unwrap());
    assert!(rx.try_recv().is_err());
}
#[test]
fn thread_pool_result_does_not_retain_loop() {
    let ev = EventLoop::new().unwrap();
    let pool = ThreadPool::new(1);
    let (tx, rx) = mpsc::channel();
    let mut job = pool.run(&ev, move || rx.recv().unwrap(), |_| panic!("late"));
    job.detach();
    let weak = Rc::downgrade(&ev);
    drop(ev);
    assert!(weak.upgrade().is_none());
    tx.send(2).unwrap();
    pool.shutdown();
}
#[test]
fn log_rules_lazy_arguments_and_handler() {
    logging::set_rules("");
    let c = LogCategory::new("lawn.io.test", Info);
    assert!(!c.is_enabled(Debug));
    let n = Arc::new(Mutex::new(vec![]));
    let a = n.clone();
    logging::set_handler(Some(Arc::new(move |c, l, s| {
        a.lock().unwrap().push(logging::format_line(c, l, s))
    })));
    c.log(Debug, |_| panic!("disabled formatting"));
    logging::set_rules("lawn.*.debug=true;*io*.warning=false;ignored=?");
    assert!(c.is_enabled(Debug));
    assert!(!c.is_enabled(Warning));
    let later = LogCategory::new("lawn.io.later", Info);
    assert!(later.is_enabled(Debug));
    c.log(Debug, |s| {
        s.append("data").append(12).no_space().append("px");
    });
    assert_eq!(&*n.lock().unwrap(), &["lawn.io.test: data 12px"]);
    logging::set_rules("*=false");
    assert!(c.is_enabled(Fatal));
    assert!(!c.is_enabled(Info));
    logging::set_handler(None);
    logging::set_rules("");
}
