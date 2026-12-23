// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
use lawn_toolkit::base::session_language::{Environment, SessionLanguage};
#[test]
fn replacement_deletion_and_no_op() {
    let mut old = Environment::from([("LANG".into(), "C".into()), ("LC_TIME".into(), "C".into())]);
    let change = Environment::from([
        ("LANG".into(), "en_SG.UTF-8".into()),
        ("LC_TIME".into(), String::new()),
    ]);
    assert!(SessionLanguage::apply_to(&mut old, &change));
    assert_eq!(
        old,
        Environment::from([("LANG".into(), "en_SG.UTF-8".into())])
    );
    assert!(!SessionLanguage::apply_to(&mut old, &change));
}
#[test]
fn region_refresh_notifies_even_on_missing_bus_reply() {
    use std::{cell::Cell, fs, rc::Rc};
    let path =
        std::env::temp_dir().join(format!("lawn-session-language-{}.conf", std::process::id()));
    fs::write(&path, "[Region]\nregion=sg\n").unwrap();
    let mut session = SessionLanguage::new(&path);
    let count = Rc::new(Cell::new(0));
    let c = count.clone();
    let _sub = session.changed.connect(move |()| c.set(c.get() + 1));
    assert!(!session.refresh(None, |_| false));
    fs::write(&path, "[Region]\nregion=gb\n").unwrap();
    assert!(session.refresh(None, |_| false));
    assert_eq!(count.get(), 1);
    fs::remove_file(path).unwrap();
}
