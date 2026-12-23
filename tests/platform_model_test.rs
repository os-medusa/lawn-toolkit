// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
use lawn_toolkit::{
    base::{file::TemporaryDirectory, settings::Settings},
    ui::{
        application::Application,
        clipboard::{MimeData, TEXT_TYPES, URI_LIST},
        drag::*,
        file_drop_area::{wanted, wanted_paths},
        geometry::SizeF,
        window::{INITIAL_SIZE, MAXIMUM_SIZE},
        window_restore::{SAVE_DELAY, WindowRestore, store_path},
    },
};
use std::{ffi::OsString, path::PathBuf, time::Duration};
fn sz(w: f64, h: f64) -> SizeF {
    SizeF {
        width: w,
        height: h,
    }
}
#[test]
fn mime_keeps_order_binary_data_and_cutefish_text_priority() {
    let mut m = MimeData::default();
    m.set_data("application/octet-stream", vec![0, 255, 0]);
    m.set_data("TEXT", b"old".to_vec());
    m.set_text("new");
    m.set_data("TEXT", b"legacy".to_vec());
    assert_eq!(
        m.formats().collect::<Vec<_>>(),
        ["application/octet-stream", "TEXT", TEXT_TYPES[0]]
    );
    assert_eq!(m.data("application/octet-stream"), Some(&[0, 255, 0][..]));
    assert_eq!(m.text(), Some(b"new".as_slice()));
    assert!(!m.has_format("text/plain"));
    m.set_urls(&["file:///a", "https://example.com/"]);
    assert_eq!(
        m.data(URI_LIST),
        Some(b"file:///a\r\nhttps://example.com/\r\n".as_slice())
    );
    m.set_data(
        URI_LIST,
        b"#x\n\r\nfile:///a\r\n file:x \r\nabc\xff".to_vec(),
    );
    assert_eq!(
        m.urls(),
        [
            b"file:///a".as_slice(),
            b" file:x ".as_slice(),
            b"abc\xff".as_slice()
        ]
    );
}
#[test]
fn packed_drop_actions_prefer_source_and_fall_back_in_original_order() {
    for p in [COPY_ACTION, MOVE_ACTION, ASK_ACTION] {
        let answer = drop_actions(COPY_ACTION | MOVE_ACTION, p);
        assert_eq!(preferred_drop_action(answer), p);
        assert_eq!(taken_drop_action(answer, MOVE_ACTION), MOVE_ACTION);
        assert_eq!(taken_drop_action(answer, 8), p);
    }
    assert_eq!(accepted_drop_actions(COPY_ACTION), COPY_ACTION);
    assert_eq!(
        offered_action(MOVE_ACTION | COPY_ACTION, ASK_ACTION),
        COPY_ACTION
    );
    assert_eq!(offered_action(ASK_ACTION, MOVE_ACTION), ASK_ACTION);
    assert_eq!(offered_action(0, COPY_ACTION), NO_ACTION);
}
#[test]
fn path_drop_preserves_order_and_byte_names() {
    use std::os::unix::ffi::OsStringExt;
    let paths = [
        PathBuf::from("/some name"),
        PathBuf::from(OsString::from_vec(b"/x\xff.txt".to_vec())),
    ];
    assert_eq!(
        wanted_paths(&paths, |s| s.ends_with(".txt")),
        ["file:///x%FF.txt"]
    );
    assert_eq!(
        wanted(
            "  #comment\r\n  file:///a.txt\r\nfile:///b\nhttps://host/x.txt\n",
            |s| s.ends_with(".txt")
        ),
        ["file:///a.txt", "https://host/x.txt"]
    );
}
#[test]
fn application_takes_launch_token_only_once_and_retains_argv() {
    let mut app = Application::new(["lawn".into(), "--show".into()]).with_id("lawn-test");
    assert_eq!(
        app.arguments(),
        [OsString::from("lawn"), OsString::from("--show")]
    );
    assert_eq!(app.application_id(), "lawn-test");
    assert!(app.take_activation_token().is_none());
    app.set_activation_token("one");
    assert_eq!(app.take_activation_token(), Some("one".into()));
    assert_eq!(app.take_activation_token(), None);
}
#[test]
fn restore_clamps_preserves_keys_and_does_not_record_fullscreen() {
    let dir = TemporaryDirectory::new().unwrap();
    let path = dir.path().join("prefs.conf");
    let r = WindowRestore::new(&path, "main");
    assert_eq!(
        r.load(INITIAL_SIZE, SizeF::default(), MAXIMUM_SIZE),
        (INITIAL_SIZE, false)
    );
    r.save_size(sz(903.5, 50.3), false, false).unwrap();
    r.save_maximized(true, false).unwrap();
    r.save_size(sz(1920., 1080.), true, false).unwrap();
    r.save_size(sz(2560., 1600.), false, true).unwrap();
    r.save_maximized(false, true).unwrap();
    assert_eq!(
        r.load(INITIAL_SIZE, sz(250., 300.), sz(800., 620.)),
        (sz(800., 300.), true)
    );
    assert_eq!(
        r.load(INITIAL_SIZE, sz(400., 320.), sz(400., 320.)),
        (sz(400., 320.), false)
    );
    r.save_maximized(false, false).unwrap();
    let s = Settings::new(&path);
    assert!(!s.contains("WindowMaximized/main"));
    assert_eq!(s.size_value("WindowSize/main").unwrap().width, 904);
    assert_eq!(SAVE_DELAY, Duration::from_millis(300));
    assert!(
        store_path("cutefish-files")
            .unwrap()
            .ends_with("cutefish/files.conf")
    );
    assert!(store_path("cutefish-").is_none());
}
