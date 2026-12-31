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

#[test]
fn regression_playing_setter_is_idempotent() {
    let mut playback = Playback::default();
    playback.set_frames(vec![Duration::from_millis(50); 3], -1);
    let start = Instant::now();
    playback.tick(start);
    playback.set_playing(true);
    assert!(playback.tick(start + Duration::from_millis(50)));
    assert_eq!(playback.current_frame(), 1);
}

#[test]
fn regression_seek_starts_a_new_frame_clock() {
    let mut playback = Playback::default();
    playback.set_frames(vec![Duration::from_millis(50); 3], -1);
    let start = Instant::now();
    playback.tick(start);
    playback.tick(start + Duration::from_millis(50));
    assert!(playback.jump_to_frame(2));
    assert!(!playback.tick(start + Duration::from_secs(1)));
    assert_eq!(playback.current_frame(), 2);
    assert!(playback.tick(start + Duration::from_millis(1050)));
    assert_eq!(playback.current_frame(), 0);
}
