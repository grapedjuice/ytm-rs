//! Android has no tray: the media notification stands in for it.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(dead_code)]
pub enum Cmd {
    Click, Toggle, PlayPause, Next, Prev, Recognize, Quit,
}

pub fn double_click_time() -> std::time::Duration {
    std::time::Duration::from_millis(500)
}

#[derive(Debug)]
pub struct Unsupported(pub String);

impl std::fmt::Display for Unsupported {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Unsupported {}

pub struct Tray;

impl Tray {
    pub fn new(_: &crate::appicon::Variant, _: impl Fn() + Send + Sync + Clone + 'static) -> anyhow::Result<Self> {
        Err(Unsupported("The Android app uses its media notification".into()).into())
    }
    pub fn set_shown(&mut self, _: bool) {}
    pub fn set_now(&mut self, _: Option<(&str, &str)>, _: bool) {}
}

pub fn take() -> Vec<Cmd> { Vec::new() }
