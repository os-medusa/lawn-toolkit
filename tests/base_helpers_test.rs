// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause

use lawn_toolkit::base::{
    auto_reset::*, byte_stream::*, command_line::*, elapsed_timer::*, hash::*, lru_cache::*,
    signal::*, strings::*, url, uuid::Uuid, weak_ptr::*,
};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    time::Duration,
};
#[test]
fn checked_byte_streams_both_endians() {
    let mut w = ByteWriter::default();
    w.write(0x72756358u32).write(0x0102u16).write_bytes(b"ab");
    assert_eq!(w.bytes(), b"Xcur\x02\x01ab");
    let mut r = ByteReader::new(w.bytes());
    assert_eq!(r.read::<u32>(), 0x72756358);
    assert_eq!(r.read::<u16>(), 0x0102);
    assert_eq!(r.read_bytes(2), b"ab");
    assert!(r.ok() && r.at_end());
    assert_eq!(r.read::<u8>(), 0);
    r.seek(0);
    assert!(!r.ok());
    assert_eq!(r.read::<u8>(), 0);
    let mut w = ByteWriter::new(Endian::Big);
    w.write(0x0102u16).write(-1i8);
    assert_eq!(w.bytes(), b"\x01\x02\xff");
    let mut r = ByteReader::with_order(w.bytes(), Endian::Big);
    assert_eq!(r.read::<u16>(), 258);
    assert_eq!(r.read::<i8>(), -1);
}
#[test]
fn weighted_lru_promotes_find_not_contains() {
    let mut c = LruCache::new(3);
    for k in 'a'..='c' {
        c.insert(k, k, 1);
    }
    c.find(&'a');
    c.contains(&'b');
    c.insert('d', 'd', 1);
    assert!(!c.contains(&'b'));
    assert!(c.insert('x', 'x', 2));
    assert_eq!(c.total_cost(), 3);
    assert!(!c.insert('x', 'x', 4));
    assert!(!c.contains(&'x'));
    c.set_max_cost(0);
    assert_eq!(c.size(), 0);
    assert!(c.insert('z', 'z', 0));
}
#[test]
fn uuid_v4_and_strict_text() {
    assert!(Uuid::default().is_nil());
    assert!(Uuid::parse("123e4567e89b12d3a456426614174000").is_none());
    assert_eq!(
        Uuid::parse("{123E4567-E89B-12D3-A456-426614174000}")
            .unwrap()
            .to_string(),
        "123e4567-e89b-12d3-a456-426614174000"
    );
    let mut ids = std::collections::HashSet::new();
    for _ in 0..100 {
        let id = Uuid::generate();
        assert_eq!(id.version(), 4);
        assert_eq!(id.bytes()[8] & 0xc0, 0x80);
        assert_eq!(Uuid::parse(&id.to_string()), Some(id));
        assert!(ids.insert(id));
    }
}
#[test]
fn hash_vectors_streaming_and_reset() {
    assert_eq!(
        CryptographicHash::hash_hex("abc", Algorithm::Sha256),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    assert_eq!(
        CryptographicHash::hash_hex("abc", Algorithm::Sha1),
        "a9993e364706816aba3e25717850c26c9cd0d89d"
    );
    let data: Vec<_> = (0..300).map(|i| (i * 7) as u8).collect();
    for a in [Algorithm::Sha1, Algorithm::Sha256] {
        for size in [1, 3, 55, 56, 63, 64, 65, 200] {
            let mut h = CryptographicHash::new(a);
            h.add_data("discard this");
            h.reset();
            for b in data.chunks(size) {
                h.add_data(b)
            }
            assert_eq!(h.result(), CryptographicHash::hash(&data, a))
        }
    }
}
#[test]
fn ascii_unicode_and_numbers() {
    assert_eq!(simplified(" \x0ba\n\tb "), "a b");
    assert_eq!(to_ascii_lower("eDP-1 Ä"), "edp-1 Ä");
    assert_eq!(to_upper("ß ﬃ ſ"), "SS FFI S");
    assert_eq!(
        index_of("abcABC", "C", 3, CaseSensitivity::Insensitive),
        Some(5)
    );
    assert_eq!(section("a,b,c,d", ',', -3, -2), "b,c");
    assert_eq!(
        split("é", "", SplitBehavior::KeepEmptyParts),
        vec![&[0xc3], &[0xa9]]
    );
    assert_eq!(to_number::<i64>("-9223372036854775808", 10), Some(i64::MIN));
    assert_eq!(to_number::<u64>("18446744073709551615", 10), Some(u64::MAX));
    assert_eq!(to_number::<u8>("-1", 10), None);
    assert_eq!(to_number::<u8>("-0", 10), Some(0));
    assert_eq!(to_number::<i32>("0x1F", 0), Some(31));
    assert_eq!(number(-42, 16), "-2a");
    for (v, f, p, s) in [
        (0.1 + 0.2, 'g', 6, "0.3"),
        (1234567., 'g', 6, "1.23457e+06"),
        (1.25, 'f', 1, "1.2"),
        (0.1 + 0.2, 'g', -1, "0.30000000000000004"),
    ] {
        assert_eq!(number_double(v, f, p), s)
    }
    assert_eq!(to_double("+-1"), None);
    assert_eq!(to_double("1e500"), None);
    assert_eq!(to_double("1e-500"), None);
}
#[test]
fn utf_and_hex() {
    let b = b"a\xe4\xb8z";
    assert!(!is_valid_utf8(b));
    assert_eq!(sanitized_utf8(b), "a�z");
    assert_eq!(sanitized_utf8(b"\xc0\x80"), "��");
    let s = "aé中😀";
    assert_eq!(utf16_length(s.as_bytes()), 5);
    assert_eq!(utf16_to_utf8(&utf8_to_utf16(s.as_bytes())), s);
    assert_eq!(utf16_to_utf8(&[97, 0xd800, 98]), "a�b");
    assert_eq!(utf32_to_utf8(&[0x110000]), "�");
    assert_eq!(latin1_to_utf8(b"caf\xe9"), "café");
    assert_eq!(from_hex("00FF10"), Some(vec![0, 255, 16]));
    assert_eq!(to_hex(&[0, 255, 16]), "00ff10");
    assert_eq!(from_hex("é"), None);
}
#[test]
fn linux_file_urls() {
    use std::{ffi::OsStr, os::unix::ffi::OsStrExt, path::Path};
    assert_eq!(
        url::to_local_file("FiLe://localhost/a%20b?x#y").unwrap(),
        Path::new("/a b")
    );
    assert!(url::to_local_file("file://other/a").is_none());
    let p = Path::new(OsStr::from_bytes(b"/a \xff#"));
    assert_eq!(url::from_local_file(p), "file:///a%20%FF%23");
    assert_eq!(url::to_local_file(&url::from_local_file(p)).unwrap(), p);
    assert_eq!(url::percent_decoded("%zz%41"), b"%zzA");
    assert_eq!(
        url::parse_uri_list("# comment\r\n\n file:///a \r\nhttps://x"),
        ["file:///a", "https://x"]
    );
}
#[test]
fn scoped_restoration_and_monotonic_time() {
    let mut n = 1;
    {
        let mut guard = AutoReset::replace(&mut n, 5);
        assert_eq!(*guard, 5);
        *guard = 9;
    }
    assert_eq!(n, 1);
    let runs = Cell::new(0);
    {
        let _g = ScopeGuard::new(|| runs.set(runs.get() + 1));
    }
    {
        let mut g = ScopeGuard::new(|| runs.set(runs.get() + 1));
        g.dismiss()
    }
    assert_eq!(runs.get(), 1);
    let mut timer = ElapsedTimer::default();
    assert!(!timer.is_valid());
    timer.start();
    std::thread::sleep(Duration::from_millis(2));
    assert!(timer.has_expired(Duration::from_millis(1)));
    assert!(
        timer
            .restart()
            .is_some_and(|d| d >= Duration::from_millis(2))
    );
    timer.invalidate();
    assert!(!timer.is_valid());
}
#[test]
fn weak_generation_invalidates_independently() {
    let owner = Rc::new(7);
    let mut f = WeakPtrFactory::new(&owner);
    let old = f.get_weak_ptr();
    assert!(f.has_weak_ptrs());
    assert!(Rc::ptr_eq(&old.get().unwrap(), &owner));
    f.invalidate_weak_ptrs();
    assert!(old.get().is_none());
    let fresh = f.get_weak_ptr();
    assert!(fresh.get().is_some());
    drop(owner);
    assert!(fresh.get().is_none());
}
#[test]
fn disconnect_during_signal_and_defer_new_subscribers() {
    let sig = Rc::new(Signal::default());
    let second = Rc::new(RefCell::new(None::<Subscription>));
    let extra = Rc::new(RefCell::new(Vec::new()));
    let seen = Rc::new(RefCell::new(Vec::new()));
    let a = sig.connect({
        let second = second.clone();
        let extra = extra.clone();
        let seen = seen.clone();
        let sig = Rc::downgrade(&sig);
        move |v| {
            seen.borrow_mut().push(v);
            second.borrow_mut().take();
            let log = seen.clone();
            extra.borrow_mut().push(
                sig.upgrade()
                    .unwrap()
                    .connect(move |n| log.borrow_mut().push(n * 10)),
            )
        }
    });
    *second.borrow_mut() = Some(sig.connect(|_: i32| panic!("disconnected during emit")));
    sig.emit(1);
    sig.emit(2);
    assert_eq!(&*seen.borrow(), &[1, 2, 20]);
    drop(a);
    extra.borrow_mut().clear();
    assert!(sig.is_empty());
}
#[test]
fn command_line_parsing_and_errors() {
    let mut p = CommandLineParser::default();
    p.add_help_option();
    p.add_option(CommandLineOption::new(["x"], "", "", ""));
    p.add_option(CommandLineOption::new(["V", "verbose"], "", "", ""));
    p.add_option(CommandLineOption::new(
        ["o", "output"],
        "",
        "name",
        "default",
    ));
    assert!(!p.add_option(CommandLineOption::new(["o"], "", "", "")));
    assert!(p.parse(&[
        "/bin/a",
        "-xV",
        "-ofoo",
        "baz",
        "--output=bar",
        "--",
        "--other"
    ]));
    assert_eq!(p.program_name(), "a");
    assert_eq!(p.values("o"), ["foo", "bar"]);
    assert!(p.is_set("verbose"));
    assert_eq!(p.positional_arguments(), ["baz", "--other"]);
    assert!(!p.parse(&["tool", "--output"]));
    assert_eq!(p.error_text(), "Missing value after '--output'.");
    assert!(!p.parse(&["tool", "--x=1"]));
    assert_eq!(p.error_text(), "Unexpected value after '--x'.");
    assert_eq!(p.value("o"), "default");
}
#[test]
fn command_line_help_format() {
    let mut p = CommandLineParser::default();
    p.set_application_description("Capture an output.");
    p.add_help_option();
    p.add_option(CommandLineOption::new(
        ["output"],
        "Output to capture.",
        "name",
        "",
    ));
    p.add_positional_argument("file", "Destination PNG file.", "[file]");
    p.parse(&["screenshot"]);
    assert_eq!(
        p.help_text(),
        "Usage: screenshot [options] [file]\nCapture an output.\n\nOptions:\n  -h, --help       Displays help on command line options.\n  --output <name>  Output to capture.\n\nArguments:\n  file             Destination PNG file.\n"
    );
}
