//! Windows 11's material behind the window (Settings › Appearance › Window material),
//! in any theme: Mica, Mica Alt or Acrylic. The window must be created see-through,
//! so a change applies from the next start, and only OpenGL's window can be (Vulkan's
//! swapchain isn't composited that way).

use std::path::Path;
use std::sync::OnceLock;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Backdrop {
    #[default]
    None,
    Mica,
    MicaAlt,
    Acrylic,
}

impl Backdrop {
    pub const ALL: [Self; 4] = [Self::None, Self::Mica, Self::MicaAlt, Self::Acrylic];

    pub fn label(self) -> &'static str {
        match self {
            Self::None => crate::tr!("ui-none"),
            Self::Mica => "Mica",
            Self::MicaAlt => "Mica Alt",
            Self::Acrylic => "Acrylic",
        }
    }

    fn key(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Mica => "mica",
            Self::MicaAlt => "mica_alt",
            Self::Acrylic => "acrylic",
        }
    }
}

static ACTIVE: OnceLock<Backdrop> = OnceLock::new();

pub fn load(data_dir: &Path) -> Backdrop {
    let saved = std::fs::read_to_string(data_dir.join("backdrop")).unwrap_or_default();
    Backdrop::ALL.into_iter().find(|b| b.key() == saved.trim()).unwrap_or_default()
}

pub fn save(data_dir: &Path, b: Backdrop) -> std::io::Result<()> {
    std::fs::write(data_dir.join("backdrop"), b.key())
}

/// Settle this run's material, before the window opens. Returns whether the window has
/// to be see-through.
pub fn init(data_dir: &Path, renderer: crate::renderer::Renderer) -> bool {
    let b = if supported() && renderer == crate::renderer::Renderer::OpenGl { load(data_dir) } else { Backdrop::None };
    log::info!("backdrop: {b:?}");
    let _ = ACTIVE.set(b);
    b != Backdrop::None
}

/// The material this run's window was made with.
pub fn active() -> Backdrop {
    *ACTIVE.get_or_init(Backdrop::default)
}

/// Whether the material shows: when it's on, it takes the place of the pages' background.
pub fn shows() -> bool {
    active() != Backdrop::None
}

/// Windows 11 22H2 or later, where `DWMWA_SYSTEMBACKDROP_TYPE` exists.
#[cfg(windows)]
pub fn supported() -> bool {
    windows_build().is_some_and(|build| build >= 22621)
}

/// The Windows build this runs on (22000 and up is Windows 11), as the registry says.
#[cfg(windows)]
pub fn windows_build() -> Option<u32> {
    use windows::Win32::System::Registry::{HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ, RegGetValueW};
    use windows::core::w;
    let mut buf = [0u16; 16];
    let mut size = std::mem::size_of_val(&buf) as u32;
    // SAFETY: an out-buffer of the size passed; the strings are static.
    let read = unsafe { RegGetValueW(HKEY_LOCAL_MACHINE, w!(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion"), w!("CurrentBuildNumber"), RRF_RT_REG_SZ, None, Some(buf.as_mut_ptr() as *mut _), Some(&mut size)) };
    let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    if read.is_err() {
        return None;
    }
    String::from_utf16_lossy(&buf[..len]).parse().ok()
}

#[cfg(not(windows))]
pub fn supported() -> bool {
    false
}

/// Note the window for `follow`, when this run has a material.
#[cfg(windows)]
pub fn prepare(hwnd: *mut std::ffi::c_void, floating: bool) {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::Shell::SetWindowSubclass;
    if active() != Backdrop::None || (floating && supported()) {
        WINDOW.store(hwnd, std::sync::atomic::Ordering::Relaxed);
        // SAFETY: the app's own window, on the thread that made it; the subclass lives as
        // long as the window.
        if !unsafe { SetWindowSubclass(HWND(hwnd), Some(settings_changed), 0, 0) }.as_bool() {
            log::warn!("backdrop: couldn't subclass the window");
        }
    }
}

#[cfg(not(windows))]
pub fn prepare(_hwnd: *mut std::ffi::c_void, _floating: bool) {}

#[cfg(windows)]
static WINDOW: std::sync::atomic::AtomicPtr<std::ffi::c_void> = std::sync::atomic::AtomicPtr::new(std::ptr::null_mut());

/// The last `follow` flags sent to Windows. A settings change can reset the material.
#[cfg(windows)]
static LAST: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(u8::MAX);

#[cfg(windows)]
static FLOATING_GLASS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

#[cfg(windows)]
pub fn floating_glass() -> bool {
    FLOATING_GLASS.load(std::sync::atomic::Ordering::Relaxed)
}

#[cfg(windows)]
pub(crate) fn set_floating_glass(on: bool) {
    FLOATING_GLASS.store(on, std::sync::atomic::Ordering::Relaxed);
}

/// The OpenGL renderer captured at startup, used when a native adapter query is unavailable.
#[cfg(windows)]
static GL_RENDERER: OnceLock<String> = OnceLock::new();

/// Records the GL renderer for the fallback adapter check.
#[cfg(windows)]
pub fn set_gl_renderer(renderer: String) {
    let _ = GL_RENDERER.set(renderer);
}

#[cfg(any(windows, test))]
/// Whether `renderer` names a software rasterizer rather than a hardware GPU.
fn software_renderer(renderer: &str) -> bool {
    let r = renderer.to_ascii_lowercase();
    r.contains("llvmpipe") || r.contains("software") || r.contains("swiftshader") || r.contains("basic render")
}

#[cfg(any(windows, test))]
fn glass_gpu_available(native_adapter: Option<bool>, renderer: Option<&str>) -> bool {
    native_adapter.unwrap_or_else(|| renderer.is_none_or(|renderer| !software_renderer(renderer)))
}

/// Windows Composition uses its own adapter, even when OpenGL draws through LLVMpipe.
#[cfg(windows)]
pub fn hardware_gpu_available() -> bool {
    static AVAILABLE: OnceLock<bool> = OnceLock::new();
    *AVAILABLE.get_or_init(|| {
        let native = match windows_gpu_available() {
            Ok(available) => Some(available),
            Err(error) => {
                log::warn!("backdrop: couldn't query Windows graphics adapters: {error}");
                None
            }
        };
        glass_gpu_available(native, GL_RENDERER.get().map(String::as_str))
    })
}

#[cfg(windows)]
fn windows_gpu_available() -> windows::core::Result<bool> {
    use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, DXGI_ADAPTER_FLAG_SOFTWARE, DXGI_ERROR_NOT_FOUND, IDXGIFactory1};
    // SAFETY: DXGI creates an owned factory; each adapter and description is queried
    // through its live interface, and the wrappers release them when they leave scope.
    unsafe {
        let factory: IDXGIFactory1 = CreateDXGIFactory1()?;
        for index in 0.. {
            let adapter = match factory.EnumAdapters1(index) {
                Ok(adapter) => adapter,
                Err(error) if error.code() == DXGI_ERROR_NOT_FOUND => return Ok(false),
                Err(error) => return Err(error),
            };
            let desc = adapter.GetDesc1()?;
            if desc.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 == 0 {
                let length = desc.Description.iter().position(|&c| c == 0).unwrap_or(desc.Description.len());
                log::info!("backdrop: Windows graphics adapter: {}", String::from_utf16_lossy(&desc.Description[..length]));
                return Ok(true);
            }
        }
    }
    Ok(false)
}

/// The material while `show`, in light or dark. Called every frame; only a change reaches
/// Windows. Only these two attributes, as Tauri's `window-vibrancy` sets them: the window
/// is already see-through and frameless, and its styles and frame are what snapping and
/// maximizing depend on.
#[cfg(windows)]
pub fn follow(show: bool, light: bool, floating: bool) {
    use std::sync::atomic::Ordering;
    use windows::Win32::Foundation::HWND;
    use windows::Win32::Graphics::Dwm::{DWMWA_USE_IMMERSIVE_DARK_MODE, DwmGetWindowAttribute};
    let hwnd = HWND(WINDOW.load(Ordering::Relaxed));
    if hwnd.0.is_null() {
        return;
    }
    // egui sets its dark theme on the window after the first frame, over ours: in light,
    // the material stayed dark (#109). So a window that lost ours counts as a change.
    let mut now = windows::core::BOOL::default();
    // SAFETY: the app's own window; the attribute is a BOOL, the size passed.
    let read = unsafe { DwmGetWindowAttribute(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE, &mut now as *mut _ as *mut _, std::mem::size_of_val(&now) as u32) };
    let kept = read.is_err() || now.as_bool() != light;
    let state = show as u8 | (light as u8) << 1 | (floating as u8) << 2;
    if LAST.swap(state, Ordering::Relaxed) != state || !kept {
        apply(hwnd, state);
    }
}

/// winit sets the system's light or dark on the window at every settings change, and
/// Windows sends one for many settings: put ours back straight away, drawing or not.
#[cfg(windows)]
unsafe extern "system" fn settings_changed(hwnd: windows::Win32::Foundation::HWND, msg: u32, wparam: windows::Win32::Foundation::WPARAM, lparam: windows::Win32::Foundation::LPARAM, _: usize, _: usize) -> windows::Win32::Foundation::LRESULT {
    use windows::Win32::UI::WindowsAndMessaging::{WM_POWERBROADCAST, WM_SETTINGCHANGE};
    // SAFETY: the window's own message, passed on as it came.
    let result = unsafe { windows::Win32::UI::Shell::DefSubclassProc(hwnd, msg, wparam, lparam) };
    let last = LAST.load(std::sync::atomic::Ordering::Relaxed);
    if matches!(msg, WM_SETTINGCHANGE | WM_POWERBROADCAST) && last != u8::MAX {
        apply(hwnd, last);
    }
    result
}

/// Send a `follow` state to Windows.
#[cfg(windows)]
fn apply(hwnd: windows::Win32::Foundation::HWND, state: u8) {
    use windows::Win32::Graphics::Dwm::{DWM_SYSTEMBACKDROP_TYPE, DWMSBT_MAINWINDOW, DWMSBT_NONE, DWMSBT_TABBEDWINDOW, DWMSBT_TRANSIENTWINDOW, DWMWA_SYSTEMBACKDROP_TYPE, DWMWA_USE_IMMERSIVE_DARK_MODE, DwmSetWindowAttribute};
    let (show, light, floating) = (state & 1 != 0, state & 2 != 0, state & 4 != 0);
    let dark = windows::core::BOOL::from(!light);
    let set_kind = |kind: DWM_SYSTEMBACKDROP_TYPE| {
        // SAFETY: the app's own window; the attribute takes this enum.
        unsafe { DwmSetWindowAttribute(hwnd, DWMWA_SYSTEMBACKDROP_TYPE, (&raw const kind).cast(), size_of_val(&kind) as u32) }
    };
    // SAFETY: the app's own window; the attribute takes a BOOL.
    let _ = unsafe { DwmSetWindowAttribute(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE, (&raw const dark).cast(), size_of_val(&dark) as u32) };

    // The floating player's OpenGL canvas is larger than its painted surface.
    // Native Acrylic ignores its window region on some drivers, so a small helper
    // window behind the controls owns that material instead.
    let kind = if show && !floating {
        match active() {
            Backdrop::None => DWMSBT_NONE,
            Backdrop::Mica => DWMSBT_MAINWINDOW,
            Backdrop::MicaAlt => DWMSBT_TABBEDWINDOW,
            Backdrop::Acrylic => DWMSBT_TRANSIENTWINDOW,
        }
    } else {
        DWMSBT_NONE
    };
    let applied = set_kind(kind);
    if !floating {
        set_floating_glass(false);
    }
    if let Err(e) = applied {
        log::warn!("backdrop: {e}");
    }
}

/// Why the glass can't run, or `None` when it can. `YTM_FORCE_GLASS=1` skips both
/// checks so the surface can be tested on machines that block it (a VM, for one).
#[cfg(windows)]
pub(crate) fn transparency_block() -> Option<&'static str> {
    if std::env::var_os("YTM_FORCE_GLASS").is_some() {
        return None;
    }
    use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
    use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
    use windows::core::w;

    let mut enabled = 1u32;
    let mut bytes = size_of_val(&enabled) as u32;
    let mut power = SYSTEM_POWER_STATUS::default();
    // SAFETY: each native query receives a correctly sized, initialized output value.
    unsafe {
        let _ = RegGetValueW(
            HKEY_CURRENT_USER,
            w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"),
            w!("EnableTransparency"),
            RRF_RT_REG_DWORD,
            None,
            Some((&raw mut enabled).cast()),
            Some(&mut bytes),
        );
        let _ = GetSystemPowerStatus(&mut power);
    }
    if enabled == 0 {
        return Some("Windows transparency effects are off");
    }
    if power.SystemStatusFlag != 0 {
        return Some("the machine reports battery power");
    }
    None
}

#[cfg(not(windows))]
pub fn follow(_show: bool, _light: bool, _floating: bool) {}

#[cfg(test)]
mod tests {
    use super::Backdrop;

    #[test]
    fn a_saved_material_comes_back_and_nonsense_means_none() {
        let dir = std::env::temp_dir().join(format!("ytm-backdrop-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for b in Backdrop::ALL {
            super::save(&dir, b).unwrap();
            assert_eq!(super::load(&dir), b);
        }
        std::fs::write(dir.join("backdrop"), "sparkles").unwrap();
        assert_eq!(super::load(&dir), Backdrop::None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn software_rasterizers_are_detected() {
        assert!(super::software_renderer("llvmpipe (LLVM 23.1.7, 128 bits)"));
        assert!(super::software_renderer("Microsoft Basic Render Driver"));
        assert!(super::software_renderer("SwiftShader Device"));
        assert!(!super::software_renderer("NVIDIA GeForce RTX 4090/PCIe/SSE2"));
        assert!(!super::software_renderer("Intel(R) UHD Graphics"));
    }

    #[test]
    fn windows_composition_can_use_a_gpu_while_opengl_uses_the_cpu() {
        assert!(super::glass_gpu_available(Some(true), Some("llvmpipe (LLVM 23.1.7, 128 bits)")));
        assert!(!super::glass_gpu_available(Some(false), Some("D3D12 (Microsoft Basic Render Driver)")));
        assert!(!super::glass_gpu_available(None, Some("llvmpipe (LLVM 23.1.7, 128 bits)")));
        assert!(super::glass_gpu_available(None, Some("Intel(R) UHD Graphics")));
        assert!(super::glass_gpu_available(None, None));
    }
}
