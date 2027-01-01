use lawn_toolkit::base::{
    application_registry::{ApplicationRegistry, RegistryObservation},
    event_loop::EventLoop,
};
use std::{cell::RefCell, fs, os::unix::fs::symlink, path::Path, rc::Rc, time::Duration};

fn desktop(file: &Path, name: &str, hidden: bool) {
    fs::write(
        file,
        format!("[Desktop Entry]\nType=Application\nName={name}\nExec={name}\nHidden={hidden}\n"),
    )
    .unwrap();
}

fn settled_after(
    ev: &Rc<EventLoop>,
    registry: &Rc<ApplicationRegistry>,
    old: u64,
) -> RegistryObservation {
    let settled = move |o: &RegistryObservation| {
        o.revision() > old
            && matches!(
                o,
                RegistryObservation::Partial { .. } | RegistryObservation::Complete { .. }
            )
    };
    if !settled(&registry.observation()) {
        let (w, r) = (Rc::downgrade(ev), Rc::downgrade(registry));
        let _subscription = registry.observation_changed.connect(move |_| {
            if settled(&r.upgrade().unwrap().observation()) {
                w.upgrade().unwrap().quit(1);
            }
        });
        let timeout = ev
            .start_timer(Duration::from_secs(8), false, |ev| ev.quit(0))
            .unwrap();
        assert_eq!(ev.run().unwrap(), 1, "registry did not settle");
        ev.stop_timer(timeout);
    }
    registry.observation()
}

#[test]
fn unreadable_override_never_promotes_lower_root() {
    let tmp = tempfile::tempdir().unwrap();
    let high = tmp.path().join("high");
    let low = tmp.path().join("low");
    fs::create_dir(&high).unwrap();
    fs::create_dir(&low).unwrap();
    let file = high.join("editor.desktop");
    desktop(&file, "higher", true);
    desktop(&low.join("editor.desktop"), "lower", false);
    let ev = EventLoop::new().unwrap();
    let r = ApplicationRegistry::create(&ev, vec![high, low], vec![]);

    let initial = settled_after(&ev, &r, 0);
    let [entry] = initial.entries().unwrap() else {
        panic!("expected only the higher override")
    };
    assert!(entry.hidden);
    assert_eq!(entry.exec, "higher");
    assert!(r.applications().is_empty());

    // An invalid UTF-8 byte produces a real read_to_string error even when the
    // process is root. The higher-priority file still exists at exactly the same path.
    fs::write(&file, [0xff]).unwrap();
    let partial = settled_after(&ev, &r, initial.revision());
    assert!(matches!(partial, RegistryObservation::Partial { .. }));
    assert!(partial.entries().is_none());
    assert!(r.applications().is_empty());

    desktop(&file, "higher", false);
    let recovered = settled_after(&ev, &r, partial.revision());
    let [entry] = recovered.entries().unwrap() else {
        panic!("expected only the repaired override")
    };
    assert_eq!(entry.exec, "higher");
    assert!(entry.should_show());
    assert!(recovered.revision() > initial.revision());

    fs::remove_file(&file).unwrap();
    let absent = settled_after(&ev, &r, recovered.revision());
    let [entry] = absent.entries().unwrap() else {
        panic!("expected the lower fallback after actual removal")
    };
    assert_eq!(entry.exec, "lower");
}

#[test]
fn absent_root_is_optional_but_untraversable_root_is_not_empty() {
    let tmp = tempfile::tempdir().unwrap();
    let high = tmp.path().join("optional");
    let low = tmp.path().join("installed");
    fs::create_dir(&low).unwrap();
    let file = low.join("reader.desktop");
    desktop(&file, "reader", false);
    let ev = EventLoop::new().unwrap();
    let r = ApplicationRegistry::create(&ev, vec![high.clone(), low], vec![]);
    let absent = settled_after(&ev, &r, 0);
    assert_eq!(absent.entries().unwrap()[0].id, "reader");

    fs::remove_file(file).unwrap();
    let empty = settled_after(&ev, &r, absent.revision());
    assert!(matches!(empty.entries(), Some([])));

    fs::write(&high, b"not a directory").unwrap();
    r.schedule_scan();
    assert!(r.observation().entries().is_none());
    let inaccessible = settled_after(&ev, &r, empty.revision());
    assert!(matches!(inaccessible, RegistryObservation::Partial { .. }));
    assert!(inaccessible.entries().is_none());
}

#[test]
fn bundle_metadata_error_does_not_publish_a_complete_empty_catalog() {
    let tmp = tempfile::tempdir().unwrap();
    let contents = tmp.path().join("Editor.app/Contents");
    fs::create_dir_all(&contents).unwrap();
    let plist = contents.join("Info.plist");
    symlink("Info.plist", &plist).unwrap();
    let ev = EventLoop::new().unwrap();
    let r = ApplicationRegistry::create(&ev, vec![], vec![tmp.path().to_owned()]);
    let damaged = settled_after(&ev, &r, 0);
    assert!(matches!(damaged, RegistryObservation::Partial { .. }));
    assert!(damaged.entries().is_none());
    fs::remove_file(&plist).unwrap();
    let update = |name: &str| {
        fs::write(
            &plist,
            format!("<plist><dict><key>CFBundleName</key><string>{name}</string></dict></plist>"),
        )
        .unwrap()
    };
    update("Repaired");
    let recovered = settled_after(&ev, &r, damaged.revision());
    let [entry] = recovered.entries().unwrap() else {
        panic!("expected the repaired bundle")
    };
    assert_eq!(entry.name, "Repaired");
    assert!(entry.bundle);

    update("Renamed");
    let renamed = settled_after(&ev, &r, recovered.revision());
    assert_eq!(renamed.entries().unwrap()[0].name, "Renamed");
}

#[test]
fn invalidation_before_worker_delivery_never_publishes_superseded_rows() {
    let tmp = tempfile::tempdir().unwrap();
    let file = tmp.path().join("editor.desktop");
    desktop(&file, "superseded", false);
    let ev = EventLoop::new().unwrap();
    let r = ApplicationRegistry::create(&ev, vec![tmp.path().to_owned()], vec![]);
    // Wait for the worker's post without dispatching it. No timer is active
    // and the watched root is untouched, so this readiness precedes delivery.
    let waiter = EventLoop::new().unwrap();
    waiter
        .watch(ev.fd(), libc::EPOLLIN as u32, |e, _| e.quit(1))
        .unwrap();
    waiter
        .start_timer(Duration::from_secs(8), false, |e| e.quit(0))
        .unwrap();
    assert_eq!(waiter.run().unwrap(), 1);
    drop(waiter);

    let observed = Rc::new(RefCell::new(Vec::new()));
    let (r_weak, events) = (Rc::downgrade(&r), observed.clone());
    let _sub = r.observation_changed.connect(move |_| {
        if let Some(entries) = r_weak.upgrade().unwrap().observation().entries() {
            events
                .borrow_mut()
                .push(entries.iter().map(|e| e.exec.clone()).collect::<Vec<_>>());
        }
    });
    desktop(&file, "current", false);
    r.schedule_scan();
    let requested = r.observation();
    assert!(requested.entries().is_none());
    let result = settled_after(&ev, &r, requested.revision());
    let [entry] = result.entries().unwrap() else {
        panic!("expected one current entry")
    };
    assert_eq!(entry.exec, "current");
    assert!(!observed.borrow().is_empty());
    assert!(observed.borrow().iter().all(|rows| rows == &["current"]));
}

#[test]
fn absent_bundle_root_then_external_manifest_replacement_invalidate_without_manual_scan() {
    let tmp = tempfile::tempdir().unwrap();
    let source = tmp.path().join("separate");
    fs::create_dir(&source).unwrap();
    let file = source.join("manifest");
    let plist = |name: &str| {
        format!("<plist><dict><key>CFBundleName</key><string>{name}</string></dict></plist>")
    };
    fs::write(&file, plist("before")).unwrap();

    let apps = tmp.path().join("new/Applications");
    let ev = EventLoop::new().unwrap();
    let r = ApplicationRegistry::create(&ev, vec![], vec![apps.clone()]);
    let empty = settled_after(&ev, &r, 0);
    assert_eq!(empty.entries().unwrap().len(), 0);

    let contents = apps.join("Sample.app/Contents");
    fs::create_dir_all(&contents).unwrap();
    symlink(&file, contents.join("Info.plist")).unwrap();
    let installed = settled_after(&ev, &r, empty.revision());
    assert_eq!(installed.entries().unwrap()[0].name, "before");

    let replacement = source.join("next");
    fs::write(&replacement, plist("after")).unwrap();
    fs::rename(replacement, file).unwrap();
    let updated = settled_after(&ev, &r, installed.revision());
    assert_eq!(updated.entries().unwrap()[0].name, "after");
}
