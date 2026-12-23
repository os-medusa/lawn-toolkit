// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! Ordered MIME offers and the GPUI clipboard. No shadow system clipboard.
pub const TEXT_TYPES: [&str; 5] = [
    "text/plain;charset=utf-8",
    "text/plain",
    "UTF8_STRING",
    "STRING",
    "TEXT",
];
pub const URI_LIST: &str = "text/uri-list";
#[derive(Copy, Clone, PartialEq, Eq, Debug, Default)]
pub enum ClipboardMode {
    #[default]
    Clipboard,
    Selection,
}
#[derive(Default, Clone, Debug, PartialEq, Eq)]
pub struct MimeData {
    entries: Vec<(String, Vec<u8>)>,
}
impl MimeData {
    pub fn set_data(&mut self, format: impl Into<String>, bytes: impl Into<Vec<u8>>) {
        let format = format.into();
        if let Some((_, data)) = self.entries.iter_mut().find(|(f, _)| f == &format) {
            *data = bytes.into();
        } else {
            self.entries.push((format, bytes.into()));
        }
    }
    pub fn data(&self, format: &str) -> Option<&[u8]> {
        self.entries
            .iter()
            .find(|(f, _)| f == format)
            .map(|(_, d)| d.as_slice())
    }
    pub fn formats(&self) -> impl Iterator<Item = &str> {
        self.entries.iter().map(|(f, _)| f.as_str())
    }
    pub fn entries(&self) -> &[(String, Vec<u8>)] {
        &self.entries
    }
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
    pub fn has_format(&self, format: &str) -> bool {
        self.data(format).is_some()
    }
    pub fn set_text(&mut self, text: impl AsRef<str>) {
        self.set_data(TEXT_TYPES[0], text.as_ref().as_bytes());
    }
    pub fn text(&self) -> Option<&[u8]> {
        TEXT_TYPES.iter().find_map(|f| self.data(f))
    }
    pub fn set_urls<S: AsRef<str>>(&mut self, urls: &[S]) {
        let mut s = String::new();
        for u in urls {
            s.push_str(u.as_ref());
            s.push_str("\r\n");
        }
        self.set_data(URI_LIST, s);
    }
    /// C++ stores bytes: no replacement or UTF-8 conversion for arbitrary MIME.
    pub fn urls(&self) -> Vec<&[u8]> {
        self.data(URI_LIST)
            .into_iter()
            .flat_map(|s| s.split(|b| *b == b'\n'))
            .map(|s| s.strip_suffix(b"\r").unwrap_or(s))
            .filter(|s| !s.is_empty() && s[0] != b'#')
            .collect()
    }
}
#[cfg(feature = "gpui-fast")]
pub use native::*;
#[cfg(feature = "gpui-fast")]
mod native {
    use super::*;
    use gpui::{App, ClipboardEntry, ClipboardItem, Task};
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub enum ClipboardError {
        UnsupportedMime(String),
        InvalidText,
        SelectionUnavailable,
        Platform(String),
    }
    pub struct Clipboard;
    impl Clipboard {
        /// Only promise formats that each native GPUI backend can publish to another process.
        /// External paths may be *read* on supported backends, not written as fictitious text/uri-list.
        pub fn set_mime_data(
            cx: &App,
            mode: ClipboardMode,
            data: &MimeData,
        ) -> Result<(), ClipboardError> {
            for (format, bytes) in data.entries() {
                if !TEXT_TYPES.contains(&format.as_str()) {
                    return Err(ClipboardError::UnsupportedMime(format.clone()));
                }
                if Some(bytes.as_slice()) != data.text() {
                    return Err(ClipboardError::UnsupportedMime(format.clone()));
                }
            }
            let item = if let Some(bytes) = data.text() {
                ClipboardItem::new_string(
                    std::str::from_utf8(bytes)
                        .map_err(|_| ClipboardError::InvalidText)?
                        .to_owned(),
                )
            } else {
                ClipboardItem { entries: vec![] }
            };
            match mode {
                ClipboardMode::Clipboard => cx.write_to_clipboard(item),
                #[cfg(any(target_os = "linux", target_os = "freebsd"))]
                ClipboardMode::Selection => cx.write_to_primary(item),
                #[cfg(not(any(target_os = "linux", target_os = "freebsd")))]
                ClipboardMode::Selection => return Err(ClipboardError::SelectionUnavailable),
            }
            Ok(())
        }
        pub fn set_text(cx: &App, mode: ClipboardMode, text: &str) -> Result<(), ClipboardError> {
            let mut d = MimeData::default();
            d.set_text(text);
            Self::set_mime_data(cx, mode, &d)
        }
        pub fn clear(cx: &App, mode: ClipboardMode) -> Result<(), ClipboardError> {
            Self::set_mime_data(cx, mode, &MimeData::default())
        }
        fn from_item(item: Option<ClipboardItem>) -> MimeData {
            let mut d = MimeData::default();
            if let Some(item) = item {
                let mut s = None::<String>;
                let mut urls = vec![];
                for e in item.entries {
                    match e {
                        ClipboardEntry::String(v) => {
                            s.get_or_insert_with(String::new).push_str(&v.text)
                        }
                        ClipboardEntry::ExternalPaths(p) => {
                            urls.extend(p.0.iter().map(crate::base::url::from_local_file))
                        }
                        ClipboardEntry::Image(image) => {
                            d.set_data(image.format.mime_type(), image.bytes)
                        }
                    }
                }
                if let Some(s) = s {
                    d.set_text(s)
                }
                if !urls.is_empty() {
                    d.set_urls(&urls)
                }
            }
            d
        }
        pub fn request(cx: &App, mode: ClipboardMode) -> Task<Result<MimeData, ClipboardError>> {
            match mode {
                ClipboardMode::Clipboard => {
                    let read = cx.read_from_clipboard_async();
                    cx.foreground_executor().spawn(async move {
                        read.await
                            .map(Self::from_item)
                            .map_err(|e| ClipboardError::Platform(e.to_string()))
                    })
                }
                #[cfg(any(target_os = "linux", target_os = "freebsd"))]
                ClipboardMode::Selection => {
                    Task::ready(Ok(Self::from_item(cx.read_from_primary())))
                }
                #[cfg(not(any(target_os = "linux", target_os = "freebsd")))]
                ClipboardMode::Selection => Task::ready(Err(ClipboardError::SelectionUnavailable)),
            }
        }
    }
}
