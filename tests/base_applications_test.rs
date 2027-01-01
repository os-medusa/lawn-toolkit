use lawn_toolkit::base::{
    application_registry::ApplicationRegistry as Reg, event_loop::EventLoop,
    file::write_atomically, mime_apps as prefs,
};
use std::{cell::Cell, fs, path::Path, rc::Rc, time::Duration};
fn desktop(p: impl AsRef<Path>, name: &str, cmd: &str, extra: &str) {
    write_atomically(
        p,
        format!("[Desktop Entry]\nType=Application\nName={name}\nExec={cmd}\n{extra}\n"),
    )
    .unwrap()
}
fn scan(ev: &Rc<EventLoop>, r: &Rc<Reg>) {
    let w = Rc::downgrade(ev);
    let changed = r.changed.connect(move |_| w.upgrade().unwrap().quit(1));
    let t = ev
        .start_timer(Duration::from_secs(8), false, |l| l.quit(0))
        .unwrap();
    assert_eq!(ev.run().unwrap(), 1, "registry change timed out");
    ev.stop_timer(t);
    drop(changed);
}
#[test]
fn recursive_registry_masks_precedence_and_resolves_windows() {
    let d = tempfile::tempdir().unwrap();
    let user = d.path().join("user");
    let sys = d.path().join("system");
    desktop(
        user.join("sub/Editor.desktop"),
        "Éditeur",
        "/opt/editor --new %U",
        "StartupWMClass=EditorWindow",
    );
    desktop(
        user.join("masked.desktop"),
        "Hidden",
        "masked",
        "Hidden=true",
    );
    desktop(
        sys.join("sub-Editor.desktop"),
        "Wrong",
        "/opt/elsewhere",
        "",
    );
    desktop(sys.join("masked.desktop"), "Visible", "visible", "");
    desktop(
        sys.join("terminal.desktop"),
        "TerminalApp",
        "/bin/terminal",
        "Terminal=true",
    );
    let ev = EventLoop::new().unwrap();
    let r = Reg::create(&ev, vec![user.clone(), sys.clone()], vec![]);
    assert!(r.is_loading());
    scan(&ev, &r);
    assert_eq!(r.entries().len(), 3);
    assert_eq!(r.applications().len(), 2);
    assert_eq!(r.installed_by_id("SUB-EDITOR").unwrap().name, "Éditeur");
    assert!(r.by_id("masked").unwrap().hidden);
    assert_eq!(
        r.resolve_window("", "editorwindow", "", "").unwrap().id,
        "sub-Editor"
    );
    assert_eq!(
        r.resolve_window("", "", "/opt/editor", "editor")
            .unwrap()
            .id,
        "sub-Editor"
    );
    assert!(
        r.resolve_window("", "", "/bin/terminal", "terminal")
            .is_none()
    );
    assert!(r.resolve_window("", "edit", "", "").is_none());
    fs::remove_file(user.join("sub/Editor.desktop")).unwrap();
    scan(&ev, &r);
    assert_eq!(r.by_id("sub-Editor").unwrap().name, "Wrong");
}
#[test]
fn registry_recovers_missing_directories_and_reads_uninstalled_bundle_off_thread() {
    let d = tempfile::tempdir().unwrap();
    let apps = d.path().join("new/desktop");
    let ev = EventLoop::new().unwrap();
    let r = Reg::create(&ev, vec![apps.clone()], vec![]);
    scan(&ev, &r);
    assert!(r.entries().is_empty());
    desktop(
        apps.join("handler.desktop"),
        "Handler",
        "handler %u",
        "MimeType=application/x-apple-app;",
    );
    scan(&ev, &r);
    assert!(r.runs_bundles());
    let bundle = d.path().join("Outside.app");
    write_atomically(
        bundle.join("Contents/Info.plist"),
        "<plist><dict><key>CFBundleName</key><string>Sheet</string></dict></plist>",
    )
    .unwrap();
    assert!(r.by_path(&bundle).is_none());
    scan(&ev, &r);
    let e = r.by_path(&bundle).unwrap();
    assert_eq!(e.name, "Sheet");
    assert!(e.no_display);
    assert!(r.installed_by_id(bundle.to_str().unwrap()).is_none());
    assert_eq!(
        r.resolve_window("handler", "", "", "").unwrap().id,
        "handler"
    );
    assert_eq!(
        r.resolve_window(
            "ignored",
            "handler",
            bundle.join("Contents/MacOS/gui").to_str().unwrap(),
            "gui"
        )
        .unwrap()
        .path,
        e.path
    );
}
#[test]
fn mimeassoc_atomic_edit_keeps_comments_bytes_and_respects_live_lock() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("mimeapps.list");
    fs::write(&p,b"# preserve \xff\n[Added Associations]\ntext/plain=two.desktop;one.desktop;\n[Default Applications]\ntext/plain=old.desktop;\ntext/plain=dup.desktop;\n[Removed Associations]\ntext/plain=one.desktop;three.desktop;\n").unwrap();
    let lock = p.with_extension("list.lock");
    fs::write(&lock, format!("{}\ncurrent\nhost\n", std::process::id())).unwrap();
    assert!(!prefs::set_default(&p, "text/plain", "one.desktop"));
    fs::remove_file(&lock).unwrap();
    assert!(prefs::set_default(&p, "text/plain", "one.desktop"));
    assert_eq!(
        prefs::associations(&p, "Default Applications", "text/plain"),
        ["one.desktop"]
    );
    assert_eq!(
        prefs::associations(&p, "Added Associations", "text/plain"),
        ["one.desktop", "two.desktop"]
    );
    assert_eq!(
        prefs::associations(&p, "Removed Associations", "text/plain"),
        ["three.desktop"]
    );
    let bytes = fs::read(&p).unwrap();
    assert!(bytes.starts_with(b"# preserve \xff\n"));
    assert!(!String::from_utf8_lossy(&bytes).contains("dup.desktop"));
    assert!(!lock.exists());
    assert!(!prefs::set_default(&p, "text/plain", "bad\nid"));
    let q = d.path().join("xdg-terminals.list");
    fs::write(
        &q,
        b"# comment\n-ignored.desktop\n+yes.desktop:Open\nno.desktop\n",
    )
    .unwrap();
    assert_eq!(prefs::default_terminal(&q), "yes.desktop");
    assert!(prefs::set_default_terminal(&q, "ignored.desktop"));
    assert_eq!(prefs::default_terminal(&q), "ignored.desktop");
    assert_eq!(
        fs::read_to_string(&q).unwrap(),
        "ignored.desktop\n# comment\n+yes.desktop:Open\nno.desktop\n"
    );
}
#[test]
fn registry_mime_preference_and_deferred_scheme_open() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("apps");
    let a = root.join("a.desktop");
    let b = root.join("b.desktop");
    let c = root.join("term.desktop");
    // The installed test handler records its two inputs; the toolkit launches
    // argv directly and must neither split the URI nor lose the activation token.
    let capture = temp.path().join("capture.sh");
    let out = temp.path().join("received");
    fs::write(
        &capture,
        r#"printf '%s\n' "$2" "$XDG_ACTIVATION_TOKEN" >"$1.tmp"
mv "$1.tmp" "$1"
"#,
    )
    .unwrap();
    let cmd = format!("/bin/sh \"{}\" \"{}\" %u", capture.display(), out.display());
    desktop(&a, "A", &cmd, "MimeType=x-scheme-handler/test+lawnscheme;");
    desktop(
        &b,
        "B",
        "/bin/false %u",
        "MimeType=x-scheme-handler/test+lawnscheme;",
    );
    desktop(
        &c,
        "C",
        "/bin/true %u",
        "MimeType=x-scheme-handler/test+lawnscheme;\nTerminal=true",
    );
    let high = temp.path().join("high");
    let low = temp.path().join("low");
    let paths = vec![high.clone(), low.clone()];
    let ty = "x-scheme-handler/test+lawnscheme";
    fs::write(&high, format!("[Removed Associations]\n{ty}=b.desktop;\n")).unwrap();
    fs::write(&low,format!("[Default Applications]\n{ty}=b.desktop;a.desktop;\n[Added Associations]\n{ty}=b.desktop;\n")).unwrap();
    let ev = EventLoop::new().unwrap();
    let r = Reg::create(&ev, vec![root], vec![]);
    Reg::set_instance(&ev, r.clone());
    assert!(r.is_loading());
    let seen = Rc::new(Cell::new(None));
    let s = seen.clone();
    let we = Rc::downgrade(&ev);
    prefs::open_uri(
        &ev,
        "TEST+LAWNSCHEME:two words;end",
        "token value",
        &paths,
        move |ok| {
            s.set(Some(ok));
            we.upgrade().unwrap().quit(1)
        },
    );
    assert_eq!(seen.get(), None);
    let t = ev
        .start_timer(Duration::from_secs(8), false, |l| l.quit(0))
        .unwrap();
    assert_eq!(ev.run().unwrap(), 1);
    ev.stop_timer(t);
    assert_eq!(seen.get(), Some(true));
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    while !out.exists() && std::time::Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(
        fs::read_to_string(out).unwrap(),
        "TEST+LAWNSCHEME:two words;end\ntoken value\n"
    );
    assert_eq!(prefs::applications(&r, ty, &paths), [a.clone()]);
    assert_eq!(prefs::chosen_application(&r, &paths, ty), Some(a));
    let bad = Rc::new(Cell::new(None));
    let s = bad.clone();
    prefs::open_uri(&ev, "1wrong:x", "", &paths, move |v| s.set(Some(v)));
    assert_eq!(bad.get(), Some(false));
}

#[test]
fn rescheduling_from_partial_does_not_recurse_on_a_disconnected_loop() {
    use lawn_toolkit::base::application_registry::RegistryObservation;

    let ev = EventLoop::new().unwrap();
    let registry = Reg::create(&ev, vec![], vec![]);
    drop(ev);

    let seen = Rc::new(Cell::new(0));
    let (events, weak) = (seen.clone(), Rc::downgrade(&registry));
    let _subscription = registry.observation_changed.connect(move |_| {
        let r = weak.upgrade().unwrap();
        let before = r.observation().revision();
        events.set(events.get() + 1);
        // A bounded retry exposes inadvertent recursive emissions without
        // actually overflowing the stack if this contract regresses.
        if events.get() < 3 {
            r.schedule_scan();
        }
        assert_eq!(r.observation().revision(), before);
    });
    registry.schedule_scan();
    assert!(matches!(
        registry.observation(),
        RegistryObservation::Partial { .. }
    ));
    assert_eq!(seen.get(), 1);
}
