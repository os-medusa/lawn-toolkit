// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause

use lawn_toolkit::base::desktop_entry::DesktopEntry as E;
#[test]
fn localization_visibility_and_actions() {
    let s = r#"[Desktop Entry]
Type=Application
Name=Clock
Name[zh_TW]=Taiwan
Name[zh_HK]=Hong Kong
Name[zh_CN]=Simplified
Name[pt_BR]=Brazil
Exec=clock %U
OnlyShowIn=Cutefish;GNOME;
NotShowIn=KDE;
Categories= Utility;Clock;;
StartupNotify=false
[Desktop Action Edit]
Name=Edit
Name[zh_TW]=編輯
Exec=clock --edit"#;
    for (lang, n) in [
        ("zh_Hant_TW", "Taiwan"),
        ("zh_Hant_HK", "Hong Kong"),
        ("zh_MO", "Hong Kong"),
        ("zh_Hant_SG", "Taiwan"),
        ("zh_Hans_SG", "Simplified"),
        ("pt_PT", "Brazil"),
        ("en_US", "Clock"),
    ] {
        let e = E::parse_in_language("c", "c.desktop", s, lang).unwrap();
        assert_eq!(e.name, n);
        assert!(e.should_show());
        assert!(e.should_show_in(&["gnome"]));
        assert!(!e.should_show_in(&["KDE", "GNOME"]));
        assert_eq!(e.categories, ["Utility", "Clock"]);
        assert!(!e.startup_notify);
        if lang == "zh_Hant_TW" {
            assert_eq!(e.actions[0].name, "編輯")
        }
    }
}
#[test]
fn tokenize_empty_arguments_and_expand_field_codes() {
    let e = E {
        exec: r#"app "" 'x y' a\ b %i %k %F --one=%U %c %% %d"#.into(),
        name: "Lawn Clock".into(),
        icon: "clock".into(),
        path: "/x".into(),
        ..E::default()
    };
    assert_eq!(
        e.command_for_arguments(&["/a", "/b"]),
        [
            "app",
            "",
            "x y",
            "a b",
            "--icon",
            "clock",
            "/x",
            "/a",
            "/b",
            "--one=/a",
            "Lawn Clock",
            "%"
        ]
    );
    assert_eq!(E::parse_exec("app %u %i"), ["app"]);
}
#[test]
fn deleted_mask_and_required_fields() {
    assert!(
        E::parse_in_language("a", "a", "[Desktop Entry]\nType=Link\nName=x\n", "en_US").is_none()
    );
    let e = E::parse_in_language(
        "a",
        "a",
        "[Desktop Entry]\nType=Application\nHidden=true\n",
        "en_US",
    )
    .unwrap();
    assert!(!e.should_show());
    assert!(
        E::parse_in_language("a", "a", "[Desktop Entry]\nType=Application\n", "en_US").is_none()
    );
}
