// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! Reuse the original Settings INI and keys; never overwrite normal size
//! with the dimensions of a full-screen or maximized surface.
use super::geometry::SizeF;
use crate::base::{geometry::Size, paths, settings::Settings};
use std::{io, path::PathBuf, time::Duration};
pub const SAVE_DELAY: Duration = Duration::from_millis(300);
pub fn store_path(application_id: &str) -> Option<PathBuf> {
    let p = application_id
        .strip_prefix("cutefish-")
        .unwrap_or(application_id);
    if p.is_empty() || std::path::Path::new(p).file_name() != Some(std::ffi::OsStr::new(p)) {
        None
    } else {
        Some(paths::cutefish_config(p))
    }
}
#[derive(Clone, Debug)]
pub struct WindowRestore {
    path: PathBuf,
    id: String,
}
impl WindowRestore {
    pub fn new(path: impl Into<PathBuf>, id: impl Into<String>) -> Self {
        Self {
            path: path.into(),
            id: id.into(),
        }
    }
    pub fn for_application(app: &str, id: impl Into<String>) -> Option<Self> {
        Some(Self::new(store_path(app)?, id))
    }
    pub fn load(&self, current: SizeF, min: SizeF, max: SizeF) -> (SizeF, bool) {
        if self.id.is_empty() {
            return (current, false);
        }
        let s = Settings::new(&self.path);
        let k = format!("WindowSize/{}", self.id);
        let size = s
            .size_value(&k)
            .filter(|s| s.width > 0 && s.height > 0)
            .map(|s| SizeF {
                width: (s.width as f64).clamp(min.width, max.width.max(min.width)),
                height: (s.height as f64).clamp(min.height, max.height.max(min.height)),
            })
            .unwrap_or(current);
        (
            size,
            min != max && s.bool_value(&format!("WindowMaximized/{}", self.id), false),
        )
    }
    pub fn save_size(&self, size: SizeF, maximized: bool, full_screen: bool) -> io::Result<()> {
        if self.id.is_empty() || maximized || full_screen {
            return Ok(());
        }
        let mut s = Settings::new(&self.path);
        s.set_size(
            &format!("WindowSize/{}", self.id),
            Size::new(size.width.round() as i32, size.height.round() as i32),
        );
        s.sync()
    }
    pub fn save_maximized(&self, maximized: bool, full_screen: bool) -> io::Result<()> {
        if self.id.is_empty() || full_screen {
            return Ok(());
        }
        let mut s = Settings::new(&self.path);
        let k = format!("WindowMaximized/{}", self.id);
        if s.bool_value(&k, false) == maximized {
            return Ok(());
        }
        if maximized {
            s.set_bool(&k, true)
        } else {
            s.remove(&k)
        }
        s.sync()
    }
}
