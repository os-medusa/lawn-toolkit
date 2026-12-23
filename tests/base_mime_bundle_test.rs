// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause

use lawn_toolkit::base::{
    application_bundle as app, desktop_entry::DesktopEntry, file::write_atomically,
    mime_database::Database, mime_detection::Detection,
};
use std::{
    fs,
    path::{Path, PathBuf},
};
#[test]
fn aliases_inheritance_order_and_unknown_parent() {
    let t = tempfile::tempdir().unwrap();
    let dirs = [t.path().join("user"), t.path().join("system")];
    for d in &dirs {
        fs::create_dir(d).unwrap()
    }
    for (d, ty, sub, aliases) in [
        (
            &dirs[0],
            "application/ours\ntext/plain\ntext/a\n",
            "text/a text/plain\n",
            "application/alias application/ours\n",
        ),
        (
            &dirs[1],
            "application/other\n",
            "text/plain application/octet-stream\n",
            "application/alias application/other\n",
        ),
    ] {
        fs::write(d.join("types"), ty).unwrap();
        fs::write(d.join("subclasses"), sub).unwrap();
        fs::write(d.join("aliases"), aliases).unwrap()
    }
    let db = Database::load(&dirs);
    assert_eq!(
        db.canonical_name("application/alias"),
        Some("application/ours")
    );
    assert_eq!(db.aliases("application/alias"), ["application/alias"]);
    assert!(db.inherits("text/a", "application/octet-stream"));
    assert!(db.parents("inode/fifo").is_empty());
    assert_eq!(db.parents("text/unknown"), ["text/plain"]);
}
#[test]
fn magic_nested_masks_glob_weights_priorities_and_file_sniff() {
    let t = tempfile::tempdir().unwrap();
    let dir = t.path();
    fs::write(
        dir.join("globs2"),
        "50:text/a:*.mix\n50:text/b:*.mix\n60:test/long:*.abc.mix\n40:test/case:OnlyHere:cs\n",
    )
    .unwrap();
    let mut data=b"MIME-Magic\0\n[70:text/b]\n>0=\0\x02AB\n1>2=\0\x01C\n[30:test/mask]\n>0=\0\x01\xf0&\xf0+2\n".to_vec();
    data.extend(b"[80:test/higher]\n>0=\0\x01\x13\n");
    fs::write(dir.join("magic"), data).unwrap();
    fs::write(dir.join("icons"), "text/b:custom\n").unwrap();
    let dirs = [dir.into()];
    let d = Detection::load(&dirs);
    let db = Database::load(&dirs);
    assert_eq!(d.type_for_data(b"ABC"), "text/b");
    assert_eq!(d.type_for_data(b"ABX"), "text/plain");
    assert_eq!(d.type_for_data(b"\x13\xff"), "test/higher");
    assert_eq!(d.type_for_data(b"\0\xf4"), "test/mask");
    assert_eq!(d.type_for_data(b""), "application/x-zerosize");
    assert_eq!(d.type_for_file_name("Foo.ABC.MIX"), "test/long");
    assert_eq!(d.type_for_file_name("onlyhere"), "application/octet-stream");
    assert_eq!(d.type_for_file_name("OnlyHere"), "test/case");
    let p = dir.join("name.mix");
    fs::write(&p, b"ABC").unwrap();
    assert_eq!(d.type_for_file(&p, &db), "text/b");
    assert_eq!(d.type_for_file(dir, &db), "inode/directory");
    assert_eq!(d.icon_name("text/b", &db), "custom");
}
#[test]
fn bundle_paths_icon_exec_scheme_filtering_and_shell_role() {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("A 100%.app");
    let info = r#"<plist><dict><key>CFBundleDisplayName</key><string>My Terminal</string><key>CFBundleIconFile</key><string>AppIcon</string><key>LSUIElement</key><true/><key>CFBundleDocumentTypes</key><array><dict><key>CFBundleTypeRole</key><string>Shell</string><key>LSItemContentTypes</key><array><string>public.image</string></array></dict></array><key>CFBundleURLTypes</key><array><dict><key>CFBundleURLSchemes</key><array><string>Web+Test</string><string>file</string><string>1ignored</string><string>WEB+TEST</string></array></dict></array></dict></plist>"#;
    write_atomically(folder.join("Contents/Info.plist"), info).unwrap();
    write_atomically(folder.join("Contents/Resources/AppIcon.icns"), b"x").unwrap();
    assert_eq!(
        app::bundle_of_program(folder.join("Contents/MacOS/app")),
        Some(folder.clone())
    );
    assert!(app::bundle_path("/tmp/.app").is_none());
    assert!(app::bundle_of_program(Path::new("/tmp/X.app/Contents/Other/x")).is_none());
    let handler = DesktopEntry {
        exec: "runner --bundle %u".into(),
        try_exec: "runner".into(),
        ..Default::default()
    };
    let e = app::read(&folder, &handler).unwrap();
    assert_eq!(e.name, "My Terminal");
    assert!(!e.startup_notify);
    assert_eq!(e.mime_types, ["image/*", "x-scheme-handler/web+test"]);
    assert_eq!(e.categories, ["TerminalEmulator"]);
    assert!(app::opens_type(&e, "image/custom"));
    assert_eq!(
        e.command_for_arguments(&["/tmp/doc"]),
        ["runner", "--bundle", folder.to_str().unwrap(), "/tmp/doc"]
    );
    assert_eq!(
        PathBuf::from(e.icon),
        folder.join("Contents/Resources/AppIcon.icns")
    );
}
