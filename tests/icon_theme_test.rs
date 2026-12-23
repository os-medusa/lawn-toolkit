// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
use lawn_toolkit::ui::icon_theme_lookup::IconThemeLookup;
use std::{fs, path::PathBuf};
#[test]
fn theme_size_scale_parents_png_priority_dash_scope_and_pixmap_fallback() {
    let root = std::env::temp_dir().join(format!("lawn-icon-test-{}", std::process::id()));
    let base = root.join("icons");
    let index = "[Icon Theme]\nDirectories=16/apps,22/actions,24/actions\nScaledDirectories=22@2/actions\nInherits=parent\n[16/apps]\nSize=16\nType=Fixed\nContext=Applications\n[22/actions]\nSize=22\nType=Fixed\nContext=Actions\n[24/actions]\nSize=24\nType=Scalable\nMinSize=23\nMaxSize=32\n[22@2/actions]\nSize=22\nScale=2\nType=Fixed\n";
    let put = |p: PathBuf, b: &[u8]| {
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(&p, b).unwrap();
        p
    };
    for theme in ["Lawn", "parent", "hicolor"] {
        put(base.join(theme).join("index.theme"), index.as_bytes());
    }
    let svg = put(base.join("Lawn/22/actions/save.svg"), b"svg");
    let png = put(base.join("Lawn/22/actions/save.png"), b"png");
    let scaled = put(base.join("Lawn/22@2/actions/save.svg"), b"svg");
    let scalable = put(base.join("Lawn/24/actions/save.svg"), b"svg");
    let parent = put(base.join("parent/22/actions/open.svg"), b"svg");
    put(base.join("Lawn/16/apps/app.svg"), b"svg");
    let plain = put(root.join("pixmaps/app-alt.png"), b"png");
    let l = IconThemeLookup::with_roots("Lawn", vec![base], root.join("pixmaps"));
    assert_eq!(l.lookup("save", 22, 1.), Some(png.clone()));
    assert_eq!(l.lookup("save", 22, 1.5), Some(scaled));
    assert_eq!(l.lookup("save", 27, 1.), Some(scalable));
    assert_eq!(l.lookup("open-panel-other", 22, 1.), Some(parent));
    assert_eq!(l.lookup("app-alt", 16, 1.), Some(plain));
    fs::remove_file(png).unwrap();
    l.reload();
    assert_eq!(l.lookup("save", 22, 1.), Some(svg.clone()));
    assert_eq!(l.lookup(svg.to_str().unwrap(), 180, 1.), Some(svg));
    assert_eq!(l.lookup("../name", 16, 1.), None);
    fs::remove_dir_all(root).unwrap();
}
