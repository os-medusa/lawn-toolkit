// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause

// Test inputs come from tests/base/{json,property_list,file,user_directory}_test.cpp.
use lawn_toolkit::base::{
    file,
    json::Value as J,
    paths::{self, UserDirectory::*},
    property_list as pl,
};
use std::{
    io::Write,
    os::unix::fs::{MetadataExt, PermissionsExt, symlink},
    path::Path,
};
#[test]
fn json_keeps_order_escapes_and_exact_output() {
    let v = J::parse(r#"{"b":"\ud83d\ude00","a":1,"a":1.5,"v":[]}"#).unwrap();
    assert_eq!(v["b"].as_str(""), "😀");
    assert_eq!(v.size(), 3);
    assert_eq!(v.serialize(true), r#"{"b":"😀","a":1.5,"v":[]}"#);
    assert_eq!(
        v.serialize(false),
        "{\n    \"b\": \"😀\",\n    \"a\": 1.5,\n    \"v\": [\n    ]\n}\n"
    );
    assert!(matches!(v["missing"], J::Null));
}
#[test]
fn json_numeric_limits_invalid_json_and_max_depth() {
    let v = J::parse("[1e400,-1e400,1e-400,-1e-400,-2.5,1234567890123456789e300]").unwrap();
    assert_eq!(v[0].to_double(0.), f64::INFINITY);
    assert_eq!(v[1].to_int(42), 42);
    assert!(v[3].to_double(1.).is_sign_negative());
    assert_eq!(v[4].to_int(0), -3);
    assert_eq!(v[5].serialize(true), "null");
    assert_eq!(J::Number(1e19).to_int(0), i64::MAX);
    for s in [
        "",
        "{",
        "[1,]",
        r#"{"a" 1}"#,
        "01",
        "1.",
        r#""\x""#,
        r#""\ud800""#,
        "nul",
        "[1] 2",
        "[true false]",
    ] {
        assert!(J::parse(s).is_none(), "{s}")
    }
    for (n, ok) in [(1024, true), (1025, false)] {
        let s = format!("{}0{}", "[".repeat(n), "]".repeat(n));
        let v = J::parse(&s);
        assert_eq!(v.is_some(), ok);
        if let Some(v) = v {
            assert_eq!(v.serialize(true), s)
        }
    }
}
#[test]
fn plist_xml_and_dictionary_keys() {
    let text=br#"<?xml version="1.0"?><!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd"><plist><dict><key>Title</key><string>Tom &amp; Jerry &#x263a;</string><key>Name</key><string><![CDATA[a<b>]]></string><key>On</key><string>YES</string><key>items</key><array><string>a</string><integer>3</integer><string>b</string></array></dict></plist>"#;
    let v = pl::read(text).unwrap();
    assert_eq!(v.string("Title"), "Tom & Jerry ☺");
    assert!(v.flag("On"));
    assert_eq!(v.find("items").unwrap().strings(), ["a", "b"]);
    assert_eq!(pl::root_strings(text).unwrap()["Name"], "a<b>");
    for s in [
        "<dict><key>a</key></dict>",
        "<string>&bogus;</string>",
        "<dict><key>x</key><string>b</dict>",
    ] {
        assert!(pl::read(s.as_bytes()).is_none());
    }
}
fn bplist(objects: &[&[u8]]) -> Vec<u8> {
    let mut data = b"bplist00".to_vec();
    let mut offsets = vec![];
    for o in objects {
        offsets.extend((data.len() as u16).to_be_bytes());
        data.extend(*o)
    }
    let table = data.len() as u64;
    data.extend(offsets);
    data.extend([0, 0, 0, 0, 0, 0, 2, 1]);
    data.extend((objects.len() as u64).to_be_bytes());
    data.extend(0u64.to_be_bytes());
    data.extend(table.to_be_bytes());
    data
}
#[test]
fn plist_binary_nested_latin1_utf16_dangling_and_invalid() {
    let b = bplist(&[
        b"\xd3\x01\x02\x03\x04\x05\x06",
        b"\x51x",
        b"\x51y",
        b"\x51z",
        b"\x51\xe9",
        b"\x62\xd8\x3d\xde\x00",
        b"\x09",
    ]);
    let v = pl::read(&b).unwrap();
    assert_eq!(v.string("x"), "é");
    assert_eq!(v.string("y"), "😀");
    assert!(v.flag("z"));
    for n in 0..b.len() {
        assert!(pl::root_strings(&b[..n]).is_none())
    }
    let b = bplist(&[b"\xd1\x01\x09", b"\x51x"]);
    assert_eq!(pl::read(&b).unwrap().find("x"), Some(&pl::Value::Other));
    assert!(pl::read(&bplist(&[b"\xa1\x00"])).is_none());
}
#[test]
fn plist_value_budget() {
    let mut objects: Vec<Vec<u8>> = (0..22).map(|i| vec![0xa2, i + 1, i + 1]).collect();
    objects.push(b"\x51x".to_vec());
    assert!(
        pl::read(&bplist(
            &objects.iter().map(Vec::as_slice).collect::<Vec<_>>()
        ))
        .is_none()
    );
}
#[test]
fn atomic_replacement_preserves_symlinks_permissions_and_temp_cleanup() {
    let dir = file::temporary_directory(std::env::temp_dir(), "lawn-").unwrap();
    let root = dir.path();
    let path = root.join("sub/data");
    file::write_atomically(&path, b"first").unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();
    symlink("sub/data", root.join("link")).unwrap();
    symlink("link", root.join("chain")).unwrap();
    file::write_atomically(root.join("chain"), b"second").unwrap();
    assert_eq!(file::read(&path).unwrap(), b"second");
    assert!(root.join("link").is_symlink() && root.join("chain").is_symlink());
    assert_eq!(std::fs::metadata(path).unwrap().mode() & 0o777, 0o600);
    symlink("sub/new", root.join("dangling")).unwrap();
    file::write_atomically(root.join("dangling"), [0, 255]).unwrap();
    assert_eq!(file::read(root.join("sub/new")).unwrap(), [0, 255]);
    let mut tmp = file::temporary_file(root, "auth-").unwrap();
    tmp.write_all(b"token").unwrap();
    let p = tmp.path().to_owned();
    assert_eq!(file::read(&p).unwrap(), b"token");
    drop(tmp);
    assert!(!p.exists());
}
#[test]
fn write_without_sigpipe_reports_epipe() {
    use std::os::unix::net::UnixStream;
    let (a, b) = UnixStream::pair().unwrap();
    drop(b);
    assert_eq!(
        file::write_without_sigpipe(a, b"x")
            .unwrap_err()
            .raw_os_error(),
        Some(libc::EPIPE)
    );
}
#[test]
fn user_directory_uses_last_matching_key_and_exact_quotes() {
    let mut t = tempfile::NamedTempFile::new().unwrap();
    t.write_all(b"XDG_DESKTOP_DIR=\"$HOME\"\nXDG_DOWNLOAD_DIR=$HOME/Dl/\r\nXDG_MUSIC_DIR=\"\"\nXDG_PICTURES_DIR=/early\nXDG_PICTURES_DIR=/Later/\nXDG_VIDEOS_DIR=\nXDG_TEMPLATES_DIR=$HOMEX\n").unwrap();
    assert_eq!(paths::user_directory_from(Desktop, t.path()), paths::home());
    assert_eq!(
        paths::user_directory_from(Downloads, t.path()),
        paths::home().join("Dl")
    );
    assert_eq!(
        paths::user_directory_from(Music, t.path()),
        Path::new("\"\"")
    );
    assert_eq!(
        paths::user_directory_from(Pictures, t.path()),
        Path::new("/Later")
    );
    assert_eq!(paths::user_directory_from(Videos, t.path()), Path::new(""));
    assert_eq!(
        paths::user_directory_from(PublicShare, t.path()),
        paths::home().join("Public")
    );
    assert!(paths::find_executable("sh").is_some());
    assert!(paths::find_executable("no-such-lawn-program").is_none());
}
