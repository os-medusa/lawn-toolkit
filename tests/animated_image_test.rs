// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
use lawn_toolkit::ui::animated_image::Playback;
use std::time::{Duration, Instant};
#[test]
fn delays_pause_finite_loops_and_jump_follow_original() {
    let mut p = Playback::default();
    let start = Instant::now();
    p.set_frames(
        vec![Duration::from_millis(10), Duration::from_millis(50)],
        1,
    );
    assert!(!p.tick(start));
    assert!(!p.tick(start + Duration::from_millis(99)));
    assert!(p.tick(start + Duration::from_millis(100)));
    assert_eq!(p.current_frame(), 1);
    p.set_playing(false);
    p.tick(start + Duration::from_secs(4));
    assert_eq!(p.current_frame(), 1);
    p.set_playing(true);
    p.tick(start + Duration::from_secs(4));
    p.tick(start + Duration::from_millis(4050));
    assert_eq!(p.current_frame(), 0);
    p.tick(start + Duration::from_millis(4400));
    assert_eq!(p.current_frame(), 1);
    assert!(!p.is_playing());
    assert!(p.jump_to_frame(0));
    assert!(!p.jump_to_frame(2));
}
#[test]
fn long_pause_skips_complete_cycles() {
    let mut p = Playback::default();
    p.set_frames(vec![Duration::from_millis(50); 2], -1);
    let now = Instant::now();
    p.tick(now);
    p.tick(now + Duration::from_secs(3600) + Duration::from_millis(55));
    assert_eq!(p.current_frame(), 1);
    assert!(p.is_playing());
}
