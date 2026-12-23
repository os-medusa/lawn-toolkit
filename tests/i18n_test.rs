// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
use lawn_toolkit::base::i18n::*;
#[test]
fn named_format() {
    assert_eq!(format("Quit {name}?", &[("name", "Files")]), "Quit Files?");
    assert_eq!(
        format(
            "{used} of {total}",
            &[("total", "8 GiB"), ("used", "2 GiB")]
        ),
        "2 GiB of 8 GiB"
    );
    assert_eq!(format("{a}{a}", &[("a", "x")]), "xx");
    assert_eq!(
        format("Keep {unknown} and {", &[("name", "x")]),
        "Keep {unknown} and {"
    );
    assert_eq!(format("Value: {v}", &[("v", "{n}")]), "Value: {n}");
    assert_eq!(format("", &[]), "");
}
#[test]
fn untranslated_source() {
    assert_eq!(dtr("nonexistent-lawn-test", "Open File"), "Open File");
    assert_eq!(dtrc("nonexistent-lawn-test", "menu", "Open"), "Open");
    assert_eq!(tr_noop("Later"), "Later");
    assert_eq!(tr(""), "");
}
#[test]
fn plurals_fill_in_count() {
    for (n, exp) in [(1, "1 item"), (0, "0 items"), (3, "3 items")] {
        assert_eq!(
            dtrn("nonexistent-lawn-test", "{n} item", "{n} items", n),
            exp
        )
    }
}
#[test]
#[cfg(all(target_os = "linux", target_env = "gnu"))]
fn reads_a_real_gettext_catalog() {
    const CHILD: &str = "LAWN_I18N_FIXTURE_CHILD";
    if let Some(root) = std::env::var_os(CHILD) {
        // Child is dedicated to this test; no other thread modifies its locale.
        unsafe {
            libc::setlocale(libc::LC_ALL, c"".as_ptr());
        }
        assert!(bind_domain_at("lawn-fixture", std::path::Path::new(&root)));
        assert_eq!(dtr("lawn-fixture", "Open"), "Открыть");
        assert_eq!(dtrc("lawn-fixture", "state", "Open"), "Открыто");
        assert_eq!(dtrn("lawn-fixture", "{n} file", "{n} files", 2), "2 файла");
        return;
    }
    // A minimal GNU .mo fixture (little endian, sorted original string table).
    let strings = [
        (
            "",
            "Content-Type: text/plain; charset=UTF-8\nPlural-Forms: nplurals=2; plural=n!=1;\n",
        ),
        ("Open", "Открыть"),
        ("state\x04Open", "Открыто"),
        ("{n} file\0{n} files", "{n} файл\0{n} файла"),
    ];
    let mut data = Vec::new();
    let mut tables = [Vec::new(), Vec::new()];
    let n = strings.len();
    let base = 28 + 16 * n;
    for j in 0..2 {
        for &(a, b) in &strings {
            let s = if j == 0 { a } else { b };
            tables[j].extend_from_slice(&(s.len() as u32).to_le_bytes());
            tables[j].extend_from_slice(&((base + data.len()) as u32).to_le_bytes());
            data.extend_from_slice(s.as_bytes());
            data.push(0);
        }
    }
    let mut mo = Vec::new();
    for i in [0x950412deu32, 0, n as u32, 28, (28 + 8 * n) as u32, 0, 0] {
        mo.extend_from_slice(&i.to_le_bytes())
    }
    mo.extend_from_slice(&tables[0]);
    mo.extend_from_slice(&tables[1]);
    mo.extend(data);
    let root = std::env::temp_dir().join(format!("lawn-catalog-{}", std::process::id()));
    let dir = root.join("ru/LC_MESSAGES");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("lawn-fixture.mo"), mo).unwrap();
    // GNU gettext intentionally disables LANGUAGE for all variants of C.
    // Pick an installed non-C UTF-8 locale; minimal glibc images need only
    // their stock C.utf8 directory, made available under a test locale name.
    let listing = std::process::Command::new("locale")
        .arg("-a")
        .output()
        .unwrap();
    let loc = String::from_utf8_lossy(&listing.stdout)
        .lines()
        .find(|s| !s.starts_with("C.") && (s.ends_with(".utf8") || s.ends_with(".UTF-8")))
        .map(str::to_owned);
    let mut child = std::process::Command::new(std::env::current_exe().unwrap());
    let loc = loc.unwrap_or_else(|| {
        let name = "en_US.UTF-8";
        let original = ["/usr/lib/locale/C.utf8", "/usr/lib/locale/C.UTF-8"]
            .into_iter()
            .find(|p| std::path::Path::new(p).is_dir())
            .expect("a UTF-8 glibc test locale");
        std::os::unix::fs::symlink(original, root.join(name)).unwrap();
        child.env("LOCPATH", &root);
        name.into()
    });
    let result = child
        .args([
            "--exact",
            "reads_a_real_gettext_catalog",
            "--test-threads=1",
        ])
        .env(CHILD, &root)
        .env("LC_ALL", loc)
        .env("LANGUAGE", "ru")
        .output()
        .unwrap();
    std::fs::remove_dir_all(root).unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stdout)
    );
}
