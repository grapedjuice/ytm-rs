//! Native LG webOS TV runner: dynamically loads the TV's pre-installed SDL2 and
//! OpenGL ES libraries (`libSDL2-2.0.so.0`) and drives `ui::App` via `egui_glow`.
//!
//! No SDL2 development headers or sysroot are required at compile time; symbols are
//! resolved at runtime through `libc::dlopen` / `libc::dlsym`.

use std::collections::HashMap;
use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicPtr, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use crossbeam_channel::unbounded;
use eframe::{Storage, egui_glow};
use eframe::glow::{self, HasContext};

use crate::media::SeekDirection;
use crate::{audio, backend, images, media, shader, theme, ui};

// ------------------------------------------------------------------ SDL2 C ABI

const SDL_INIT_AUDIO: u32 = 0x0000_0010;
const SDL_INIT_VIDEO: u32 = 0x0000_0020;

const AUDIO_S16LSB: u16 = 0x8010;
const AUDIO_F32LSB: u16 = 0x8120;

const SDL_WINDOWPOS_UNDEFINED: c_int = 0x1FFF_0000;
const SDL_WINDOW_FULLSCREEN: u32 = 0x0000_0001;
const SDL_WINDOW_OPENGL: u32 = 0x0000_0002;
const SDL_WINDOW_SHOWN: u32 = 0x0000_0004;
const SDL_WINDOW_RESIZABLE: u32 = 0x0000_0020;
#[cfg(not(target_os = "linux"))]
const SDL_WINDOW_ALLOW_HIGHDPI: u32 = 0x0000_2000;

const SDL_GL_RED_SIZE: c_int = 0;
const SDL_GL_GREEN_SIZE: c_int = 1;
const SDL_GL_BLUE_SIZE: c_int = 2;
#[cfg(not(target_os = "linux"))]
const SDL_GL_ALPHA_SIZE: c_int = 3;
const SDL_GL_DOUBLEBUFFER: c_int = 5;
const SDL_GL_CONTEXT_MAJOR_VERSION: c_int = 17;
const SDL_GL_CONTEXT_MINOR_VERSION: c_int = 18;
#[cfg(not(target_os = "linux"))]
const SDL_GL_CONTEXT_FLAGS: c_int = 20;
const SDL_GL_CONTEXT_PROFILE_MASK: c_int = 21;
#[cfg(not(target_os = "linux"))]
const SDL_GL_CONTEXT_PROFILE_CORE: c_int = 0x0001;
const SDL_GL_CONTEXT_PROFILE_ES: c_int = 0x0004;
#[cfg(not(target_os = "linux"))]
const SDL_GL_CONTEXT_FORWARD_COMPATIBLE_FLAG: c_int = 0x0002;

const SDL_QUIT: u32 = 0x0100;
const SDL_WINDOWEVENT: u32 = 0x0200;
const SDL_KEYDOWN: u32 = 0x0300;
const SDL_KEYUP: u32 = 0x0301;
const SDL_TEXTEDITING: u32 = 0x0302;
const SDL_TEXTINPUT: u32 = 0x0303;
const SDL_MOUSEMOTION: u32 = 0x0400;
const SDL_MOUSEBUTTONDOWN: u32 = 0x0401;
const SDL_MOUSEBUTTONUP: u32 = 0x0402;
const SDL_MOUSEWHEEL: u32 = 0x0403;

const SDL_WINDOWEVENT_SHOWN: u8 = 1;
const SDL_WINDOWEVENT_HIDDEN: u8 = 2;
const SDL_WINDOWEVENT_EXPOSED: u8 = 3;
const SDL_WINDOWEVENT_SIZE_CHANGED: u8 = 6;
const SDL_WINDOWEVENT_MINIMIZED: u8 = 7;
const SDL_WINDOWEVENT_FOCUS_GAINED: u8 = 12;
const SDL_WINDOWEVENT_FOCUS_LOST: u8 = 13;
const SDL_WINDOWEVENT_CLOSE: u8 = 14;

const SDL_BUTTON_LEFT: u8 = 1;
const SDL_BUTTON_MIDDLE: u8 = 2;
const SDL_BUTTON_RIGHT: u8 = 3;
const SDL_BUTTON_X1: u8 = 4;
const SDL_BUTTON_X2: u8 = 5;

const SDL_MOUSEWHEEL_FLIPPED: u32 = 1;

// Keycodes (SDLK_* and LG webOS TV remote keycodes).
const SDLK_BACKSPACE: i32 = 8;
const SDLK_TAB: i32 = 9;
const SDLK_RETURN: i32 = 13;
const SDLK_ESCAPE: i32 = 27;
const SDLK_SPACE: i32 = 32;
const SDLK_DELETE: i32 = 127;

const SDLK_SCANCODE_MASK: i32 = 1 << 30;
const SDLK_PAUSE: i32 = 72 | SDLK_SCANCODE_MASK;
const SDLK_HOME: i32 = 74 | SDLK_SCANCODE_MASK;
const SDLK_PAGEUP: i32 = 75 | SDLK_SCANCODE_MASK;
const SDLK_END: i32 = 77 | SDLK_SCANCODE_MASK;
const SDLK_PAGEDOWN: i32 = 78 | SDLK_SCANCODE_MASK;
const SDLK_RIGHT: i32 = 79 | SDLK_SCANCODE_MASK;
const SDLK_LEFT: i32 = 80 | SDLK_SCANCODE_MASK;
const SDLK_DOWN: i32 = 81 | SDLK_SCANCODE_MASK;
const SDLK_UP: i32 = 82 | SDLK_SCANCODE_MASK;
const SDLK_KP_ENTER: i32 = 88 | SDLK_SCANCODE_MASK;
const SDLK_KP_1: i32 = 89 | SDLK_SCANCODE_MASK;
const SDLK_KP_2: i32 = 90 | SDLK_SCANCODE_MASK;
const SDLK_KP_3: i32 = 91 | SDLK_SCANCODE_MASK;
const SDLK_KP_4: i32 = 92 | SDLK_SCANCODE_MASK;
const SDLK_KP_5: i32 = 93 | SDLK_SCANCODE_MASK;
const SDLK_KP_6: i32 = 94 | SDLK_SCANCODE_MASK;
const SDLK_KP_7: i32 = 95 | SDLK_SCANCODE_MASK;
const SDLK_KP_8: i32 = 96 | SDLK_SCANCODE_MASK;
const SDLK_KP_9: i32 = 97 | SDLK_SCANCODE_MASK;
const SDLK_KP_0: i32 = 98 | SDLK_SCANCODE_MASK;
const SDLK_AUDIONEXT: i32 = 258 | SDLK_SCANCODE_MASK;
const SDLK_AUDIOPREV: i32 = 259 | SDLK_SCANCODE_MASK;
const SDLK_AUDIOSTOP: i32 = 260 | SDLK_SCANCODE_MASK;
const SDLK_AUDIOPLAY: i32 = 261 | SDLK_SCANCODE_MASK;
const SDLK_AC_BACK: i32 = 270 | SDLK_SCANCODE_MASK;
const SDLK_AUDIOREWIND: i32 = 285 | SDLK_SCANCODE_MASK;
const SDLK_AUDIOFASTFORWARD: i32 = 286 | SDLK_SCANCODE_MASK;

// LG webOS TV remote keycodes delivered by webOS SDL2.
const WEBOS_KEY_PAUSE: i32 = 19;
const WEBOS_KEY_REWIND: i32 = 412;
const WEBOS_KEY_STOP: i32 = 413;
const WEBOS_KEY_PLAY: i32 = 415;
const WEBOS_KEY_FASTFORWARD: i32 = 417;
const WEBOS_KEY_NEXT: i32 = 427;
const WEBOS_KEY_PREV: i32 = 428;
const WEBOS_KEY_BACK: i32 = 461;

const KMOD_SHIFT: u16 = 0x0001 | 0x0002;
const KMOD_CTRL: u16 = 0x0040 | 0x0080;
const KMOD_ALT: u16 = 0x0100 | 0x0200;
const KMOD_GUI: u16 = 0x0400 | 0x0800;

#[repr(C)]
#[derive(Clone, Copy)]
struct CommonEvent {
    kind: u32,
    timestamp: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct WindowEvent {
    kind: u32,
    timestamp: u32,
    window_id: u32,
    event: u8,
    _pad: [u8; 3],
    data1: i32,
    data2: i32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Keysym {
    scancode: i32,
    sym: i32,
    mod_: u16,
    _unused: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct KeyboardEvent {
    kind: u32,
    timestamp: u32,
    window_id: u32,
    state: u8,
    repeat: u8,
    _pad: [u8; 2],
    keysym: Keysym,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct TextInputEvent {
    kind: u32,
    timestamp: u32,
    window_id: u32,
    text: [u8; 32],
}

#[repr(C)]
#[derive(Clone, Copy)]
struct TextEditingEvent {
    kind: u32,
    timestamp: u32,
    window_id: u32,
    text: [u8; 32],
    start: i32,
    length: i32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct SdlRect {
    x: c_int,
    y: c_int,
    w: c_int,
    h: c_int,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct MouseMotionEvent {
    kind: u32,
    timestamp: u32,
    window_id: u32,
    which: u32,
    state: u32,
    x: i32,
    y: i32,
    xrel: i32,
    yrel: i32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct MouseButtonEvent {
    kind: u32,
    timestamp: u32,
    window_id: u32,
    which: u32,
    button: u8,
    state: u8,
    clicks: u8,
    _pad: u8,
    x: i32,
    y: i32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct MouseWheelEvent {
    kind: u32,
    timestamp: u32,
    window_id: u32,
    which: u32,
    x: i32,
    y: i32,
    direction: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct UserEvent {
    kind: u32,
    timestamp: u32,
    window_id: u32,
    code: i32,
    data1: *mut c_void,
    data2: *mut c_void,
}

#[repr(C)]
union SdlEvent {
    kind: u32,
    common: CommonEvent,
    window: WindowEvent,
    key: KeyboardEvent,
    text: TextInputEvent,
    edit: TextEditingEvent,
    motion: MouseMotionEvent,
    button: MouseButtonEvent,
    wheel: MouseWheelEvent,
    user: UserEvent,
    _pad: [u8; 64],
}

impl Default for SdlEvent {
    fn default() -> Self {
        Self { _pad: [0; 64] }
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
struct SdlAudioSpec {
    freq: c_int,
    format: u16,
    channels: u8,
    silence: u8,
    samples: u16,
    padding: u16,
    size: u32,
    callback: Option<unsafe extern "C" fn(*mut c_void, *mut u8, c_int)>,
    userdata: *mut c_void,
}

impl Default for SdlAudioSpec {
    fn default() -> Self {
        Self {
            freq: 0,
            format: 0,
            channels: 0,
            silence: 0,
            samples: 0,
            padding: 0,
            size: 0,
            callback: None,
            userdata: std::ptr::null_mut(),
        }
    }
}

struct SdlApi {
    _lib: *mut c_void,
    init: unsafe extern "C" fn(u32) -> c_int,
    was_init: Option<unsafe extern "C" fn(u32) -> u32>,
    init_subsystem: Option<unsafe extern "C" fn(u32) -> c_int>,
    get_current_audio_driver: Option<unsafe extern "C" fn() -> *const c_char>,
    quit: unsafe extern "C" fn(),
    get_error: unsafe extern "C" fn() -> *const c_char,
    gl_set_attribute: unsafe extern "C" fn(c_int, c_int) -> c_int,
    gl_get_proc_address: unsafe extern "C" fn(*const c_char) -> *mut c_void,
    gl_create_context: unsafe extern "C" fn(*mut c_void) -> *mut c_void,
    gl_delete_context: unsafe extern "C" fn(*mut c_void),
    gl_make_current: unsafe extern "C" fn(*mut c_void, *mut c_void) -> c_int,
    gl_swap_window: unsafe extern "C" fn(*mut c_void),
    gl_set_swap_interval: Option<unsafe extern "C" fn(c_int) -> c_int>,
    create_window: unsafe extern "C" fn(*const c_char, c_int, c_int, c_int, c_int, u32) -> *mut c_void,
    destroy_window: unsafe extern "C" fn(*mut c_void),
    get_window_size: unsafe extern "C" fn(*mut c_void, *mut c_int, *mut c_int),
    gl_get_drawable_size: Option<unsafe extern "C" fn(*mut c_void, *mut c_int, *mut c_int)>,
    start_text_input: Option<unsafe extern "C" fn()>,
    stop_text_input: Option<unsafe extern "C" fn()>,
    set_text_input_rect: Option<unsafe extern "C" fn(*const SdlRect)>,
    is_screen_keyboard_shown: Option<unsafe extern "C" fn(*mut c_void) -> c_int>,
    wait_event_timeout: Option<unsafe extern "C" fn(*mut SdlEvent, c_int) -> c_int>,
    poll_event: unsafe extern "C" fn(*mut SdlEvent) -> c_int,
    register_events: Option<unsafe extern "C" fn(c_int) -> u32>,
    push_event: Option<unsafe extern "C" fn(*mut SdlEvent) -> c_int>,
    open_audio_device: Option<unsafe extern "C" fn(*const c_char, c_int, *const SdlAudioSpec, *mut SdlAudioSpec, c_int) -> u32>,
    open_audio: Option<unsafe extern "C" fn(*mut SdlAudioSpec, *mut SdlAudioSpec) -> c_int>,
    pause_audio_device: Option<unsafe extern "C" fn(u32, c_int)>,
    pause_audio: Option<unsafe extern "C" fn(c_int)>,
    close_audio_device: Option<unsafe extern "C" fn(u32)>,
    close_audio: Option<unsafe extern "C" fn()>,
}

// SAFETY: SDL2 function pointers are process-wide and `SDL_PushEvent` is thread-safe.
unsafe impl Send for SdlApi {}
unsafe impl Sync for SdlApi {}

#[cfg(target_os = "linux")]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn getrandom(buf: *mut c_void, buflen: usize, flags: u32) -> isize {
    if buflen == 0 {
        return 0;
    }
    #[cfg(target_arch = "arm")]
    const SYS_GETRANDOM: libc::c_long = 384;
    #[cfg(target_arch = "aarch64")]
    const SYS_GETRANDOM: libc::c_long = 278;
    #[cfg(target_arch = "x86_64")]
    const SYS_GETRANDOM: libc::c_long = 318;
    #[cfg(target_arch = "x86")]
    const SYS_GETRANDOM: libc::c_long = 355;

    let r = unsafe { libc::syscall(SYS_GETRANDOM, buf, buflen, flags) };
    if r >= 0 {
        return r as isize;
    }
    let fd = unsafe { libc::open(c"/dev/urandom".as_ptr(), libc::O_RDONLY | libc::O_CLOEXEC) };
    if fd < 0 {
        return -1;
    }
    let mut done = 0usize;
    while done < buflen {
        let n = unsafe { libc::read(fd, buf.cast::<u8>().add(done).cast(), buflen - done) };
        if n > 0 {
            done += n as usize;
        } else if n < 0 && unsafe { *libc::__errno_location() } == libc::EINTR {
            continue;
        } else {
            let err = unsafe { *libc::__errno_location() };
            unsafe {
                libc::close(fd);
                *libc::__errno_location() = err;
            }
            return -1;
        }
    }
    unsafe { libc::close(fd) };
    done as isize
}

static SDL: OnceLock<Arc<SdlApi>> = OnceLock::new();
static SDL_AUDIO_READY: AtomicBool = AtomicBool::new(false);

unsafe fn try_sym<T>(lib: *mut c_void, name: &CStr) -> Option<T> {
    // SAFETY: `lib` is a valid `dlopen` handle and `name` is NUL-terminated.
    let ptr = unsafe { libc::dlsym(lib, name.as_ptr()) };
    if ptr.is_null() {
        return None;
    }
    // SAFETY: `T` is a function pointer matching SDL2's C ABI.
    Some(unsafe { std::mem::transmute_copy(&ptr) })
}

unsafe fn load_sym<T>(lib: *mut c_void, name: &CStr) -> Result<T, String> {
    unsafe { try_sym(lib, name) }.ok_or_else(|| format!("missing SDL2 symbol {}", name.to_string_lossy()))
}

impl SdlApi {
    fn get() -> Result<Arc<Self>, String> {
        if let Some(sdl) = SDL.get() {
            return Ok(sdl.clone());
        }
        let sdl = Self::load()?;
        Ok(SDL.get_or_init(|| sdl).clone())
    }

    fn load() -> Result<Arc<Self>, String> {
        let candidates = [
            c"libSDL2-2.0.so.0",
            c"libSDL2.so",
            c"/usr/lib/libSDL2-2.0.so.0",
            c"/usr/lib/libSDL2.so",
            c"/opt/homebrew/lib/libSDL2-2.0.0.dylib",
            c"/opt/homebrew/lib/libSDL2.dylib",
            c"/usr/local/lib/libSDL2-2.0.0.dylib",
            c"/usr/local/lib/libSDL2.dylib",
            c"libSDL2-2.0.0.dylib",
            c"libSDL2.dylib",
        ];
        let mut lib = std::ptr::null_mut();
        let mut errors = Vec::new();
        for name in candidates {
            // SAFETY: `name` is a static NUL-terminated string.
            let handle = unsafe { libc::dlopen(name.as_ptr(), libc::RTLD_LAZY | libc::RTLD_GLOBAL) };
            if !handle.is_null() {
                lib = handle;
                break;
            }
            let err = unsafe { libc::dlerror() };
            let msg = if err.is_null() {
                name.to_string_lossy().into_owned()
            } else {
                unsafe { CStr::from_ptr(err) }.to_string_lossy().into_owned()
            };
            errors.push(msg);
        }
        if lib.is_null() {
            return Err(format!("could not load SDL2 ({})", errors.join("; ")));
        }
        unsafe {
            Ok(Arc::new(Self {
                _lib: lib,
                init: load_sym(lib, c"SDL_Init")?,
                was_init: try_sym(lib, c"SDL_WasInit"),
                init_subsystem: try_sym(lib, c"SDL_InitSubSystem"),
                get_current_audio_driver: try_sym(lib, c"SDL_GetCurrentAudioDriver"),
                quit: load_sym(lib, c"SDL_Quit")?,
                get_error: load_sym(lib, c"SDL_GetError")?,
                gl_set_attribute: load_sym(lib, c"SDL_GL_SetAttribute")?,
                gl_get_proc_address: load_sym(lib, c"SDL_GL_GetProcAddress")?,
                gl_create_context: load_sym(lib, c"SDL_GL_CreateContext")?,
                gl_delete_context: load_sym(lib, c"SDL_GL_DeleteContext")?,
                gl_make_current: load_sym(lib, c"SDL_GL_MakeCurrent")?,
                gl_swap_window: load_sym(lib, c"SDL_GL_SwapWindow")?,
                gl_set_swap_interval: try_sym(lib, c"SDL_GL_SetSwapInterval"),
                create_window: load_sym(lib, c"SDL_CreateWindow")?,
                destroy_window: load_sym(lib, c"SDL_DestroyWindow")?,
                get_window_size: load_sym(lib, c"SDL_GetWindowSize")?,
                gl_get_drawable_size: try_sym(lib, c"SDL_GL_GetDrawableSize"),
                start_text_input: try_sym(lib, c"SDL_StartTextInput"),
                stop_text_input: try_sym(lib, c"SDL_StopTextInput"),
                set_text_input_rect: try_sym(lib, c"SDL_SetTextInputRect"),
                is_screen_keyboard_shown: try_sym(lib, c"SDL_IsScreenKeyboardShown"),
                wait_event_timeout: try_sym(lib, c"SDL_WaitEventTimeout"),
                poll_event: load_sym(lib, c"SDL_PollEvent")?,
                register_events: try_sym(lib, c"SDL_RegisterEvents"),
                push_event: try_sym(lib, c"SDL_PushEvent"),
                open_audio_device: try_sym(lib, c"SDL_OpenAudioDevice"),
                open_audio: try_sym(lib, c"SDL_OpenAudio"),
                pause_audio_device: try_sym(lib, c"SDL_PauseAudioDevice"),
                pause_audio: try_sym(lib, c"SDL_PauseAudio"),
                close_audio_device: try_sym(lib, c"SDL_CloseAudioDevice"),
                close_audio: try_sym(lib, c"SDL_CloseAudio"),
            }))
        }
    }

    fn err(&self) -> String {
        let p = unsafe { (self.get_error)() };
        if p.is_null() {
            "unknown SDL2 error".to_owned()
        } else {
            unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned()
        }
    }
}

// ------------------------------------------------------------------ SDL2 Audio

struct AudioState {
    source: Box<dyn Iterator<Item = f32> + Send>,
    format: u16,
}

unsafe extern "C" fn sdl_audio_callback(userdata: *mut c_void, stream: *mut u8, len: c_int) {
    if userdata.is_null() || stream.is_null() || len <= 0 {
        return;
    }
    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        // SAFETY: `userdata` points to a live boxed `AudioState` while the device is open,
        // and `stream` points to `len` writable bytes owned by SDL2 for this callback.
        let state = unsafe { &mut *userdata.cast::<AudioState>() };
        let buf = unsafe { std::slice::from_raw_parts_mut(stream, len as usize) };
        match state.format {
            AUDIO_F32LSB => {
                for slot in buf.as_chunks_mut::<4>().0 {
                    let s = state.source.next().unwrap_or(0.0);
                    slot.copy_from_slice(&s.to_le_bytes());
                }
            }
            _ => {
                for slot in buf.as_chunks_mut::<2>().0 {
                    let s = state.source.next().unwrap_or(0.0).clamp(-1.0, 1.0);
                    let pcm = (s * 32767.0).round() as i16;
                    slot.copy_from_slice(&pcm.to_le_bytes());
                }
            }
        }
    }));
}

pub struct SdlAudioSink {
    sdl: Arc<SdlApi>,
    device_id: Option<u32>,
    userdata: *mut AudioState,
}

// SAFETY: `AudioState` owns a `Send` iterator; closing the SDL2 device in `Drop` joins its
// audio thread before freeing `userdata`.
unsafe impl Send for SdlAudioSink {}

impl Drop for SdlAudioSink {
    fn drop(&mut self) {
        if let Some(id) = self.device_id {
            if let Some(pause) = self.sdl.pause_audio_device {
                unsafe { pause(id, 1) };
            }
            if let Some(close) = self.sdl.close_audio_device {
                unsafe { close(id) };
            }
        } else {
            if let Some(pause) = self.sdl.pause_audio {
                unsafe { pause(1) };
            }
            if let Some(close) = self.sdl.close_audio {
                unsafe { close() };
            }
        }
        if !self.userdata.is_null() {
            // SAFETY: The audio device is closed above so the callback can no longer run.
            unsafe { drop(Box::from_raw(self.userdata)) };
        }
    }
}

fn configure_pulseaudio_env() {
    #[cfg(target_os = "linux")]
    {
        let pulse_sock = std::path::Path::new("/var/run/pulse/native");
        if pulse_sock.exists() {
            if std::env::var_os("PULSE_SERVER").is_none() {
                // SAFETY: called on the main thread before SDL/PulseAudio initialization.
                unsafe { std::env::set_var("PULSE_SERVER", "/var/run/pulse/native") };
            }
            let override_driver = match std::env::var("SDL_AUDIODRIVER") {
                Ok(v) => v.is_empty() || v == "webos" || v == "webosaudio",
                Err(_) => true,
            };
            if override_driver {
                // SAFETY: `webosaudio` crashes inside webOS jails without `/dev/rtkaudio`;
                // SDL2's `pulseaudio` driver routes cleanly through `/var/run/pulse/native`.
                unsafe { std::env::set_var("SDL_AUDIODRIVER", "pulseaudio") };
            }
        }
    }
}

pub fn has_audio() -> bool {
    SDL_AUDIO_READY.load(Ordering::Acquire)
        && SDL.get().is_some_and(|s| s.open_audio_device.is_some() || s.open_audio.is_some())
}

pub fn open_audio(source: Box<dyn Iterator<Item = f32> + Send>) -> Option<(SdlAudioSink, u32, u16)> {
    configure_pulseaudio_env();
    let sdl = SDL.get().cloned()?;
    if !SDL_AUDIO_READY.load(Ordering::Acquire) {
        let already = sdl
            .was_init
            .is_some_and(|was_init| unsafe { was_init(SDL_INIT_AUDIO) & SDL_INIT_AUDIO != 0 });
        if already {
            SDL_AUDIO_READY.store(true, Ordering::Release);
        } else {
            let init_sub = sdl.init_subsystem?;
            if unsafe { init_sub(SDL_INIT_AUDIO) } == 0 {
                SDL_AUDIO_READY.store(true, Ordering::Release);
            } else {
                log::warn!("audio: SDL_InitSubSystem(AUDIO) failed: {}", sdl.err());
                return None;
            }
        }
    }
    let active_driver = sdl
        .get_current_audio_driver
        .and_then(|f| {
            let p = unsafe { f() };
            (!p.is_null()).then(|| unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned())
        })
        .unwrap_or_else(|| "unknown".to_owned());
    let pulse_env = std::env::var("PULSE_SERVER").unwrap_or_else(|_| "<unset>".to_owned());
    let drv_env = std::env::var("SDL_AUDIODRIVER").unwrap_or_else(|_| "<unset>".to_owned());
    log::info!(
        "audio: opening SDL2 device (driver={active_driver}, SDL_AUDIODRIVER={drv_env}, PULSE_SERVER={pulse_env})"
    );
    let formats: &[u16] = if cfg!(target_os = "linux") {
        &[AUDIO_S16LSB, AUDIO_F32LSB]
    } else {
        &[AUDIO_F32LSB, AUDIO_S16LSB]
    };
    let userdata = Box::into_raw(Box::new(AudioState { source, format: formats[0] }));
    for &fmt in formats {
        // SAFETY: `userdata` has not been handed to SDL yet or previous open failed.
        unsafe { (*userdata).format = fmt };
        let mut desired = SdlAudioSpec {
            freq: 48_000,
            format: fmt,
            channels: 2,
            samples: 1024,
            callback: Some(sdl_audio_callback),
            userdata: userdata.cast(),
            ..Default::default()
        };
        let mut obtained = SdlAudioSpec::default();
        if let Some(open) = sdl.open_audio_device {
            let dev = unsafe { open(std::ptr::null(), 0, &desired, &mut obtained, 0) };
            if dev > 0 {
                let actual_fmt = if obtained.format != 0 { obtained.format } else { fmt };
                unsafe { (*userdata).format = actual_fmt };
                if let Some(pause) = sdl.pause_audio_device {
                    unsafe { pause(dev, 0) };
                }
                let rate = if obtained.freq > 0 { obtained.freq as u32 } else { 48_000 };
                let ch = if obtained.channels > 0 { obtained.channels as u16 } else { 2 };
                log::info!("audio: opened SDL2 audio device ({rate} Hz, {ch} ch, fmt=0x{actual_fmt:x})");
                return Some((SdlAudioSink { sdl, device_id: Some(dev), userdata }, rate, ch));
            }
        } else if let Some(open) = sdl.open_audio
            && unsafe { open(&mut desired, &mut obtained) } == 0
        {
            let actual_fmt = if obtained.format != 0 { obtained.format } else { fmt };
            unsafe { (*userdata).format = actual_fmt };
            if let Some(pause) = sdl.pause_audio {
                unsafe { pause(0) };
            }
            let rate = if obtained.freq > 0 { obtained.freq as u32 } else { 48_000 };
            let ch = if obtained.channels > 0 { obtained.channels as u16 } else { 2 };
            log::info!("audio: opened legacy SDL2 audio ({rate} Hz, {ch} ch, fmt=0x{actual_fmt:x})");
            return Some((SdlAudioSink { sdl, device_id: None, userdata }, rate, ch));
        }
    }
    log::warn!("audio: SDL2 audio open failed: {}", sdl.err());
    // SAFETY: Neither SDL audio open path kept `userdata`.
    unsafe { drop(Box::from_raw(userdata)) };
    None
}

// ------------------------------------------------------------------ GL Loader

struct GlProcLoader {
    sdl: Arc<SdlApi>,
    egl_get_proc: Option<unsafe extern "C" fn(*const c_char) -> *mut c_void>,
    gles_lib: *mut c_void,
}

impl GlProcLoader {
    fn new(sdl: Arc<SdlApi>) -> Self {
        let mut egl_get_proc = None;
        for name in [c"libEGL.so.1", c"libEGL.so"] {
            let h = unsafe { libc::dlopen(name.as_ptr(), libc::RTLD_LAZY | libc::RTLD_GLOBAL) };
            if !h.is_null() {
                egl_get_proc = unsafe { try_sym(h, c"eglGetProcAddress") };
                if egl_get_proc.is_some() {
                    break;
                }
            }
        }
        let mut gles_lib = std::ptr::null_mut();
        for name in [c"libGLESv2.so.2", c"libGLESv2.so"] {
            let h = unsafe { libc::dlopen(name.as_ptr(), libc::RTLD_LAZY | libc::RTLD_GLOBAL) };
            if !h.is_null() {
                gles_lib = h;
                break;
            }
        }
        Self { sdl, egl_get_proc, gles_lib }
    }

    fn resolve(&self, name: &CStr) -> *const c_void {
        let mut ptr = unsafe { (self.sdl.gl_get_proc_address)(name.as_ptr()) };
        if ptr.is_null()
            && let Some(egl) = self.egl_get_proc
        {
            ptr = unsafe { egl(name.as_ptr()) };
        }
        if ptr.is_null() && !self.gles_lib.is_null() {
            ptr = unsafe { libc::dlsym(self.gles_lib, name.as_ptr()) };
        }
        if ptr.is_null() {
            ptr = unsafe { libc::dlsym(libc::RTLD_DEFAULT, name.as_ptr()) };
        }
        ptr as *const c_void
    }
}

static REAL_GL_GET_STRING: AtomicPtr<c_void> = AtomicPtr::new(std::ptr::null_mut());

unsafe extern "C" fn es2_gl_get_string(name: u32) -> *const u8 {
    const GL_VERSION: u32 = 0x1F02;
    const GL_EXTENSIONS: u32 = 0x1F03;
    const GL_SHADING_LANGUAGE_VERSION: u32 = 0x8B8C;
    match name {
        GL_VERSION => c"OpenGL ES 2.0".as_ptr().cast(),
        GL_SHADING_LANGUAGE_VERSION => c"OpenGL ES GLSL ES 1.00".as_ptr().cast(),
        GL_EXTENSIONS => c"".as_ptr().cast(),
        _ => {
            let ptr = REAL_GL_GET_STRING.load(Ordering::Acquire);
            if ptr.is_null() {
                return c"".as_ptr().cast();
            }
            // SAFETY: `ptr` was resolved from `"glGetString"` in the active GL driver.
            let real: unsafe extern "C" fn(u32) -> *const u8 = unsafe { std::mem::transmute(ptr) };
            let out = unsafe { real(name) };
            if out.is_null() { c"".as_ptr().cast() } else { out }
        }
    }
}

// ------------------------------------------------------------------ Storage

struct FileStorage {
    path: PathBuf,
    kv: HashMap<String, String>,
    dirty: bool,
}

impl FileStorage {
    fn load(path: PathBuf) -> Self {
        let kv = std::fs::read_to_string(&path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
        Self { path, kv, dirty: false }
    }
}

impl eframe::Storage for FileStorage {
    fn get_string(&self, key: &str) -> Option<String> {
        self.kv.get(key).cloned()
    }

    fn set_string(&mut self, key: &str, value: String) {
        if self.kv.get(key) != Some(&value) {
            self.kv.insert(key.to_owned(), value);
            self.dirty = true;
        }
    }

    fn remove_string(&mut self, key: &str) {
        if self.kv.remove(key).is_some() {
            self.dirty = true;
        }
    }

    fn flush(&mut self) {
        if !self.dirty {
            return;
        }
        self.dirty = false;
        if let Some(parent) = self.path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_string_pretty(&self.kv) {
            let tmp = self.path.with_extension("ron.tmp");
            if std::fs::write(&tmp, json).is_ok() {
                let _ = std::fs::rename(&tmp, &self.path);
            }
        }
    }
}

// ------------------------------------------------------------------ Runner

pub fn run(data_dir: PathBuf) -> eframe::Result {
    configure_pulseaudio_env();
    let sdl = SdlApi::get().map_err(|e| eframe::Error::AppCreation(e.into()))?;
    if unsafe { (sdl.init)(SDL_INIT_VIDEO | SDL_INIT_AUDIO) } == 0 {
        SDL_AUDIO_READY.store(true, Ordering::Release);
        let drv = sdl
            .get_current_audio_driver
            .and_then(|f| {
                let p = unsafe { f() };
                (!p.is_null()).then(|| unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned())
            })
            .unwrap_or_else(|| "unknown".to_owned());
        log::info!(
            "webos: SDL_Init audio driver={drv} PULSE_SERVER={}",
            std::env::var("PULSE_SERVER").unwrap_or_else(|_| "<unset>".to_owned())
        );
    } else {
        log::warn!("SDL_Init with audio failed ({}), retrying video-only", sdl.err());
        SDL_AUDIO_READY.store(false, Ordering::Release);
        if unsafe { (sdl.init)(SDL_INIT_VIDEO) } != 0 {
            return Err(eframe::Error::AppCreation(format!("SDL_Init failed: {}", sdl.err()).into()));
        }
    }

    let windowed = std::env::var_os("YTM_WINDOWED").is_some();
    let (init_w, init_h) = if windowed { (1280, 800) } else { (1920, 1080) };
    let title = CString::new("YT Music").expect("static title");

    #[cfg(target_os = "linux")]
    let (window, gl_ctx, es2_compat) = {
        unsafe {
            (sdl.gl_set_attribute)(SDL_GL_RED_SIZE, 8);
            (sdl.gl_set_attribute)(SDL_GL_GREEN_SIZE, 8);
            (sdl.gl_set_attribute)(SDL_GL_BLUE_SIZE, 8);
            (sdl.gl_set_attribute)(SDL_GL_DOUBLEBUFFER, 1);
            (sdl.gl_set_attribute)(SDL_GL_CONTEXT_PROFILE_MASK, SDL_GL_CONTEXT_PROFILE_ES);
            (sdl.gl_set_attribute)(SDL_GL_CONTEXT_MAJOR_VERSION, 2);
            (sdl.gl_set_attribute)(SDL_GL_CONTEXT_MINOR_VERSION, 0);
        }
        let flag_attempts: &[u32] = if windowed {
            &[
                SDL_WINDOW_OPENGL | SDL_WINDOW_SHOWN | SDL_WINDOW_RESIZABLE,
                SDL_WINDOW_OPENGL | SDL_WINDOW_SHOWN,
                SDL_WINDOW_OPENGL,
            ]
        } else {
            &[
                SDL_WINDOW_OPENGL | SDL_WINDOW_FULLSCREEN | SDL_WINDOW_SHOWN,
                SDL_WINDOW_OPENGL | SDL_WINDOW_SHOWN,
                SDL_WINDOW_OPENGL,
            ]
        };
        let mut window = std::ptr::null_mut();
        for &f in flag_attempts {
            window = unsafe { (sdl.create_window)(title.as_ptr(), SDL_WINDOWPOS_UNDEFINED, SDL_WINDOWPOS_UNDEFINED, init_w, init_h, f) };
            if !window.is_null() {
                break;
            }
        }
        let mut gl_ctx = std::ptr::null_mut();
        let mut es2_compat = false;
        if !window.is_null() {
            // Try OpenGL ES 2.0 first, then ES 3.0 on the same window (never destroy
            // the Wayland surface on webOS SAM).
            gl_ctx = unsafe { (sdl.gl_create_context)(window) };
            if !gl_ctx.is_null() {
                es2_compat = true;
                log::info!("webos: initialized SDL2 OpenGL ES 2.0");
            } else {
                log::warn!("webos: OpenGL ES 2.0 context failed ({}), trying ES 3.0", sdl.err());
                unsafe {
                    (sdl.gl_set_attribute)(SDL_GL_CONTEXT_PROFILE_MASK, SDL_GL_CONTEXT_PROFILE_ES);
                    (sdl.gl_set_attribute)(SDL_GL_CONTEXT_MAJOR_VERSION, 3);
                    (sdl.gl_set_attribute)(SDL_GL_CONTEXT_MINOR_VERSION, 0);
                }
                gl_ctx = unsafe { (sdl.gl_create_context)(window) };
                if !gl_ctx.is_null() {
                    log::info!("webos: initialized SDL2 OpenGL ES 3.0");
                }
            }
        }
        (window, gl_ctx, es2_compat)
    };

    #[cfg(not(target_os = "linux"))]
    let (window, gl_ctx, es2_compat) = {
        let base_flags = SDL_WINDOW_OPENGL | SDL_WINDOW_SHOWN | SDL_WINDOW_ALLOW_HIGHDPI;
        let flags = if windowed { base_flags | SDL_WINDOW_RESIZABLE } else { base_flags | SDL_WINDOW_FULLSCREEN };
        let profiles = [
            (SDL_GL_CONTEXT_PROFILE_CORE, 3, 2, SDL_GL_CONTEXT_FORWARD_COMPATIBLE_FLAG, "OpenGL 3.2 Core"),
            (SDL_GL_CONTEXT_PROFILE_ES, 3, 0, 0, "OpenGL ES 3.0"),
            (SDL_GL_CONTEXT_PROFILE_ES, 2, 0, 0, "OpenGL ES 2.0"),
        ];
        let mut window = std::ptr::null_mut();
        let mut gl_ctx = std::ptr::null_mut();
        for (profile, major, minor, ctx_flags, label) in profiles {
            unsafe {
                (sdl.gl_set_attribute)(SDL_GL_RED_SIZE, 8);
                (sdl.gl_set_attribute)(SDL_GL_GREEN_SIZE, 8);
                (sdl.gl_set_attribute)(SDL_GL_BLUE_SIZE, 8);
                (sdl.gl_set_attribute)(SDL_GL_ALPHA_SIZE, 8);
                (sdl.gl_set_attribute)(SDL_GL_DOUBLEBUFFER, 1);
                (sdl.gl_set_attribute)(SDL_GL_CONTEXT_PROFILE_MASK, profile);
                (sdl.gl_set_attribute)(SDL_GL_CONTEXT_MAJOR_VERSION, major);
                (sdl.gl_set_attribute)(SDL_GL_CONTEXT_MINOR_VERSION, minor);
                (sdl.gl_set_attribute)(SDL_GL_CONTEXT_FLAGS, ctx_flags);
            }
            window = unsafe { (sdl.create_window)(title.as_ptr(), SDL_WINDOWPOS_UNDEFINED, SDL_WINDOWPOS_UNDEFINED, init_w, init_h, flags) };
            if !window.is_null() {
                gl_ctx = unsafe { (sdl.gl_create_context)(window) };
                if !gl_ctx.is_null() {
                    log::info!("webos: initialized SDL2 {label}");
                    break;
                }
                unsafe { (sdl.destroy_window)(window) };
                window = std::ptr::null_mut();
            }
        }
        (window, gl_ctx, false)
    };

    if window.is_null() || gl_ctx.is_null() {
        let err = sdl.err();
        if !window.is_null() {
            unsafe { (sdl.destroy_window)(window) };
        }
        unsafe { (sdl.quit)() };
        return Err(eframe::Error::AppCreation(format!("SDL2 GL window creation failed: {err}").into()));
    }

    unsafe {
        (sdl.gl_make_current)(window, gl_ctx);
        if let Some(f) = sdl.gl_set_swap_interval {
            f(1);
        }
        // Start with SDL text input disabled so the TV virtual keyboard stays closed until a text field focuses.
        if let Some(f) = sdl.stop_text_input {
            f();
        }
    }

    let wake_event_id = sdl.register_events.map_or(u32::MAX, |f| unsafe { f(1) });

    let loader = GlProcLoader::new(sdl.clone());
    let gl = Arc::new(unsafe {
        glow::Context::from_loader_function_cstr(|name| {
            if es2_compat && name == c"glGetString" {
                let real = loader.resolve(name);
                REAL_GL_GET_STRING.store(real as *mut c_void, Ordering::Release);
                return es2_gl_get_string as *const c_void;
            }
            loader.resolve(name)
        })
    });
    let version = unsafe { gl.get_parameter_string(glow::VERSION) };
    let renderer = unsafe { gl.get_parameter_string(glow::RENDERER) };
    log::info!("webos gl: {renderer} ({version})");

    let mut painter = egui_glow::Painter::new(gl.clone(), "", None, false)
        .map_err(|e| eframe::Error::AppCreation(e.into()))?;

    let ctx = egui::Context::default();
    let default_zoom = if windowed { 1.0 } else { 1.5 };
    let tv_scale = std::env::var("YTM_SCALE")
        .ok()
        .and_then(|v| v.parse::<f32>().ok())
        .filter(|v| v.is_finite() && *v > 0.5)
        .unwrap_or(default_zoom);
    ctx.set_zoom_factor(tv_scale);

    theme::install_style(&ctx);
    theme::install_fonts(&ctx, "inter", &[]);
    theme::warm_fonts(&ctx);

    let wake_ctx = ctx.clone();
    let wake_sdl = sdl.clone();
    let wake_pending = Arc::new(AtomicBool::new(false));
    let wake_flag = wake_pending.clone();
    let wake = move || {
        wake_ctx.request_repaint();
        if wake_event_id != u32::MAX
            && let Some(push) = wake_sdl.push_event
            && !wake_flag.swap(true, Ordering::Release)
        {
            let mut ev = SdlEvent {
                user: UserEvent {
                    kind: wake_event_id,
                    timestamp: 0,
                    window_id: 0,
                    code: 0,
                    data1: std::ptr::null_mut(),
                    data2: std::ptr::null_mut(),
                },
            };
            unsafe { push(&mut ev) };
        }
    };

    let mut storage = FileStorage::load(data_dir.join("app.ron"));
    let language = storage.get_string("language").filter(|l| !l.is_empty());
    crate::i18n::init(language.as_deref());

    let volume = storage.get_string("volume").and_then(|v| v.parse().ok()).unwrap_or(0.8f32);
    let log_setting = storage.get_string("log_volume");
    let log_volume = log_setting.as_deref().is_none_or(|v| v == "1");
    let volume = if log_setting.is_none() { volume.cbrt() } else { volume };
    let volume = if std::env::var_os("YTM_MUTE").is_some() { 0.0 } else { volume };
    let device = crate::destination::Destination::parse(&storage.get_string("output_device").unwrap_or_default());
    crate::destination::set_allowed(storage.get_string("local_network").is_some_and(|v| v == "1"));

    let (audio_tx, audio_rx) = unbounded();
    let audio = audio::spawn(volume, log_volume, device, audio_tx, wake.clone());

    let (resp_tx, resp_rx) = unbounded();
    let backend = backend::Backend::new(data_dir, resp_tx, audio.clone(), Arc::new(wake.clone()))
        .map_err(|e| eframe::Error::AppCreation(e.into()))?;

    egui_extras::install_image_loaders(&ctx);
    ctx.add_bytes_loader(Arc::new(images::HttpImages::new(backend.clone())));

    let (media_tx, media_rx) = unbounded();
    let media = media::Media::new(None, media_tx.clone(), media::Direct::new(audio.clone()), wake.clone());

    let use_shader = std::env::var_os("YTM_NO_SHADER").is_none();
    if use_shader {
        shader::install_glass(&gl);
    }
    let bg = if use_shader {
        shader::Background::new(&gl).map_err(|e| log::warn!("background shader unavailable: {e:#}")).ok()
    } else {
        None
    };

    let mut app = ui::App::new(
        backend,
        audio,
        ui::Channels { resp_rx, audio_rx, media_rx },
        media,
        bg,
        Some(&storage),
        language,
    );

    let start = Instant::now();
    let mut last_frame = start;
    let mut last_save = Instant::now();
    let mut pointer_scale = 1.0f32 / tv_scale;
    let mut next_wait = Duration::ZERO;
    let mut sdl_text_active = false;
    let mut tv_kb = TvKeyboard::default();
    let mut input = SdlInputState {
        running: true,
        focused: true,
        modifiers: egui::Modifiers::NONE,
        events: Vec::new(),
        ime_preedit_active: false,
        native_ime_seen: false,
        clicked_this_frame: false,
    };

    while input.running {
        input.clicked_this_frame = false;
        let mut ev = SdlEvent::default();
        if !next_wait.is_zero() {
            let timeout_ms = next_wait.min(Duration::from_secs(1)).as_millis().min(1000) as c_int;
            if let Some(wait) = sdl.wait_event_timeout {
                if unsafe { wait(&mut ev, timeout_ms) } == 1 {
                    handle_sdl_event(&ev, wake_event_id, &ctx, pointer_scale, &mut input, &mut app, &media_tx, &wake_pending);
                }
            } else if unsafe { (sdl.poll_event)(&mut ev) } == 1 {
                handle_sdl_event(&ev, wake_event_id, &ctx, pointer_scale, &mut input, &mut app, &media_tx, &wake_pending);
            } else {
                std::thread::sleep(Duration::from_millis((timeout_ms as u64).clamp(1, 16)));
            }
        }
        while unsafe { (sdl.poll_event)(&mut ev) } == 1 {
            handle_sdl_event(&ev, wake_event_id, &ctx, pointer_scale, &mut input, &mut app, &media_tx, &wake_pending);
        }
        wake_pending.store(false, Ordering::Release);
        if !input.running {
            break;
        }

        let (mut win_w, mut win_h) = (init_w, init_h);
        unsafe { (sdl.get_window_size)(window, &mut win_w, &mut win_h) };
        let (mut fb_w, mut fb_h) = (win_w, win_h);
        if let Some(f) = sdl.gl_get_drawable_size {
            unsafe { f(window, &mut fb_w, &mut fb_h) };
        }
        let native_scale = (fb_w.max(1) as f32 / win_w.max(1) as f32).max(1.0);
        let ppp = native_scale * ctx.zoom_factor();
        pointer_scale = native_scale / ppp;
        let screen_rect = egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(fb_w.max(1) as f32 / ppp, fb_h.max(1) as f32 / ppp),
        );

        let frame_start = Instant::now();
        let dt = frame_start.duration_since(last_frame).as_secs_f32().clamp(1.0 / 240.0, 0.1);
        last_frame = frame_start;
        input.events.extend(tv_kb.take_events());
        let mut raw = egui::RawInput {
            screen_rect: Some(screen_rect),
            max_texture_side: Some(painter.max_texture_side()),
            time: Some(start.elapsed().as_secs_f64()),
            predicted_dt: dt,
            events: std::mem::take(&mut input.events),
            focused: input.focused,
            ..Default::default()
        };
        if let Some(vp) = raw.viewports.get_mut(&egui::ViewportId::ROOT) {
            vp.native_pixels_per_point = Some(native_scale);
            vp.inner_rect = Some(screen_rect);
            vp.focused = Some(input.focused);
        }
        app.tick_raw_input(&ctx, &mut raw);

        let mut full_output = ctx.run_ui(raw, |ui| {
            let prev_surrender = ui.ctx().options(|o| o.input_options.surrender_focus_on);
            let keep_focus = tv_kb.visible_and_hovered(ui.ctx());
            if keep_focus {
                ui.ctx().options_mut(|o| {
                    o.input_options.surrender_focus_on = egui::SurrenderFocusOn::Never;
                });
            }
            app.tick_logic(ui.ctx(), false);
            app.tick_ui(ui);
            let vkb_shown = sdl.is_screen_keyboard_shown.is_some_and(|f| unsafe { f(window) != 0 });
            tv_kb.ui(ui.ctx(), input.native_ime_seen, vkb_shown, input.clicked_this_frame);
            if keep_focus {
                ui.ctx().options_mut(|o| {
                    o.input_options.surrender_focus_on = prev_surrender;
                });
            }
        });

        sync_sdl_ime(
            &sdl,
            window,
            &full_output,
            native_scale,
            input.clicked_this_frame,
            &mut sdl_text_active,
            &mut input.ime_preedit_active,
        );

        let root_out = full_output.viewport_output.get(&egui::ViewportId::ROOT);
        if root_out.is_some_and(|v| v.commands.contains(&egui::ViewportCommand::Close)) {
            input.running = false;
        }
        let raw_delay = root_out.map_or(Duration::from_millis(250), |v| v.repaint_delay);

        let clipped = ctx.tessellate(full_output.shapes, full_output.pixels_per_point);
        let size_px = [fb_w.max(1) as u32, fb_h.max(1) as u32];
        painter.clear(size_px, app.clear_rgba());
        painter.paint_and_update_textures(size_px, full_output.pixels_per_point, &clipped, &mut full_output.textures_delta);
        unsafe { (sdl.gl_swap_window)(window) };

        let elapsed = frame_start.elapsed();
        next_wait = if raw_delay <= Duration::from_millis(20) {
            Duration::ZERO
        } else {
            raw_delay.saturating_sub(elapsed)
        };

        if last_save.elapsed() >= Duration::from_secs(30) {
            app.tick_save(&mut storage);
            storage.flush();
            last_save = Instant::now();
        }
    }

    app.tick_save(&mut storage);
    storage.flush();
    app.tick_exit(Some(&gl));
    painter.destroy();
    unsafe {
        (sdl.gl_delete_context)(gl_ctx);
        (sdl.destroy_window)(window);
        (sdl.quit)();
    }
    Ok(())
}

struct SdlInputState {
    running: bool,
    focused: bool,
    modifiers: egui::Modifiers,
    events: Vec<egui::Event>,
    ime_preedit_active: bool,
    native_ime_seen: bool,
    clicked_this_frame: bool,
}

fn sync_sdl_ime(
    sdl: &SdlApi,
    window: *mut c_void,
    full_output: &egui::FullOutput,
    native_scale: f32,
    clicked_this_frame: bool,
    sdl_text_active: &mut bool,
    ime_preedit_active: &mut bool,
) {
    if let Some(ime) = full_output.platform_output.ime {
        let scale = full_output.pixels_per_point / native_scale.max(0.5);
        let rect = SdlRect {
            x: (ime.rect.min.x * scale).round() as c_int,
            y: (ime.rect.min.y * scale).round() as c_int,
            w: (ime.rect.width() * scale).ceil().max(1.0) as c_int,
            h: (ime.rect.height() * scale).ceil().max(1.0) as c_int,
        };
        if let Some(set_rect) = sdl.set_text_input_rect {
            unsafe { set_rect(&rect) };
        }
        let vkb_hidden = clicked_this_frame && sdl.is_screen_keyboard_shown.is_some_and(|f| unsafe { f(window) == 0 });
        if !*sdl_text_active || vkb_hidden {
            if vkb_hidden && let Some(stop) = sdl.stop_text_input {
                unsafe { stop() };
            }
            if let Some(start) = sdl.start_text_input {
                unsafe { start() };
            }
            *sdl_text_active = true;
        }
    } else if *sdl_text_active {
        if let Some(stop) = sdl.stop_text_input {
            unsafe { stop() };
        }
        *sdl_text_active = false;
        *ime_preedit_active = false;
    }
}

fn sdl_text_cstr(bytes: &[u8]) -> Option<String> {
    let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    std::str::from_utf8(&bytes[..end]).ok().map(str::to_owned)
}

#[allow(clippy::too_many_arguments)]
fn handle_sdl_event(
    ev: &SdlEvent,
    wake_event_id: u32,
    ctx: &egui::Context,
    pointer_scale: f32,
    state: &mut SdlInputState,
    app: &mut ui::App,
    media_tx: &crossbeam_channel::Sender<media::MediaControlEvent>,
    wake_pending: &AtomicBool,
) {
    let kind = unsafe { ev.kind };
    if kind == wake_event_id {
        wake_pending.store(false, Ordering::Release);
        return;
    }
    match kind {
        SDL_QUIT => state.running = false,
        SDL_WINDOWEVENT => {
            let w = unsafe { ev.window };
            match w.event {
                SDL_WINDOWEVENT_CLOSE => state.running = false,
                SDL_WINDOWEVENT_SHOWN | SDL_WINDOWEVENT_EXPOSED | SDL_WINDOWEVENT_FOCUS_GAINED => state.focused = true,
                // Keep egui viewport focused when webOS overlays (VKB, volume OSD) briefly steal Wayland focus.
                #[cfg(not(target_os = "linux"))]
                SDL_WINDOWEVENT_FOCUS_LOST => state.focused = false,
                SDL_WINDOWEVENT_HIDDEN | SDL_WINDOWEVENT_MINIMIZED => state.focused = false,
                SDL_WINDOWEVENT_SIZE_CHANGED => {}
                _ => {}
            }
        }
        SDL_MOUSEMOTION => {
            let m = unsafe { ev.motion };
            state.events.push(egui::Event::PointerMoved(egui::pos2(m.x as f32 * pointer_scale, m.y as f32 * pointer_scale)));
        }
        SDL_MOUSEBUTTONDOWN | SDL_MOUSEBUTTONUP => {
            let b = unsafe { ev.button };
            if let Some(button) = sdl_mouse_button(b.button) {
                let pressed = kind == SDL_MOUSEBUTTONDOWN;
                if pressed && button == egui::PointerButton::Primary {
                    state.clicked_this_frame = true;
                }
                state.events.push(egui::Event::PointerButton {
                    pos: egui::pos2(b.x as f32 * pointer_scale, b.y as f32 * pointer_scale),
                    button,
                    pressed,
                    modifiers: state.modifiers,
                });
            }
        }
        SDL_MOUSEWHEEL => {
            let w = unsafe { ev.wheel };
            let sign = if w.direction == SDL_MOUSEWHEEL_FLIPPED { -1.0 } else { 1.0 };
            state.events.push(egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Line,
                delta: egui::vec2(w.x as f32 * sign, w.y as f32 * sign),
                phase: egui::TouchPhase::Move,
                modifiers: state.modifiers,
                source: egui::MouseWheelSource::Wheel,
            });
        }
        SDL_TEXTEDITING => {
            let e = unsafe { ev.edit };
            let text = sdl_text_cstr(&e.text).unwrap_or_default();
            if !text.is_empty() {
                state.native_ime_seen = true;
            }
            state.ime_preedit_active = !text.is_empty();
            let active_range_chars = if e.start >= 0 && e.length > 0 {
                let s = e.start as usize;
                Some(s..s.saturating_add(e.length as usize))
            } else {
                None
            };
            state.events.push(egui::Event::Ime(egui::ImeEvent::Preedit { text, active_range_chars }));
        }
        SDL_TEXTINPUT => {
            let t = unsafe { ev.text };
            if let Some(s) = sdl_text_cstr(&t.text)
                && !s.is_empty()
            {
                state.native_ime_seen = true;
                if state.ime_preedit_active {
                    state.ime_preedit_active = false;
                    state.events.push(egui::Event::Ime(egui::ImeEvent::Commit(s)));
                } else {
                    state.events.push(egui::Event::Text(s));
                }
            }
        }
        SDL_KEYDOWN | SDL_KEYUP => {
            let k = unsafe { ev.key };
            let pressed = kind == SDL_KEYDOWN;
            let repeat = k.repeat != 0;
            state.modifiers = sdl_modifiers(k.keysym.mod_);
            let sym = k.keysym.sym;

            if pressed && !repeat {
                match sym {
                    WEBOS_KEY_BACK | SDLK_AC_BACK | SDLK_ESCAPE => {
                        if ctx.text_edit_focused() {
                            if let Some(id) = ctx.memory(|m| m.focused()) {
                                ctx.memory_mut(|m| m.surrender_focus(id));
                            }
                            ctx.request_repaint();
                        } else {
                            let _ = app.on_tv_back();
                        }
                        return;
                    }
                    WEBOS_KEY_PLAY | SDLK_AUDIOPLAY => {
                        let _ = media_tx.send(media::MediaControlEvent::Play);
                        return;
                    }
                    WEBOS_KEY_PAUSE | SDLK_PAUSE => {
                        let _ = media_tx.send(media::MediaControlEvent::Pause);
                        return;
                    }
                    WEBOS_KEY_STOP | SDLK_AUDIOSTOP => {
                        let _ = media_tx.send(media::MediaControlEvent::Stop);
                        return;
                    }
                    WEBOS_KEY_REWIND | SDLK_AUDIOREWIND => {
                        let _ = media_tx.send(media::MediaControlEvent::Seek(SeekDirection::Backward));
                        return;
                    }
                    WEBOS_KEY_FASTFORWARD | SDLK_AUDIOFASTFORWARD => {
                        let _ = media_tx.send(media::MediaControlEvent::Seek(SeekDirection::Forward));
                        return;
                    }
                    WEBOS_KEY_NEXT | SDLK_AUDIONEXT => {
                        let _ = media_tx.send(media::MediaControlEvent::Next);
                        return;
                    }
                    WEBOS_KEY_PREV | SDLK_AUDIOPREV => {
                        let _ = media_tx.send(media::MediaControlEvent::Previous);
                        return;
                    }
                    _ => {}
                }
            }

            if let Some(key) = sdl_key(sym) {
                state.events.push(egui::Event::Key {
                    key,
                    physical_key: Some(key),
                    pressed,
                    repeat,
                    modifiers: state.modifiers,
                });
            }
        }
        _ => {}
    }
}

/// Built-in clickable TV on-screen keyboard fallback when webOS does not deliver SDL IME events.
#[derive(Default)]
struct TvKeyboard {
    shift: bool,
    symbols: bool,
    collapsed: bool,
    last_focus_id: Option<egui::Id>,
    last_rect: Option<egui::Rect>,
    queued: Vec<egui::Event>,
}

impl TvKeyboard {
    fn take_events(&mut self) -> Vec<egui::Event> {
        std::mem::take(&mut self.queued)
    }

    fn visible_and_hovered(&self, ctx: &egui::Context) -> bool {
        let Some(rect) = self.last_rect else {
            return false;
        };
        ctx.pointer_interact_pos().is_some_and(|p| rect.expand(4.0).contains(p))
    }

    fn push_key(&mut self, key: egui::Key, modifiers: egui::Modifiers) {
        self.queued.push(egui::Event::Key {
            key,
            physical_key: Some(key),
            pressed: true,
            repeat: false,
            modifiers,
        });
        self.queued.push(egui::Event::Key {
            key,
            physical_key: Some(key),
            pressed: false,
            repeat: false,
            modifiers,
        });
    }

    fn push_char(&mut self, ch: char) {
        self.queued.push(egui::Event::Text(ch.to_string()));
    }

    fn push_backspace(&mut self) {
        self.push_key(egui::Key::Backspace, egui::Modifiers::NONE);
    }

    fn push_clear(&mut self) {
        self.push_key(egui::Key::A, egui::Modifiers::COMMAND);
        self.push_backspace();
    }

    fn push_submit(&mut self) {
        self.push_key(egui::Key::Enter, egui::Modifiers::NONE);
    }

    fn ui(&mut self, ctx: &egui::Context, native_ime_seen: bool, vkb_shown: bool, clicked_this_frame: bool) {
        if !ctx.text_edit_focused() || vkb_shown {
            self.last_rect = None;
            self.last_focus_id = None;
            return;
        }
        let focus_id = ctx.memory(|m| m.focused());
        if focus_id != self.last_focus_id {
            self.last_focus_id = focus_id;
            self.collapsed = native_ime_seen;
        } else if clicked_this_frame && !self.visible_and_hovered(ctx) {
            self.collapsed = false;
        }

        if self.collapsed {
            let area = egui::Area::new(egui::Id::unique("webos-tv-kbd-toggle"))
                .order(egui::Order::Foreground)
                .anchor(egui::Align2::RIGHT_BOTTOM, egui::vec2(-18.0, -18.0))
                .show(ctx, |ui| {
                    let resp = key_button(
                        ui,
                        "Keyboard",
                        egui::vec2(104.0, 34.0),
                        egui::Color32::from_rgba_unmultiplied(28, 28, 34, 240),
                        theme::text(),
                        false,
                    );
                    if resp.clicked() {
                        self.collapsed = false;
                        ui.ctx().request_repaint();
                    }
                });
            self.last_rect = Some(area.response.rect);
            return;
        }

        let width = 720.0_f32.min((ctx.content_rect().width() - 32.0).max(320.0));
        let area = egui::Area::new(egui::Id::unique("webos-tv-kbd"))
            .order(egui::Order::Foreground)
            .anchor(egui::Align2::CENTER_BOTTOM, egui::vec2(0.0, -14.0))
            .show(ctx, |ui| {
                egui::Frame::new()
                    .fill(egui::Color32::from_rgba_unmultiplied(22, 22, 26, 248))
                    .stroke(egui::Stroke::new(1.0, theme::glass(0.14)))
                    .corner_radius(egui::CornerRadius::same(16))
                    .inner_margin(egui::Margin::symmetric(12, 10))
                    .show(ui, |ui| {
                        ui.set_width(width - 24.0);
                        ui.spacing_mut().item_spacing = egui::vec2(5.0, 5.0);
                        let inner_w = ui.available_width();
                        let gap = 5.0;
                        let cell_h = 34.0;
                        let key_fill = egui::Color32::from_rgba_unmultiplied(44, 44, 52, 255);
                        let util_fill = egui::Color32::from_rgba_unmultiplied(58, 58, 68, 255);
                        let mut changed = false;

                        // Row 1: 1..0 + Backspace
                        ui.horizontal(|ui| {
                            let back_w = 64.0;
                            let w = ((inner_w - back_w - gap * 10.0) / 10.0).max(24.0);
                            for ch in ['1', '2', '3', '4', '5', '6', '7', '8', '9', '0'] {
                                if char_button(ui, ch, egui::vec2(w, cell_h), key_fill) {
                                    self.push_char(ch);
                                    changed = true;
                                }
                            }
                            if key_button(ui, "<-", egui::vec2(back_w, cell_h), util_fill, theme::text(), false).clicked() {
                                self.push_backspace();
                                changed = true;
                            }
                        });

                        // Row 2
                        let row2: &[char] = if self.symbols {
                            &['@', '#', '$', '%', '&', '*', '(', ')', '-', '+']
                        } else if self.shift {
                            &['Q', 'W', 'E', 'R', 'T', 'Y', 'U', 'I', 'O', 'P']
                        } else {
                            &['q', 'w', 'e', 'r', 't', 'y', 'u', 'i', 'o', 'p']
                        };
                        ui.horizontal(|ui| {
                            let w = ((inner_w - gap * 9.0) / 10.0).max(24.0);
                            for &ch in row2 {
                                if char_button(ui, ch, egui::vec2(w, cell_h), key_fill) {
                                    self.push_char(ch);
                                    changed = true;
                                }
                            }
                        });

                        // Row 3
                        let row3: &[char] = if self.symbols {
                            &['_', '=', '/', ':', ';', '!', '?', '\'', '"', '.']
                        } else if self.shift {
                            &['A', 'S', 'D', 'F', 'G', 'H', 'J', 'K', 'L', '.']
                        } else {
                            &['a', 's', 'd', 'f', 'g', 'h', 'j', 'k', 'l', '.']
                        };
                        ui.horizontal(|ui| {
                            let pad = ((inner_w - gap * 9.0) / 10.0) * 0.25;
                            ui.add_space(pad);
                            let w = ((inner_w - pad * 2.0 - gap * 9.0) / 10.0).max(24.0);
                            for &ch in row3 {
                                if char_button(ui, ch, egui::vec2(w, cell_h), key_fill) {
                                    self.push_char(ch);
                                    changed = true;
                                }
                            }
                        });

                        // Row 4
                        let row4: &[char] = if self.symbols {
                            &['~', '`', '[', ']', '{', '}', '\\', '|', ',']
                        } else if self.shift {
                            &['Z', 'X', 'C', 'V', 'B', 'N', 'M', ',', '?']
                        } else {
                            &['z', 'x', 'c', 'v', 'b', 'n', 'm', ',', '?']
                        };
                        ui.horizontal(|ui| {
                            let shift_w = 72.0;
                            let w = ((inner_w - shift_w - gap * 9.0) / 9.0).max(24.0);
                            let shift_fill = if self.shift && !self.symbols { theme::RED } else { util_fill };
                            if key_button(ui, "Shift", egui::vec2(shift_w, cell_h), shift_fill, theme::text(), self.shift && !self.symbols).clicked() {
                                self.shift = !self.shift;
                            }
                            for &ch in row4 {
                                if char_button(ui, ch, egui::vec2(w, cell_h), key_fill) {
                                    self.push_char(ch);
                                    changed = true;
                                }
                            }
                        });

                        // Row 5: &123, Space, Clear, Search, Hide
                        ui.horizontal(|ui| {
                            let sym_w = 68.0;
                            let clear_w = 68.0;
                            let search_w = 104.0;
                            let hide_w = 64.0;
                            let space_w = (inner_w - sym_w - clear_w - search_w - hide_w - gap * 4.0).max(90.0);
                            let sym_label = if self.symbols { "ABC" } else { "&123" };
                            if key_button(ui, sym_label, egui::vec2(sym_w, cell_h), util_fill, theme::text(), false).clicked() {
                                self.symbols = !self.symbols;
                            }
                            if key_button(ui, "Space", egui::vec2(space_w, cell_h), key_fill, theme::text(), false).clicked() {
                                self.push_char(' ');
                                changed = true;
                            }
                            if key_button(ui, "Clear", egui::vec2(clear_w, cell_h), util_fill, theme::text_dim(), false).clicked() {
                                self.push_clear();
                                changed = true;
                            }
                            if key_button(ui, "Search", egui::vec2(search_w, cell_h), theme::RED, theme::on_fill(theme::RED), true).clicked() {
                                self.push_submit();
                                changed = true;
                            }
                            if key_button(ui, "Hide", egui::vec2(hide_w, cell_h), util_fill, theme::text_dim(), false).clicked() {
                                self.collapsed = true;
                                changed = true;
                            }
                        });

                        if changed {
                            ui.ctx().request_repaint();
                        }
                    });
            });
        self.last_rect = Some(area.response.rect);
    }
}

fn char_button(ui: &mut egui::Ui, ch: char, size: egui::Vec2, fill: egui::Color32) -> bool {
    let mut buf = [0u8; 4];
    let label = ch.encode_utf8(&mut buf);
    key_button(ui, label, size, fill, theme::text(), false).clicked()
}

fn key_button(
    ui: &mut egui::Ui,
    label: &str,
    size: egui::Vec2,
    fill: egui::Color32,
    fg: egui::Color32,
    strong: bool,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click());
    let bg = if resp.is_pointer_button_down_on() {
        theme::lerp_color(fill, egui::Color32::WHITE, 0.22)
    } else if resp.hovered() {
        theme::lerp_color(fill, egui::Color32::WHITE, 0.12)
    } else {
        fill
    };
    ui.painter().rect_filled(rect, egui::CornerRadius::same(7), bg);
    let font = if strong { theme::semibold(14.5) } else { theme::regular(15.0) };
    ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, label, font, fg);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

fn sdl_mouse_button(b: u8) -> Option<egui::PointerButton> {
    match b {
        SDL_BUTTON_LEFT => Some(egui::PointerButton::Primary),
        SDL_BUTTON_RIGHT => Some(egui::PointerButton::Secondary),
        SDL_BUTTON_MIDDLE => Some(egui::PointerButton::Middle),
        SDL_BUTTON_X1 => Some(egui::PointerButton::Extra1),
        SDL_BUTTON_X2 => Some(egui::PointerButton::Extra2),
        _ => None,
    }
}

fn sdl_modifiers(m: u16) -> egui::Modifiers {
    egui::Modifiers {
        alt: m & KMOD_ALT != 0,
        ctrl: m & KMOD_CTRL != 0,
        shift: m & KMOD_SHIFT != 0,
        mac_cmd: false,
        command: m & KMOD_CTRL != 0 || m & KMOD_GUI != 0,
    }
}

fn sdl_key(sym: i32) -> Option<egui::Key> {
    use egui::Key;
    Some(match sym {
        SDLK_RETURN | SDLK_KP_ENTER => Key::Enter,
        SDLK_ESCAPE => Key::Escape,
        SDLK_BACKSPACE => Key::Backspace,
        SDLK_TAB => Key::Tab,
        SDLK_SPACE => Key::Space,
        SDLK_DELETE => Key::Delete,
        SDLK_UP => Key::ArrowUp,
        SDLK_DOWN => Key::ArrowDown,
        SDLK_LEFT => Key::ArrowLeft,
        SDLK_RIGHT => Key::ArrowRight,
        SDLK_HOME => Key::Home,
        SDLK_END => Key::End,
        SDLK_PAGEUP => Key::PageUp,
        SDLK_PAGEDOWN => Key::PageDown,
        SDLK_KP_1 => Key::Num1,
        SDLK_KP_2 => Key::Num2,
        SDLK_KP_3 => Key::Num3,
        SDLK_KP_4 => Key::Num4,
        SDLK_KP_5 => Key::Num5,
        SDLK_KP_6 => Key::Num6,
        SDLK_KP_7 => Key::Num7,
        SDLK_KP_8 => Key::Num8,
        SDLK_KP_9 => Key::Num9,
        SDLK_KP_0 => Key::Num0,
        45 => Key::Minus,        // '-'
        61 => Key::Equals,       // '='
        91 => Key::OpenBracket,  // '['
        92 => Key::Backslash,    // '\'
        93 => Key::CloseBracket, // ']'
        59 => Key::Semicolon,    // ';'
        39 => Key::Quote,        // '\''
        44 => Key::Comma,        // ','
        46 => Key::Period,       // '.'
        47 => Key::Slash,        // '/'
        96 => Key::Backtick,     // '`'
        48..=57 => match sym as u8 {
            b'0' => Key::Num0,
            b'1' => Key::Num1,
            b'2' => Key::Num2,
            b'3' => Key::Num3,
            b'4' => Key::Num4,
            b'5' => Key::Num5,
            b'6' => Key::Num6,
            b'7' => Key::Num7,
            b'8' => Key::Num8,
            b'9' => Key::Num9,
            _ => unreachable!(),
        },
        97..=122 => match sym as u8 {
            b'a' => Key::A,
            b'b' => Key::B,
            b'c' => Key::C,
            b'd' => Key::D,
            b'e' => Key::E,
            b'f' => Key::F,
            b'g' => Key::G,
            b'h' => Key::H,
            b'i' => Key::I,
            b'j' => Key::J,
            b'k' => Key::K,
            b'l' => Key::L,
            b'm' => Key::M,
            b'n' => Key::N,
            b'o' => Key::O,
            b'p' => Key::P,
            b'q' => Key::Q,
            b'r' => Key::R,
            b's' => Key::S,
            b't' => Key::T,
            b'u' => Key::U,
            b'v' => Key::V,
            b'w' => Key::W,
            b'x' => Key::X,
            b'y' => Key::Y,
            b'z' => Key::Z,
            _ => unreachable!(),
        },
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::{SDLK_BACKSPACE, SDLK_KP_5, SDLK_RETURN, TvKeyboard, sdl_key, sdl_text_cstr};
    use egui::{Event, Key, Modifiers};

    #[test]
    fn sdl_key_maps_letters_digits_punctuation_and_controls() {
        assert_eq!(sdl_key(b'a' as i32), Some(Key::A));
        assert_eq!(sdl_key(b'z' as i32), Some(Key::Z));
        assert_eq!(sdl_key(b'0' as i32), Some(Key::Num0));
        assert_eq!(sdl_key(b'9' as i32), Some(Key::Num9));
        assert_eq!(sdl_key(SDLK_KP_5), Some(Key::Num5));
        assert_eq!(sdl_key(b'-' as i32), Some(Key::Minus));
        assert_eq!(sdl_key(b'/' as i32), Some(Key::Slash));
        assert_eq!(sdl_key(SDLK_RETURN), Some(Key::Enter));
        assert_eq!(sdl_key(SDLK_BACKSPACE), Some(Key::Backspace));
        assert_eq!(sdl_key(0), None);
    }

    #[test]
    fn sdl_text_cstr_stops_at_nul() {
        let mut buf = [0u8; 32];
        buf[..5].copy_from_slice(b"hello");
        assert_eq!(sdl_text_cstr(&buf).as_deref(), Some("hello"));
        assert_eq!(sdl_text_cstr(&[0u8; 8]).as_deref(), Some(""));
    }

    #[test]
    fn tv_keyboard_queues_text_backspace_clear_and_submit_events() {
        let mut kb = TvKeyboard::default();
        kb.push_char('y');
        kb.push_backspace();
        kb.push_clear();
        kb.push_submit();

        let events = kb.take_events();
        assert!(matches!(events.first(), Some(Event::Text(s)) if s == "y"));
        assert!(events.iter().any(|e| matches!(e, Event::Key { key: Key::Backspace, pressed: true, .. })));
        assert!(events.iter().any(|e| matches!(e, Event::Key { key: Key::A, pressed: true, modifiers, .. } if *modifiers == Modifiers::COMMAND)));
        assert!(events.iter().any(|e| matches!(e, Event::Key { key: Key::Enter, pressed: true, .. })));
        assert!(kb.take_events().is_empty());
    }
}
