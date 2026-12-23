// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! Desktop file picker. GPUI's basic API uses the native portal on Linux.
//! An option not representable by that API returns Unsupported, never a
//! deceptively unfiltered dialog. A dropped task cannot dismiss the OS picker.
use std::path::PathBuf;
#[derive(Default, Copy, Clone, Debug, PartialEq, Eq)]
pub enum Mode {
    #[default]
    OpenFile,
    OpenFiles,
    OpenFolder,
    SaveFile,
}
#[derive(Clone, Default, Debug, Eq, PartialEq)]
pub struct Filter {
    pub name: String,
    pub patterns: Vec<String>,
    pub mime_types: Vec<String>,
}
impl Filter {
    pub fn from_name_filter(input: &str) -> Self {
        let mut name = "";
        let mut pattern = input;
        if let (Some(open), Some(close)) = (input.rfind('('), input.rfind(')'))
            && close > open
            && close + 1 == input.trim_end_matches([' ', '\t']).len()
        {
            name = input[..open].trim_matches([' ', '\t']);
            pattern = &input[open + 1..close];
        }
        let patterns: Vec<_> = pattern
            .split(' ')
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
            .collect();
        Self {
            name: if name.is_empty() {
                patterns.join(" ")
            } else {
                name.into()
            },
            patterns,
            mime_types: Vec::new(),
        }
    }
}
#[derive(Clone, Default, Debug, PartialEq, Eq)]
pub struct Choice {
    pub id: String,
    pub label: String,
    pub options: Vec<(String, String)>,
    pub selected: String,
}
#[derive(Clone, Debug)]
pub struct FileChooser {
    pub mode: Mode,
    pub title: String,
    pub accept_label: String,
    pub filters: Vec<Filter>,
    pub current_filter: String,
    pub choices: Vec<Choice>,
    pub current_folder: Option<PathBuf>,
    pub current_file: Option<PathBuf>,
    pub modal: bool,
}
impl Default for FileChooser {
    fn default() -> Self {
        Self {
            mode: Mode::OpenFile,
            title: String::new(),
            accept_label: String::new(),
            filters: vec![],
            current_filter: String::new(),
            choices: vec![],
            current_folder: None,
            current_file: None,
            modal: true,
        }
    }
}
#[derive(Debug, PartialEq, Eq)]
pub enum FileChooserError {
    Unsupported(&'static str),
    Platform(String),
}
impl FileChooser {
    pub fn title(&self) -> String {
        if self.title.is_empty() {
            crate::ui::translation::tr(match self.mode {
                Mode::SaveFile => "Save File",
                Mode::OpenFolder => "Open Folder",
                _ => "Open File",
            })
        } else {
            self.title.clone()
        }
    }
    pub fn validate_basic(&self) -> Result<(), FileChooserError> {
        use FileChooserError::Unsupported;
        if !self.filters.is_empty() || !self.current_filter.is_empty() {
            return Err(Unsupported("filters"));
        }
        if !self.choices.is_empty() {
            return Err(Unsupported("choices"));
        }
        if !self.modal {
            return Err(Unsupported("non-modal file picker"));
        }
        if self.mode == Mode::SaveFile && !self.accept_label.is_empty() {
            return Err(Unsupported("accept label"));
        }
        if !self.title.is_empty() {
            return Err(Unsupported("custom title"));
        }
        if self.current_folder.is_some() && self.mode != Mode::SaveFile {
            return Err(Unsupported("initial folder for open"));
        }
        Ok(())
    }
    #[cfg(feature = "gpui-fast")]
    pub fn open(
        &self,
        cx: &gpui::App,
    ) -> Result<gpui::Task<Result<Option<Vec<PathBuf>>, FileChooserError>>, FileChooserError> {
        use gpui::PathPromptOptions;
        self.validate_basic()?;
        if self.mode == Mode::SaveFile {
            let dir = self
                .current_folder
                .as_deref()
                .or_else(|| self.current_file.as_deref().and_then(|p| p.parent()))
                .unwrap_or(std::path::Path::new(""));
            let suggested = self
                .current_file
                .as_deref()
                .and_then(|p| p.file_name())
                .and_then(|s| s.to_str());
            let wait = cx.prompt_for_new_path(dir, suggested);
            Ok(cx.foreground_executor().spawn(async move {
                wait.await
                    .map_err(|e| FileChooserError::Platform(e.to_string()))?
                    .map(|v| v.map(|p| vec![p]))
                    .map_err(|e| FileChooserError::Platform(e.to_string()))
            }))
        } else {
            let wait = cx.prompt_for_paths(PathPromptOptions {
                files: self.mode != Mode::OpenFolder,
                directories: self.mode == Mode::OpenFolder,
                multiple: self.mode == Mode::OpenFiles,
                prompt: (!self.accept_label.is_empty()).then(|| self.accept_label.clone().into()),
            });
            Ok(cx.foreground_executor().spawn(async move {
                wait.await
                    .map_err(|e| FileChooserError::Platform(e.to_string()))?
                    .map_err(|e| FileChooserError::Platform(e.to_string()))
            }))
        }
    }
}

/// Decode only local file URIs, preserving non-UTF-8 Linux filenames and
/// leaving malformed percent escapes literal, as the upstream portal path did.
#[cfg(target_os = "linux")]
pub fn local_path(uri: &str) -> Option<PathBuf> {
    use std::os::unix::ffi::OsStringExt;
    let path = uri.strip_prefix("file://")?;
    let path = if path.starts_with("localhost/") {
        &path[9..]
    } else {
        path
    };
    if !path.starts_with('/') {
        return None;
    }
    let bytes = path.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let (Some(h), Some(l)) = (
                (bytes[i + 1] as char).to_digit(16),
                (bytes[i + 2] as char).to_digit(16),
            )
        {
            out.push((h * 16 + l) as u8);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    Some(std::ffi::OsString::from_vec(out).into())
}
/// Options and selections for ashpd's native Linux file chooser portal.
/// ashpd 0.14 does not expose the response's current_filter or a request
/// handle before awaiting the response. Neither value nor cancellation is
/// guessed. A program needing the selected filter must not rely on this API.
#[cfg(all(target_os = "linux", feature = "file-portal"))]
pub mod portal {
    use super::*;
    pub use ashpd::WindowIdentifier;
    use ashpd::desktop::file_chooser::{Choice as PortalChoice, FileFilter, SelectedFiles};
    #[derive(Debug, PartialEq, Eq)]
    pub struct Selection {
        pub paths: Vec<PathBuf>,
        pub choices: Vec<(String, String)>,
    }
    impl Filter {
        fn to_portal(&self) -> FileFilter {
            let mut f = FileFilter::new(&self.name);
            for m in &self.mime_types {
                f = f.mimetype(m);
            }
            for p in &self.patterns {
                f = f.glob(p);
            }
            f
        }
    }
    impl Choice {
        fn to_portal(&self) -> PortalChoice {
            let mut c = PortalChoice::new(&self.id, &self.label, &self.selected);
            for (k, v) in &self.options {
                c = c.insert(k, v);
            }
            c
        }
    }
    impl FileChooser {
        /// Pass the caller's exported XDG parent, or None for an unparented
        /// dialog. The simpler open() uses GPUI's current native parent.
        pub async fn open_portal(
            &self,
            parent: Option<WindowIdentifier>,
        ) -> Result<Option<Selection>, FileChooserError> {
            let err = |e: ashpd::Error| FileChooserError::Platform(e.to_string());
            let filters = self.filters.iter().map(Filter::to_portal);
            let choices = self.choices.iter().map(Choice::to_portal);
            let current = self
                .filters
                .iter()
                .find(|f| f.name == self.current_filter)
                .map(Filter::to_portal);
            let accept = (!self.accept_label.is_empty()).then_some(self.accept_label.as_str());
            let title = self.title();
            let request = if self.mode == Mode::SaveFile {
                let file = self.current_file.as_deref();
                SelectedFiles::save_file()
                    .identifier(parent)
                    .modal(self.modal)
                    .title(title.as_str())
                    .accept_label(accept)
                    .filters(filters)
                    .choices(choices)
                    .current_filter(current)
                    .current_name(file.and_then(|f| f.file_name()).and_then(|s| s.to_str()))
                    .current_folder::<&std::path::Path>(self.current_folder.as_deref())
                    .map_err(err)?
                    .current_file::<&std::path::Path>(file.filter(|p| p.exists()))
                    .map_err(err)?
                    .send()
                    .await
            } else {
                SelectedFiles::open_file()
                    .identifier(parent)
                    .modal(self.modal)
                    .title(title.as_str())
                    .accept_label(accept)
                    .multiple(self.mode == Mode::OpenFiles)
                    .directory(self.mode == Mode::OpenFolder)
                    .filters(filters)
                    .choices(choices)
                    .current_filter(current)
                    .current_folder::<&std::path::Path>(self.current_folder.as_deref())
                    .map_err(err)?
                    .send()
                    .await
            }
            .map_err(err)?;
            match request.response() {
                Ok(result) => Ok(Some(Selection {
                    paths: result
                        .uris()
                        .iter()
                        .filter_map(|u| local_path(u.as_str()))
                        .collect(),
                    choices: result.choices().to_vec(),
                })),
                Err(ashpd::Error::Response(ashpd::desktop::ResponseError::Cancelled)) => Ok(None),
                Err(other) => Err(err(other)),
            }
        }
    }
}
