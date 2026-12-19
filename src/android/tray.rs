//! Android has no system tray. Let the existing UI turn off close-to-tray.
#[allow(dead_code)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cmd { Click, Toggle, PlayPause, Next, Prev, Recognize, Quit }

pub fn double_click_time() -> std::time::Duration { std::time::Duration::from_millis(300) }

#[derive(Debug)]
pub struct Unsupported(pub String);
impl std::fmt::Display for Unsupported {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { f.write_str(&self.0) }
}
impl std::error::Error for Unsupported {}

pub struct Tray;
impl Tray {
    pub fn new(_: &crate::appicon::Variant, _: bool, _: impl Fn() + Send + Sync + Clone + 'static) -> anyhow::Result<Self> {
        Err(Unsupported(crate::tr!("android-no-tray").to_owned()).into())
    }
    pub fn visible(&self) -> bool { false }
    pub fn set_shown(&mut self, _: bool) {}
    pub fn set_now(&mut self, _: Option<(&str, &str)>, _: bool) {}
}
pub fn take() -> Vec<Cmd> { vec![] }
pub fn interacting() -> bool { false }
pub fn finish_interaction() {}
