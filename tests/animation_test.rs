// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
use lawn_toolkit::ui::animation::{Animation, Easing};
use std::{cell::Cell, rc::Rc, time::Duration};
fn at(ms: u64) -> u64 {
    1_000_000_000 + ms * 1_000_000
}
#[test]
fn follows_frame_times_and_alternates_exactly() {
    let mut a = Animation::new();
    a.duration = Duration::from_millis(1200);
    a.loops = Animation::INFINITE;
    a.alternating = true;
    a.start();
    assert_eq!(a.tick(at(0)), Some(0.));
    assert_eq!(a.tick(at(600)), Some(0.5));
    assert_eq!(a.tick(at(1500)), Some(0.9375));
}
#[test]
fn pause_and_resume_reanchor_elapsed_time() {
    let mut a = Animation::new();
    a.duration = Duration::from_millis(1000);
    a.easing = Easing::Linear;
    a.start();
    a.tick(at(0));
    assert_eq!(a.tick(at(250)), Some(0.25));
    a.pause();
    assert!(a.is_running());
    assert_eq!(a.tick(at(5000)), None);
    a.resume();
    assert_eq!(a.tick(at(6000)), Some(0.25));
    assert_eq!(a.tick(at(6500)), Some(0.75));
}
#[test]
fn finish_emitted_once_and_even_loop_ends_at_zero() {
    let mut a = Animation::new();
    let n = Rc::new(Cell::new(0));
    let c = n.clone();
    a.on_finished = Some(Box::new(move || c.set(c.get() + 1)));
    a.duration = Duration::from_millis(100);
    a.start();
    a.tick(at(0));
    assert_eq!(a.tick(at(150)), Some(1.));
    assert!(!a.is_running());
    assert_eq!(a.tick(at(250)), None);
    assert_eq!(n.get(), 1);
    a.loops = 2;
    a.alternating = true;
    a.start();
    a.tick(at(500));
    assert_eq!(a.tick(at(700)), Some(0.));
}
