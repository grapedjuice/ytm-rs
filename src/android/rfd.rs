//! File selection runs on Aeri's picker threads. Android content URIs are copied
//! into cache so the existing parsers can seek and reopen them by path.
use std::path::{Path, PathBuf};

#[derive(Default)]
pub struct FileDialog {
    name: String,
    title: String,
    extensions: Vec<String>,
}

impl FileDialog {
    pub fn new() -> Self { Self::default() }
    pub fn set_title(mut self, title: impl Into<String>) -> Self {
        self.title = title.into();
        self
    }
    pub fn add_filter(mut self, _: impl Into<String>, extensions: &[&str]) -> Self {
        self.extensions = extensions.iter().map(|s| s.to_string()).collect();
        self
    }
    pub fn set_file_name(mut self, name: impl Into<String>) -> Self {
        self.name = name.into();
        self
    }
    pub fn set_directory(mut self, path: impl AsRef<Path>) -> Self {
        self.name = path.as_ref().to_string_lossy().to_string();
        self
    }
    fn paths(self, action: &str) -> Option<Vec<PathBuf>> {
        let arg = serde_json::json!({"title": self.title,"name":self.name,"extensions":self.extensions});
        let response = super::request(action, &arg.to_string()).ok()?;
        let files: Vec<PathBuf> = serde_json::from_str(&response).ok()?;
        (!files.is_empty()).then_some(files)
    }
    pub fn pick_file(self) -> Option<PathBuf> { self.paths("file")?.pop() }
    pub fn pick_files(self) -> Option<Vec<PathBuf>> { self.paths("files") }
    pub fn pick_folder(self) -> Option<PathBuf> { self.paths("folder")?.pop() }
    pub fn save_file(self) -> Option<PathBuf> { self.paths("save")?.pop() }
}
