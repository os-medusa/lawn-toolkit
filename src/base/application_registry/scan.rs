use super::{DesktopEntry, bundle, opens_bundles};
use std::{
    collections::BTreeSet,
    ffi::OsStr,
    fs,
    io::{self, Read},
    os::unix::fs::OpenOptionsExt,
    path::{Path, PathBuf},
};

/// Configured roots may not have been created yet. ENOENT from a broken link
/// in the configured path is not evidence that the root was intentionally absent.
pub(in crate::base) fn read_optional_root(root: &Path) -> io::Result<Option<fs::ReadDir>> {
    match fs::read_dir(root) {
        Ok(dir) => Ok(Some(dir)),
        Err(err) if err.kind() == io::ErrorKind::NotFound => {
            for path in root.ancestors().filter(|p| !p.as_os_str().is_empty()) {
                match fs::symlink_metadata(path) {
                    Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
                    Err(e) => return Err(e),
                    Ok(_) if path != root && fs::metadata(path)?.is_dir() => return Ok(None),
                    Ok(_) => return Err(err),
                }
            }
            if !root.as_os_str().is_empty() && root.is_relative() {
                Ok(None)
            } else {
                Err(err)
            }
        }
        Err(err) => Err(err),
    }
}

/// The same directory walk supplies candidate paths to the scan and to the
/// inotify setup. Only real subdirectories are traversed (never directory links).
pub(super) fn visit(
    root: &Path,
    mut on_directory: impl FnMut(&Path),
    mut on_entry: impl FnMut(&Path, fs::FileType),
) -> io::Result<()> {
    let Some(mut dir) = read_optional_root(root)? else {
        return Ok(());
    };
    let mut children = Vec::new();
    let mut current = root.to_owned();
    loop {
        on_directory(&current);
        for item in dir {
            let item = item?;
            let kind = item.file_type()?;
            let path = item.path();
            on_entry(&path, kind);
            if kind.is_dir() {
                children.push(path);
            }
        }
        let Some(child) = children.pop() else {
            return Ok(());
        };
        // This child existed during enumeration: its loss invalidates the pass.
        dir = fs::read_dir(&child)?;
        current = child;
    }
}

// The opened object, not a prior stat of its name, determines what may be read.
// NONBLOCK also prevents a replacement FIFO from stalling the worker at open.
pub(in crate::base) fn open_regular(path: &Path) -> io::Result<Option<fs::File>> {
    let file = fs::File::options()
        .read(true)
        .custom_flags(libc::O_NONBLOCK)
        .open(path)?;
    Ok(file.metadata()?.is_file().then_some(file))
}

fn open_desktop(path: &Path, was_regular: bool) -> io::Result<Option<fs::File>> {
    match open_regular(path)? {
        None if was_regular => Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "desktop file changed type during scan",
        )),
        // A directory link named *.desktop is deliberately not a candidate.
        file => Ok(file),
    }
}

fn text(path: &Path) -> io::Result<&str> {
    path.to_str()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "non-UTF-8 desktop path"))
}

pub(super) fn scan(
    roots: &[PathBuf],
    bundles: &[PathBuf],
    lang: &str,
) -> io::Result<Vec<DesktopEntry>> {
    let mut entries = Vec::new();
    let mut seen = BTreeSet::new();
    for root in roots {
        let mut files = Vec::new();
        visit(
            root,
            |_| {},
            |p, kind| {
                if (kind.is_file() || kind.is_symlink())
                    && p.extension() == Some(OsStr::new("desktop"))
                {
                    files.push((p.to_owned(), kind.is_file()));
                }
            },
        )?;
        files.sort();
        for (path, was_regular) in files {
            let relative = path
                .strip_prefix(root)
                .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
            let id = text(&relative.with_extension(""))?.replace('/', "-");
            if seen.contains(&id) {
                continue;
            }
            let Some(mut file) = open_desktop(&path, was_regular)? else {
                continue;
            };
            let mut raw = String::new();
            file.read_to_string(&mut raw)?;
            // The first file owns its ID. A readable non-application or malformed
            // entry is omitted deliberately; an I/O/UTF-8 failure aborts the scan.
            let entry = DesktopEntry::parse_resolved_language(&id, text(&path)?, &raw, lang);
            seen.insert(id);
            if let Some(e) = entry {
                entries.push(e);
            }
        }
    }
    let handler = entries
        .iter()
        .find(|e| opens_bundles(e))
        .cloned()
        .unwrap_or_default();
    entries.extend(bundle::scan_roots(bundles, &handler)?);
    Ok(entries)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::{ffi::OsStringExt, fs::symlink};

    #[test]
    fn an_absent_configured_root_is_not_an_unresolvable_link() {
        let tmp = tempfile::tempdir().unwrap();
        let nested = tmp.path().join("optional/applications");
        assert!(read_optional_root(&nested).unwrap().is_none());
        symlink(tmp.path().join("missing"), tmp.path().join("optional")).unwrap();
        assert!(read_optional_root(&nested).is_err());
        assert!(read_optional_root(&tmp.path().join("optional")).is_err());
    }

    #[test]
    fn losing_a_discovered_subdirectory_invalidates_the_walk() {
        let tmp = tempfile::tempdir().unwrap();
        let child = tmp.path().join("sub");
        fs::create_dir(&child).unwrap();
        let result = visit(tmp.path(), |_| {}, |p, _| fs::remove_dir(p).unwrap());
        assert_eq!(result.unwrap_err().kind(), io::ErrorKind::NotFound);
    }

    #[test]
    fn regular_candidate_replaced_with_fifo_never_opens_as_a_desktop_or_falls_through() {
        use std::os::unix::ffi::OsStrExt;
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("app.desktop");
        fs::write(&path, "old contents").unwrap();
        let mut found = Vec::new();
        visit(
            tmp.path(),
            |_| {},
            |p, kind| found.push((p.to_owned(), kind.is_file())),
        )
        .unwrap();
        let [(candidate, was_regular)] = found.as_slice() else {
            panic!("expected one candidate")
        };
        fs::remove_file(&path).unwrap();
        let fifo = std::ffi::CString::new(path.as_os_str().as_bytes()).unwrap();
        // SAFETY: fifo is a NUL-terminated path in this private temporary directory.
        assert_eq!(unsafe { libc::mkfifo(fifo.as_ptr(), 0o600) }, 0);
        assert_eq!(
            open_desktop(candidate, *was_regular).unwrap_err().kind(),
            io::ErrorKind::InvalidData
        );
        let link = tmp.path().join("dir.desktop");
        symlink(tmp.path(), &link).unwrap();
        assert!(open_desktop(&link, false).unwrap().is_none());
    }

    #[test]
    fn readable_non_application_claims_the_id_without_poisoning_siblings() {
        let tmp = tempfile::tempdir().unwrap();
        let roots = [tmp.path().join("user"), tmp.path().join("system")];
        for r in &roots {
            fs::create_dir(r).unwrap();
        }
        let app = "[Desktop Entry]\nType=Application\nName=Good\nExec=good";
        fs::write(
            roots[0].join("a.desktop"),
            "[Desktop Entry]\nType=Directory\nName=Not an app",
        )
        .unwrap();
        fs::write(roots[1].join("a.desktop"), app).unwrap();
        fs::write(roots[1].join("b.desktop"), app).unwrap();
        let entries = scan(&roots, &[], "en").unwrap();
        assert_eq!(
            entries.iter().map(|e| e.id.as_str()).collect::<Vec<_>>(),
            ["b"]
        );
    }

    #[test]
    fn unrepresentable_name_or_unresolvable_desktop_file_is_not_absence() {
        let tmp = tempfile::tempdir().unwrap();
        let roots = [tmp.path().to_owned()];
        let path = tmp
            .path()
            .join(std::ffi::OsString::from_vec(b"\xff.desktop".to_vec()));
        fs::write(&path, "").unwrap();
        assert_eq!(
            scan(&roots, &[], "en").unwrap_err().kind(),
            io::ErrorKind::InvalidData
        );
        fs::remove_file(path).unwrap();
        symlink("gone", tmp.path().join("ghost.desktop")).unwrap();
        assert_eq!(
            scan(&roots, &[], "en").unwrap_err().kind(),
            io::ErrorKind::NotFound
        );
    }
}
