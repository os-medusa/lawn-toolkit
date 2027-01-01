use super::{ApplicationRegistry, EventLoop, FileWatch, bundle, visit};
use std::{
    collections::BTreeSet,
    ffi::OsStr,
    fs, io,
    path::{Component, Path, PathBuf},
    rc::{Rc, Weak},
};

struct Coverage<'a> {
    ev: &'a Rc<EventLoop>,
    owner: Weak<ApplicationRegistry>,
    dirs: BTreeSet<PathBuf>,
    names: BTreeSet<PathBuf>,
    watches: Vec<FileWatch>,
}

impl Coverage<'_> {
    fn changed(&self) -> impl Fn() + use<> {
        let owner = self.owner.clone();
        move || {
            if let Some(r) = owner.upgrade() {
                r.schedule_scan();
            }
        }
    }

    fn directory(&mut self, p: &Path) -> io::Result<()> {
        if self.dirs.insert(p.into()) {
            let changed = self.changed();
            self.watches.push(FileWatch::directory(
                self.ev,
                p,
                move |_| changed(),
                Some(Rc::new(self.changed())),
            )?);
        }
        Ok(())
    }

    fn named(&mut self, p: &Path) -> io::Result<()> {
        if p.parent().is_some_and(|dir| self.dirs.contains(dir)) {
            return Ok(());
        }
        if self.names.insert(p.into()) {
            // FileWatch::file also notifies on parent removal/move and queue overflow.
            self.watches
                .push(FileWatch::file(self.ev, p, self.changed())?);
        }
        Ok(())
    }

    // Arm each name before inspecting it, including aliases and the first
    // absent component. A child-directory watch alone doesn't observe an
    // ancestor being replaced or edits via a symlink's external target.
    fn path(&mut self, p: &Path, hops: usize) -> io::Result<()> {
        if hops > 40 {
            // All links up to Linux's resolution limit are watched. An unusable
            // *winning* manifest still fails scan; a shadowed link needn't.
            return Ok(());
        }
        let absolute = std::path::absolute(p)?;
        let mut parent = PathBuf::new();
        let mut parts = absolute.components();
        while let Some(part) = parts.next() {
            match part {
                Component::ParentDir => {
                    parent.pop();
                }
                Component::Normal(name) => {
                    let child = parent.join(name);
                    self.named(&child)?;
                    let m = match fs::symlink_metadata(&child) {
                        Ok(m) => m,
                        Err(e) if e.kind() == io::ErrorKind::NotFound => break,
                        Err(e) => return Err(e),
                    };
                    if m.is_symlink() {
                        let mut target = parent.join(fs::read_link(&child)?);
                        target.push(parts.as_path());
                        return self.path(&target, hops + 1);
                    }
                    if !m.is_dir() {
                        break;
                    }
                    parent = child;
                }
                part => parent.push(part.as_os_str()),
            }
        }
        Ok(())
    }

    fn desktop(&mut self, root: &Path) -> io::Result<()> {
        self.path(root, 0)?;
        let mut links = Vec::new();
        let mut covered = Ok(());
        visit(
            root,
            |dir| {
                if let Err(e) = self.directory(dir) {
                    covered = Err(e);
                }
            },
            |p, kind| {
                if kind.is_symlink() && p.extension() == Some(OsStr::new("desktop")) {
                    links.push(p.to_owned());
                }
            },
        )?;
        for link in links {
            self.path(&link, 0)?;
        }
        covered
    }

    fn bundles(&mut self, root: &Path) -> io::Result<()> {
        self.path(root, 0)?;
        if super::read_optional_root(root)?.is_some() {
            self.directory(root)?;
            bundle::visit_candidates(root, |p, _| self.path(&p.join("Contents/Info.plist"), 0))?;
        }
        Ok(())
    }
}

pub(super) fn install(r: &Rc<ApplicationRegistry>, ev: &Rc<EventLoop>) -> (Vec<FileWatch>, bool) {
    let mut c = Coverage {
        ev,
        owner: Rc::downgrade(r),
        dirs: BTreeSet::new(),
        names: BTreeSet::new(),
        watches: Vec::new(),
    };
    let mut complete = true;
    for root in &r.roots {
        complete &= c.desktop(root).is_ok();
    }
    for root in &r.bundles {
        complete &= c.bundles(root).is_ok();
    }
    (c.watches, complete)
}
