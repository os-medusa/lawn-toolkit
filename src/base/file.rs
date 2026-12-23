// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause

//! Atomic file replacement and temporary objects; contents and paths remain byte-safe.
use std::{
    ffi::OsString,
    fs,
    io::{self, Write},
    os::{
        fd::{AsFd, AsRawFd, BorrowedFd},
        unix::fs::{MetadataExt, PermissionsExt},
    },
    path::{Path, PathBuf},
};
pub use tempfile::{NamedTempFile as TemporaryFile, TempDir as TemporaryDirectory};
pub fn read(p: impl AsRef<Path>) -> Option<Vec<u8>> {
    fs::read(p).ok()
}
fn current_umask() -> u32 {
    fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|s| {
            s.lines().find_map(|line| {
                line.strip_prefix("Umask:\t")
                    .and_then(|n| u32::from_str_radix(n.trim(), 8).ok())
            })
        })
        .unwrap_or(0o22)
}
fn link_target(p: &Path) -> PathBuf {
    let mut p = p.to_owned();
    for _ in 0..40 {
        let Ok(link) = fs::read_link(&p) else { break };
        p = if link.is_absolute() {
            link
        } else {
            p.parent().unwrap_or(Path::new("")).join(link)
        }
    }
    p
}
pub fn write_atomically(p: impl AsRef<Path>, contents: impl AsRef<[u8]>) -> io::Result<()> {
    let path = link_target(p.as_ref());
    let dir = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    fs::create_dir_all(dir)?;
    let Some(name) = path.file_name() else {
        return Err(io::ErrorKind::InvalidInput.into());
    };
    let mut prefix = OsString::from(name);
    prefix.push(".");
    let mut t = tempfile::Builder::new()
        .prefix(&prefix)
        .rand_bytes(6)
        .tempfile_in(dir)?;
    let mode = fs::metadata(&path).map_or_else(|_| 0o666 & !current_umask(), |m| m.mode() & 0o7777);
    t.as_file()
        .set_permissions(fs::Permissions::from_mode(mode))?;
    t.write_all(contents.as_ref())?;
    t.as_file().sync_data()?;
    t.persist(&path).map_err(|e| e.error)?;
    Ok(())
}
pub fn temporary_directory(p: impl AsRef<Path>, prefix: &str) -> io::Result<TemporaryDirectory> {
    tempfile::Builder::new()
        .prefix(prefix)
        .rand_bytes(6)
        .permissions(fs::Permissions::from_mode(0o700))
        .tempdir_in(p)
}
pub fn temporary_file(p: impl AsRef<Path>, prefix: &str) -> io::Result<TemporaryFile> {
    tempfile::Builder::new()
        .prefix(prefix)
        .rand_bytes(6)
        .tempfile_in(p)
}
/// Write once without globally altering SIGPIPE; restore this thread's mask even on EPIPE.
pub fn write_without_sigpipe(fd: impl AsFd, data: &[u8]) -> io::Result<usize> {
    write_fd(fd.as_fd(), data)
}
fn write_fd(fd: BorrowedFd<'_>, data: &[u8]) -> io::Result<usize> {
    // SAFETY: mask storage is initialized by libc, the fd is borrowed and data is valid
    // throughout the synchronous call. No signal handler, process-wide mask or raw ownership.
    unsafe {
        let mut mask = std::mem::MaybeUninit::uninit();
        libc::sigemptyset(mask.as_mut_ptr());
        let mut mask = mask.assume_init();
        libc::sigaddset(&mut mask, libc::SIGPIPE);
        let mut previous = std::mem::MaybeUninit::uninit();
        let rc = libc::pthread_sigmask(libc::SIG_BLOCK, &mask, previous.as_mut_ptr());
        if rc != 0 {
            return Err(io::Error::from_raw_os_error(rc));
        }
        let previous = previous.assume_init();
        let n = libc::write(fd.as_raw_fd(), data.as_ptr().cast(), data.len());
        let result = if n < 0 {
            Err(io::Error::last_os_error())
        } else {
            Ok(n as usize)
        };
        if result
            .as_ref()
            .is_err_and(|e| e.raw_os_error() == Some(libc::EPIPE))
        {
            let zero = libc::timespec {
                tv_sec: 0,
                tv_nsec: 0,
            };
            while libc::sigtimedwait(&mask, std::ptr::null_mut(), &zero) == -1
                && io::Error::last_os_error().kind() == io::ErrorKind::Interrupted
            {}
        }
        libc::pthread_sigmask(libc::SIG_SETMASK, &previous, std::ptr::null_mut());
        result
    }
}
