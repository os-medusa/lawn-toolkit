// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! Configuration for subsequently created toolkit fontconfig lookup contexts.
//! GPUI does not expose replacement of the renderer's fontconfig handle.
use std::{
    path::{Path, PathBuf},
    sync::RwLock,
};
static CONFIG: RwLock<Option<PathBuf>> = RwLock::new(None);
pub fn set_text_configuration_file(path: impl AsRef<Path>) {
    let p = path.as_ref();
    *CONFIG.write().unwrap() = (!p.as_os_str().is_empty()).then(|| p.into())
}
pub fn text_configuration_file() -> Option<PathBuf> {
    CONFIG.read().unwrap().clone()
}
