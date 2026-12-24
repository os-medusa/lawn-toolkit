// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! Original Cutefish Framework FilesTest.SniffsTypesByNameAndContents and
//! MimeSnifferTest.LocalDirectoryDeletesSystemGlobs. The system MIME database
//! and update-mime-database are host dependencies; the user overlay is isolated.
use lawn_toolkit::base::{mime_database::Database, mime_detection::Detection};
use std::{fs, path::PathBuf};
#[test]
#[ignore = "requires a host shared-mime-info database and update-mime-database"]
fn original_mime_fixtures_with_real_shared_mime_info() {
    let t = tempfile::tempdir().unwrap();
    let sys = PathBuf::from("/usr/share/mime");
    let user = t.path().join("mime");
    let paths = [sys.clone()];
    let elf = fs::read("/proc/self/exe").unwrap();
    let elf = &elf[..elf.len().min(20000)];
    let mut stream = vec![0u8; 376];
    stream[0] = 0x47;
    stream[188] = 0x47;
    let ordinary = [
        ("program", elf, "application/x-executable"),
        ("libsample.so.6", elf, "application/x-sharedlib"),
        ("page.1", &b"plain words\n"[..], "application/x-troff-man"),
        (
            "script",
            &b"#!/bin/sh\necho\n"[..],
            "application/x-shellscript",
        ),
        ("empty", &b""[..], "application/x-zerosize"),
        ("empty.ts", &b""[..], "text/vnd.trolltech.linguist"),
        (
            "strings.ts",
            &b"<?xml version=\"1.0\"?>\n<TS version=\"2.1\"></TS>\n"[..],
            "text/vnd.trolltech.linguist",
        ),
        ("video.ts", &stream, "text/vnd.trolltech.linguist"),
        (
            "function.m",
            &b"function y = f(x)\nend\n"[..],
            "text/x-matlab",
        ),
        ("README", &b"read me\n"[..], "text/x-readme"),
        ("Makefile", &b"all:\n"[..], "text/x-makefile"),
        ("PHOTO.JPG", &b"\xff\xd8\xff\xe0"[..], "image/jpeg"),
        ("source.C", &b"int main() {}\n"[..], "text/x-c++src"),
        (
            "binary",
            &b"\x00\x01\x02\x03"[..],
            "application/octet-stream",
        ),
        ("document", &b"%PDF-1.4\n"[..], "application/pdf"),
        ("notes~", &b"backup\n"[..], "application/x-trash"),
        ("123.vdr", &b"recording"[..], "video/mpeg"),
        (
            "callgrind.out.1",
            &b"events: Ir\n"[..],
            "application/x-troff-man",
        ),
        ("x.anim5", &b"zz"[..], "video/x-anim"),
        ("photo.jpeg.txt", &b"hello\n"[..], "text/plain"),
        ("ÄRGER.TXT", &b"x\n"[..], "text/plain"),
        (
            "archive.tar.gz",
            &b"\x1f\x8b"[..],
            "application/x-compressed-tar",
        ),
    ];
    fn check(t: &std::path::Path, dirs: &[PathBuf], samples: &[(&str, &[u8], &str)]) {
        let d = Detection::load(dirs);
        let db = Database::load(dirs);
        for (n, b, want) in samples {
            let p = t.join(n);
            fs::write(&p, b).unwrap();
            let got = d.type_for_file(&p, &db);
            assert_eq!(&got, want, "{n}");
        }
        println!("{} reference samples passed", samples.len());
    }
    check(t.path(), &paths, &ordinary);
    fs::create_dir_all(user.join("packages")).unwrap();
    fs::write(user.join("packages/test.xml"),r#"<?xml version="1.0"?><mime-info xmlns="http://www.freedesktop.org/standards/shared-mime-info">
 <mime-type type="text/x-matlab"><glob-deleteall/><glob pattern="*.mlab"/></mime-type><mime-type type="text/x-makefile"><glob-deleteall/></mime-type><mime-type type="text/troff"><glob-deleteall/></mime-type><mime-type type="video/mp2t"><glob-deleteall/><glob pattern="*.m2ts"/></mime-type><mime-type type="application/x-cutefish-test"><glob pattern="*.ts"/><magic priority="90"><match type="string" value="CUTEFISH" offset="0:64"/></magic></mime-type></mime-info>"#).unwrap();
    assert!(
        std::process::Command::new("update-mime-database")
            .arg(&user)
            .output()
            .unwrap()
            .status
            .success()
    );
    let overlay = [
        ("Makefile", &b"all:\n"[..], "text/plain"),
        ("GNUmakefile", &b"all:\n"[..], "text/plain"),
        (
            "function.m",
            &b"function y = f(x)\nend\n"[..],
            "text/x-objcsrc",
        ),
        ("script.mlab", &b"x = 1\n"[..], "text/x-matlab"),
        ("page.1", &b"plain words\n"[..], "application/x-troff-man"),
        ("libsample.so.6", &b"\x7fELF"[..], "application/x-troff-man"),
        (
            "video.ts",
            &b"xxCUTEFISHxx"[..],
            "application/x-cutefish-test",
        ),
        (
            "strings.ts",
            &b"<?xml version=\"1.0\"?>\n<TS version=\"2.1\"></TS>\n"[..],
            "text/vnd.trolltech.linguist",
        ),
        ("clip.m2ts", &stream[..188], "video/mp2t"),
        (
            "marked",
            &b"xxCUTEFISHxx"[..],
            "application/x-cutefish-test",
        ),
        ("photo.jpg", &b"\xff\xd8\xff\xe0"[..], "image/jpeg"),
    ];
    let dirs = [user, sys];
    check(t.path(), &dirs, &overlay);
    assert_eq!(
        Database::load(&dirs).canonical_name("application/x-cutefish-test"),
        Some("application/x-cutefish-test")
    );
}
