// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause

//! Upstream uses passwd (not HOME) and fixed XDG default paths (not XDG_*).
use std::{
    ffi::{CStr, CString, OsStr},
    os::unix::ffi::OsStrExt,
    path::{Path, PathBuf},
    sync::OnceLock,
};
pub fn home() -> &'static Path {
    static HOME: OnceLock<PathBuf> = OnceLock::new();
    HOME.get_or_init(|| {
        let mut entry = std::mem::MaybeUninit::uninit();
        let mut buf = [0i8; 4096];
        let mut result = std::ptr::null_mut();
        // SAFETY: storage is live through lookup and copying of the returned C string.
        unsafe {
            if libc::getpwuid_r(
                libc::getuid(),
                entry.as_mut_ptr(),
                buf.as_mut_ptr(),
                buf.len(),
                &mut result,
            ) == 0
                && !result.is_null()
                && !(*result).pw_dir.is_null()
            {
                Path::new(OsStr::from_bytes(
                    CStr::from_ptr((*result).pw_dir).to_bytes(),
                ))
                .to_owned()
            } else {
                PathBuf::from("/")
            }
        }
    })
}
pub fn config_home() -> PathBuf {
    home().join(".config")
}
pub fn data_home() -> PathBuf {
    home().join(".local/share")
}
pub fn cache_home() -> PathBuf {
    home().join(".cache")
}
pub fn state_home() -> PathBuf {
    home().join(".local/state")
}
pub fn runtime_directory() -> PathBuf {
    // SAFETY: getuid takes no arguments and cannot fail.
    PathBuf::from(format!("/run/user/{}", unsafe { libc::getuid() }))
}
pub fn data_directories() -> Vec<PathBuf> {
    vec![
        data_home().join("flatpak/exports/share"),
        "/var/lib/flatpak/exports/share".into(),
        "/usr/local/share".into(),
        "/usr/share".into(),
        "/var/lib/snapd/desktop".into(),
    ]
}
pub fn config_directories() -> Vec<PathBuf> {
    vec!["/etc/xdg".into()]
}
/// Compatibility path for existing Cutefish configuration, not a renamed Lawn path.
pub fn cutefish_config(name: &str) -> PathBuf {
    let mut p = config_home().into_os_string();
    p.push("/cutefish/");
    p.push(name);
    p.push(".conf");
    p.into()
}
#[derive(Clone, Copy)]
pub enum UserDirectory {
    Desktop,
    Documents,
    Downloads,
    Music,
    Pictures,
    PublicShare,
    Templates,
    Videos,
}
pub fn user_directory(d: UserDirectory) -> PathBuf {
    user_directory_from(d, config_home().join("user-dirs.dirs"))
}
pub fn user_directory_from(d: UserDirectory, file: impl AsRef<Path>) -> PathBuf {
    let (key, fallback) = match d {
        UserDirectory::Desktop => ("DESKTOP", "Desktop"),
        UserDirectory::Documents => ("DOCUMENTS", "Documents"),
        UserDirectory::Downloads => ("DOWNLOAD", "Downloads"),
        UserDirectory::Music => ("MUSIC", "Music"),
        UserDirectory::Pictures => ("PICTURES", "Pictures"),
        UserDirectory::PublicShare => ("PUBLICSHARE", "Public"),
        UserDirectory::Templates => ("TEMPLATES", "Templates"),
        UserDirectory::Videos => ("VIDEOS", "Videos"),
    };
    let prefix = format!("XDG_{key}_DIR=");
    if let Ok(b) = std::fs::read(file)
        && let Some(mut value) = b
            .split(|&c| c == b'\n')
            .map(|s| s.strip_suffix(b"\r").unwrap_or(s))
            .filter_map(|s| s.strip_prefix(prefix.as_bytes()))
            .next_back()
    {
        if value.len() > 2 && value.first() == Some(&b'"') && value.last() == Some(&b'"') {
            value = &value[1..value.len() - 1]
        }
        let mut bytes = if let Some(rest) = value.strip_prefix(b"$HOME") {
            let mut b = home().as_os_str().as_bytes().to_vec();
            b.extend_from_slice(rest);
            b
        } else {
            value.to_vec()
        };
        if bytes.len() > 1 && bytes.last() == Some(&b'/') {
            bytes.pop();
        }
        return Path::new(OsStr::from_bytes(&bytes)).to_owned();
    }
    home().join(fallback)
}
pub fn find_executable(program: &str) -> Option<PathBuf> {
    fn executable(p: &Path) -> bool {
        let Ok(c) = CString::new(p.as_os_str().as_bytes()) else {
            return false;
        };
        // SAFETY: c is NUL terminated, and access() does not retain it.
        unsafe { libc::access(c.as_ptr(), libc::X_OK) == 0 }
    }
    if program.is_empty() {
        return None;
    }
    if program.contains('/') {
        let p = Path::new(program);
        return executable(p).then(|| p.to_owned());
    }
    [
        home().join(".local/bin"),
        "/usr/local/sbin".into(),
        "/usr/local/bin".into(),
        "/usr/sbin".into(),
        "/usr/bin".into(),
        "/sbin".into(),
        "/bin".into(),
        "/snap/bin".into(),
    ]
    .into_iter()
    .map(|d| d.join(program))
    .find(|p| executable(p))
}
