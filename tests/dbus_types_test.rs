// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
#![cfg(feature = "dbus")]
use lawn_toolkit::base::{
    dbus::{MatchRule, Message, Proxy},
    dbus_types::*,
};
use lawn_toolkit::ui::{
    appearance::{affects_theme, theme_from_properties},
    theme::{Theme, accent},
};
use std::{collections::HashMap, os::fd::AsFd};
#[test]
fn original_signatures_and_owned_container_roundtrips() {
    assert_eq!(signature_of::<i32>().to_string(), "i");
    assert_eq!(signature_of::<Vec<ObjectPath>>().to_string(), "ao");
    assert_eq!(
        signature_of::<HashMap<String, Variant>>().to_string(),
        "a{sv}"
    );
    assert_eq!(signature_of::<(i32, String)>().to_string(), "(is)");
    let mut map = VariantMap::new();
    map.insert("count".into(), 12i32.into());
    let msg = Message::method_call("/org/example/Test", "Echo")
        .unwrap()
        .build(&(5i32, "text", vec![0u8, 64, 255], map.clone(), (-3i32, 7u32)))
        .unwrap();
    let args = arguments(&msg).unwrap();
    assert_eq!(args.len(), 5);
    assert_eq!(
        read_arguments::<(i32, String)>(&msg).unwrap(),
        Some((5, "text".into()))
    );
    assert_eq!(read_arguments::<(u32, String)>(&msg).unwrap(), None);
    assert_eq!(i32::try_from(&args[0]).unwrap(), 5);
    assert!(u64::try_from(&args[0]).is_err());
    assert_eq!(<&str>::try_from(&args[1]).unwrap(), "text");
    assert_eq!(
        Vec::<u8>::try_from(args[2].try_clone().unwrap()).unwrap(),
        [0, 64, 255]
    );
    assert_eq!(
        HashMap::<String, Variant>::try_from(args[3].try_clone().unwrap())
            .unwrap()
            .into_iter()
            .collect::<VariantMap>(),
        map
    );
    assert_eq!(args[4].value_signature().to_string(), "(iu)");
    let one = Message::method_call("/", "Only")
        .unwrap()
        .build(&(42u32,))
        .unwrap();
    assert_eq!(u32::try_from(&arguments(&one).unwrap()[0]).unwrap(), 42);
    assert!(
        arguments(
            &Message::method_call("/", "Empty")
                .unwrap()
                .build(&())
                .unwrap()
        )
        .unwrap()
        .is_empty()
    );
    let fields = argument_structure([Value::from(true), Value::from("two")]).unwrap();
    let dynamic = Message::signal("/", "org.example.Test", "Changed")
        .unwrap()
        .build(&fields)
        .unwrap();
    assert_eq!(
        dynamic.body().deserialize::<(bool, String)>().unwrap(),
        (true, "two".to_owned())
    );
}
#[test]
fn descriptor_release_duplicates_and_last_owner_closes() {
    let f = tempfile::tempfile().unwrap();
    let fd = UnixFd::duplicate(f.as_fd()).unwrap();
    let copy = fd.clone();
    assert_eq!(fd, copy);
    let released = fd.release().unwrap();
    assert_ne!(fd.fd(), std::os::fd::AsRawFd::as_raw_fd(&released));
    drop(fd);
    assert!(copy.is_valid());
    let m = Message::method_call("/", "Fd")
        .unwrap()
        .build(&(copy.as_value().unwrap(),))
        .unwrap();
    assert_eq!(m.body().signature().to_string(), "h");
    assert_eq!(UnixFd::default().fd(), -1);
}
#[test]
fn error_and_match_fields() {
    let p = Proxy::default();
    assert!(!p.is_valid());
    let err = p.call_blocking::<_, ()>("Anything", &()).unwrap_err();
    assert_eq!(err.name, "org.freedesktop.DBus.Error.Disconnected");
    assert_eq!(err.message, "No bus connection");
    let rule = MatchRule {
        sender: "org.example.Test".into(),
        path_namespace: "/org/example".into(),
        member: "Changed".into(),
        arg0: "one".into(),
        ..Default::default()
    };
    let text = rule.build().unwrap().to_string();
    for part in [
        "type='signal'",
        "sender='org.example.Test'",
        "path_namespace='/org/example'",
        "member='Changed'",
        "arg0='one'",
    ] {
        assert!(text.contains(part), "{text}")
    }
    assert!(
        MatchRule {
            path: "not/path".into(),
            ..Default::default()
        }
        .build()
        .is_err()
    );
}
#[test]
fn appearance_applies_typed_properties_in_original_accent_order() {
    let mut t = Theme::light();
    t.font_family = "Keep".into();
    t.font_point_size = 13.;
    let mut props = VariantMap::new();
    props.insert("isDarkMode".into(), true.into());
    props.insert("accentColor".into(), 3i32.into());
    props.insert("iconTheme".into(), Value::from("").try_to_owned().unwrap());
    props.insert("systemFontPointSize".into(), (-5f64).into());
    props.insert("continuousCorners".into(), false.into());
    let v = theme_from_properties(&t, &props);
    assert!(v.dark_mode);
    assert_eq!(v.highlight, accent::PURPLE);
    assert_eq!(v.font_family, "Keep");
    assert_eq!(v.icon_theme, "Cutefish");
    assert_eq!(v.font_point_size, 13.);
    assert!(!v.continuous_corners);
    for key in ["wallpaperChanged", "CursorChanged", "backgroundChanged"] {
        assert!(!affects_theme(key));
    }
    assert!(affects_theme("accentColorChanged"));
}
