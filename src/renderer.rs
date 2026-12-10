//! Which GPU API draws the window. OpenGL unless the user picks wgpu (Vulkan; Metal on
//! macOS) in Settings › Window. The UI is a few thousand 2D triangles that only redraw
//! when something changes, so wgpu brings no visible speedup here, and it was measured
//! at about three times the memory and five times the video memory (issue #42). It's
//! there for drivers whose OpenGL misdraws, or for whoever prefers it.

use std::path::Path;
use std::sync::OnceLock;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Renderer {
    OpenGl,
    Wgpu,
}

static ACTIVE: OnceLock<Renderer> = OnceLock::new();

/// A one-time relaunch on the other renderer after this one could not create a window:
/// wgpu after OpenGL failed, or OpenGL after wgpu did.
const RETRY_WGPU: &str = "--renderer-retry=wgpu";
const RETRY_OPENGL: &str = "--renderer-retry=opengl";
const RETRY_PREFIX: &str = "--renderer-retry";

/// The renderer this launch is a retry on, if it is one. A retry never retries again.
pub fn retry() -> Option<Renderer> {
    retry_in(std::env::args_os().skip(1))
}

fn retry_in(mut args: impl Iterator<Item = std::ffi::OsString>) -> Option<Renderer> {
    args.find_map(|a| match a.to_str()? {
        RETRY_WGPU => Some(Renderer::Wgpu),
        RETRY_OPENGL => Some(Renderer::OpenGl),
        _ => None,
    })
}

/// The relaunch's arguments: this launch's own (a jam link to join, say), without the
/// predecessor's `--after=` or an earlier retry flag, plus the flag to retry on `on`.
pub fn retry_args(args: impl Iterator<Item = std::ffi::OsString>, on: Renderer) -> Vec<String> {
    let mut out: Vec<String> = args
        .filter_map(|a| a.into_string().ok())
        .filter(|a| !a.starts_with("--after=") && !a.starts_with(RETRY_PREFIX))
        .collect();
    out.push(if on == Renderer::Wgpu { RETRY_WGPU } else { RETRY_OPENGL }.into());
    out
}

/// The renderer a retry asks for, else the saved choice. A wgpu that can't open a window
/// isn't checked for here: eframe finds out while making its own, and `main` then
/// relaunches on OpenGL. Checking first cost every wgpu launch a second GPU instance.
pub fn init(data_dir: &Path) -> Renderer {
    let r = pick(retry(), data_dir);
    let _ = ACTIVE.set(r);
    r
}

fn pick(retry: Option<Renderer>, data_dir: &Path) -> Renderer {
    retry.unwrap_or_else(|| load(data_dir))
}

/// The renderer this run draws with.
pub fn active() -> Renderer {
    *ACTIVE.get_or_init(|| Renderer::OpenGl)
}

pub fn load(data_dir: &Path) -> Renderer {
    match std::fs::read_to_string(data_dir.join("renderer")).unwrap_or_default().trim() {
        "wgpu" => Renderer::Wgpu,
        _ => Renderer::OpenGl,
    }
}

pub fn save(data_dir: &Path, r: Renderer) -> std::io::Result<()> {
    std::fs::write(data_dir.join("renderer"), if r == Renderer::Wgpu { "wgpu" } else { "opengl" })
}

/// The API wgpu draws through here.
pub fn api_name() -> &'static str {
    if cfg!(target_os = "macos") { "Metal" } else { "Vulkan" }
}

pub fn backends() -> wgpu::Backends {
    if cfg!(target_os = "macos") { wgpu::Backends::METAL } else { wgpu::Backends::VULKAN }
}

/// eframe's wgpu settings: only [`backends`], so "Vulkan" never quietly means DX12 or GL.
/// And memory over speed (#154): wgpu's default sets aside big blocks of video memory up
/// front, and eframe's keeps three window-sized images in flight. At a Retina window's
/// size that was over 1.2 GB of video memory, which a Mac counts as the app's own; the
/// UI needs neither.
pub fn wgpu_options() -> eframe::egui_wgpu::WgpuConfiguration {
    let mut setup = eframe::egui_wgpu::WgpuSetupCreateNew::without_display_handle();
    setup.instance_descriptor.backends = backends();
    let device = setup.device_descriptor.clone();
    setup.device_descriptor = std::sync::Arc::new(move |adapter| wgpu::DeviceDescriptor { memory_hints: wgpu::MemoryHints::MemoryUsage, ..device(adapter) });
    eframe::egui_wgpu::WgpuConfiguration {
        surface: eframe::egui_wgpu::SurfaceConfig {
            present_mode: wgpu::PresentMode::AutoVsync,
            desired_maximum_frame_latency: Some(1),
        },
        wgpu_setup: eframe::egui_wgpu::WgpuSetup::CreateNew(setup),
        ..Default::default()
    }
}

/// Whether a wgpu adapter answers. Only for deciding whether to retry on wgpu after
/// OpenGL failed; it builds a GPU instance of its own, so never on the way to a window.
pub fn available() -> bool {
    let mut desc = wgpu::InstanceDescriptor::new_without_display_handle();
    desc.backends = backends();
    let instance = wgpu::Instance::new(desc);
    let Ok(rt) = tokio::runtime::Builder::new_current_thread().build() else { return false };
    let adapter = rt.block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default()));
    adapter.is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::OsString;

    fn os(args: &[&str]) -> impl Iterator<Item = OsString> {
        args.iter().map(OsString::from).collect::<Vec<_>>().into_iter()
    }

    #[test]
    fn retry_args_keep_the_launch_and_add_the_flag() {
        let launch = ["--after=42", "ytm-rs://jam/ABC123"];
        assert_eq!(retry_args(os(&launch), Renderer::Wgpu), ["ytm-rs://jam/ABC123", RETRY_WGPU]);
        assert_eq!(retry_args(os(&launch), Renderer::OpenGl), ["ytm-rs://jam/ABC123", RETRY_OPENGL]);
        assert_eq!(retry_args(std::iter::empty(), Renderer::Wgpu), [RETRY_WGPU]);
    }

    #[test]
    fn retry_args_drop_an_earlier_retry() {
        let launch = ["--after=7", RETRY_WGPU, "ytm-rs://jam/ABC123", "--renderer-retry"];
        assert_eq!(retry_args(os(&launch), Renderer::OpenGl), ["ytm-rs://jam/ABC123", RETRY_OPENGL]);
        let args = retry_args(os(&[RETRY_OPENGL]), Renderer::Wgpu);
        assert_eq!(retry_in(args.into_iter().map(OsString::from)), Some(Renderer::Wgpu));
    }

    #[test]
    fn retry_reads_either_direction() {
        assert_eq!(retry_in(os(&["ytm-rs://jam/ABC123"])), None);
        assert_eq!(retry_in(os(&[RETRY_WGPU])), Some(Renderer::Wgpu));
        assert_eq!(retry_in(os(&["--after=1", RETRY_OPENGL])), Some(Renderer::OpenGl));
    }

    #[test]
    fn pick_keeps_wgpu_and_follows_a_retry() {
        let dir = std::env::temp_dir().join(format!("ytm-renderer-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(pick(None, &dir), Renderer::OpenGl);
        save(&dir, Renderer::Wgpu).unwrap();
        // Saved wgpu stays wgpu: no adapter check turns it into OpenGL here.
        assert_eq!(pick(None, &dir), Renderer::Wgpu);
        assert_eq!(pick(Some(Renderer::OpenGl), &dir), Renderer::OpenGl);
        save(&dir, Renderer::OpenGl).unwrap();
        assert_eq!(pick(Some(Renderer::Wgpu), &dir), Renderer::Wgpu);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
