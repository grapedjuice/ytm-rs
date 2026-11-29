//! Mobile runner for Android (`NativeActivity`) and iOS (`UIKit`), backed by `eframe` + `wgpu`.

use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};

use crossbeam_channel::unbounded;

use crate::{audio, backend, destination, i18n, images, media, renderer, shader, theme, ui};

static DATA_DIR: OnceLock<PathBuf> = OnceLock::new();

pub fn data_dir() -> Option<PathBuf> {
    DATA_DIR.get().cloned()
}

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
pub fn android_main(app: winit::platform::android::activity::AndroidApp) {
    let dir = app
        .internal_data_path()
        .or_else(|| app.external_data_path())
        .unwrap_or_else(|| std::env::temp_dir().join("ytm-rs"));
    let _ = std::fs::create_dir_all(&dir);
    let _ = DATA_DIR.set(dir);

    crate::init_logging();
    crate::stream::init_dev_hooks();
    crate::proxy::init(&crate::data_dir());

    if let Err(err) = run_with_app(Some(app)) {
        log::error!("mobile: eframe exited with error: {err}");
    }
}

#[cfg(target_os = "ios")]
pub fn default_ios_safe_insets() -> egui::epaint::MarginF32 {
    egui::epaint::MarginF32 {
        top: 59.0,
        left: 0.0,
        right: 0.0,
        bottom: 34.0,
    }
}

#[cfg(target_os = "ios")]
pub fn query_ios_insets() -> Option<egui::epaint::MarginF32> {
    use objc2::{ClassType, MainThreadMarker, rc::Retained};
    use objc2_foundation::NSObjectProtocol;
    use objc2_ui_kit::{UIApplication, UIEdgeInsets, UIWindowScene};

    let mtm = MainThreadMarker::new()?;
    let app = UIApplication::sharedApplication(mtm);
    let to_margin = |insets: UIEdgeInsets| {
        let m = egui::epaint::MarginF32 {
            top: (insets.top as f32).max(0.0),
            left: (insets.left as f32).max(0.0),
            right: (insets.right as f32).max(0.0),
            bottom: (insets.bottom as f32).max(0.0),
        };
        (m.top > 0.0 || m.bottom > 0.0 || m.left > 0.0 || m.right > 0.0).then_some(m)
    };
    #[allow(deprecated)]
    if let Some(window) = app.keyWindow()
        && let Some(m) = to_margin(window.safeAreaInsets())
    {
        return Some(m);
    }
    for scene in app.connectedScenes() {
        if scene.isKindOfClass(UIWindowScene::class()) {
            // SAFETY: `isKindOfClass` verified `scene` is a `UIWindowScene`.
            let ws = unsafe { Retained::cast_unchecked::<UIWindowScene>(scene) };
            if let Some(window) = ws.keyWindow()
                && let Some(m) = to_margin(window.safeAreaInsets())
            {
                return Some(m);
            }
            for window in ws.windows() {
                if let Some(m) = to_margin(window.safeAreaInsets()) {
                    return Some(m);
                }
            }
        }
    }
    #[allow(deprecated)]
    for window in app.windows() {
        if let Some(m) = to_margin(window.safeAreaInsets()) {
            return Some(m);
        }
    }
    None
}

#[cfg(target_os = "android")]
pub fn android_safe_insets() -> egui::epaint::MarginF32 {
    query_android_insets().unwrap_or(egui::epaint::MarginF32 {
        top: 28.0,
        left: 0.0,
        right: 0.0,
        bottom: 16.0,
    })
}

#[cfg(target_os = "android")]
fn query_android_insets() -> Option<egui::epaint::MarginF32> {
    use jni::objects::{JFloatArray, JObject};
    use jni::{JavaVM, jni_sig, jni_str};

    let ctx = ndk_context::android_context();
    if ctx.vm().is_null() || ctx.context().is_null() {
        return None;
    }
    // SAFETY: pointers are initialized by android-activity before `android_main`.
    let vm = unsafe { JavaVM::from_raw(ctx.vm().cast()) };
    vm.attach_current_thread(|env| -> jni::errors::Result<Option<egui::epaint::MarginF32>> {
        // SAFETY: `ctx.context()` is a global Activity reference; `JObject::from_raw` does not drop or delete it.
        let activity = unsafe { JObject::from_raw(env, ctx.context().cast()) };
        let val = env.call_method(&activity, jni_str!("getSafeInsetsDp"), jni_sig!("()[F"), &[])?;
        let obj = val.l()?;
        if obj.is_null() {
            return Ok(None);
        }
        let arr = env.cast_local::<JFloatArray>(obj)?;
        let mut out = [0.0f32; 4];
        arr.get_region(env, 0, &mut out)?;
        if out.iter().any(|&v| v > 0.0) {
            Ok(Some(egui::epaint::MarginF32 {
                top: out[0].max(0.0),
                right: out[1].max(0.0),
                bottom: out[2].max(0.0),
                left: out[3].max(0.0),
            }))
        } else {
            Ok(None)
        }
    })
    .ok()
    .flatten()
}

pub fn clipboard_text() -> Option<String> {
    #[cfg(target_os = "ios")]
    {
        // SAFETY: `generalPasteboard` and `string` are standard read-only UIKit calls on `UIPasteboard`.
        unsafe { objc2_ui_kit::UIPasteboard::generalPasteboard().string() }
            .map(|s| s.to_string())
            .filter(|s| !s.is_empty())
    }
    #[cfg(target_os = "android")]
    {
        use jni::objects::{JObject, JString};
        use jni::{JavaVM, jni_sig, jni_str};

        let ctx = ndk_context::android_context();
        if ctx.vm().is_null() || ctx.context().is_null() {
            return None;
        }
        // SAFETY: pointers are initialized by android-activity before `android_main`.
        let vm = unsafe { JavaVM::from_raw(ctx.vm().cast()) };
        vm.attach_current_thread(|env| -> jni::errors::Result<Option<String>> {
            // SAFETY: `ctx.context()` is a global Activity reference; `JObject::from_raw` does not drop or delete it.
            let activity = unsafe { JObject::from_raw(env, ctx.context().cast()) };
            let val = env.call_method(
                &activity,
                jni_str!("getClipboardText"),
                jni_sig!("()Ljava/lang/String;"),
                &[],
            )?;
            let obj = val.l()?;
            if obj.is_null() {
                return Ok(None);
            }
            let js = env.cast_local::<JString>(obj)?;
            let chars = js.mutf8_chars(env)?;
            let text = chars.to_str().into_owned();
            Ok(Some(text).filter(|s| !s.is_empty()))
        })
        .ok()
        .flatten()
    }
    #[cfg(not(any(target_os = "ios", target_os = "android")))]
    {
        None
    }
}

#[cfg(target_os = "ios")]
fn configure_audio_session() {
    use objc2_avf_audio::{AVAudioSession, AVAudioSessionCategoryPlayback};
    // SAFETY: `sharedInstance`, `setCategory_error`, and `setActive_error` are standard AVFoundation calls.
    unsafe {
        let session = AVAudioSession::sharedInstance();
        if let Some(cat) = AVAudioSessionCategoryPlayback
            && let Err(err) = session.setCategory_error(cat)
        {
            log::warn!("ios: failed to set AVAudioSession category: {err:?}");
        }
        if let Err(err) = session.setActive_error(true) {
            log::warn!("ios: failed to activate AVAudioSession: {err:?}");
        }
    }
}

pub fn run() -> eframe::Result {
    run_with_app(
        #[cfg(target_os = "android")]
        None,
    )
}

fn run_with_app(
    #[cfg(target_os = "android")] android_app: Option<winit::platform::android::activity::AndroidApp>,
) -> eframe::Result {
    #[cfg(target_os = "ios")]
    configure_audio_session();

    let _ = renderer::init(&crate::data_dir());

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_title("YT Music"),
        renderer: eframe::Renderer::Wgpu,
        wgpu_options: renderer::wgpu_options(),
        persistence_path: Some(crate::data_dir().join("app.ron")),
        persist_window: false,
        multisampling: 0,
        depth_buffer: 0,
        stencil_buffer: 0,
        #[cfg(not(target_os = "ios"))]
        run_and_return: false,
        #[cfg(target_os = "android")]
        android_app,
        ..Default::default()
    };

    eframe::run_native(
        "ytm-rs",
        options,
        Box::new(|cc| {
            let language = cc.storage.and_then(|s| s.get_string("language")).filter(|l| !l.is_empty());
            i18n::init(language.as_deref());

            let ctx = cc.egui_ctx.clone();
            theme::install_style(&ctx);
            theme::install_fonts(&ctx, "inter", &[]);
            theme::warm_fonts(&ctx);

            static CTX: Mutex<Option<egui::Context>> = Mutex::new(None);
            *CTX.lock().unwrap_or_else(|e| e.into_inner()) = Some(ctx.clone());
            let wake = || {
                if let Some(c) = CTX.lock().unwrap_or_else(|e| e.into_inner()).clone() {
                    c.request_repaint();
                }
            };

            let volume = cc
                .storage
                .and_then(|s| s.get_string("volume"))
                .and_then(|v| v.parse().ok())
                .unwrap_or(0.8f32);
            let log_setting = cc.storage.and_then(|s| s.get_string("log_volume"));
            let log_volume = log_setting.as_deref().is_none_or(|v| v == "1");
            let volume = if log_setting.is_none() { volume.cbrt() } else { volume };
            let volume = if std::env::var_os("YTM_MUTE").is_some() { 0.0 } else { volume };

            let device = destination::Destination::parse(
                &cc.storage.and_then(|s| s.get_string("output_device")).unwrap_or_default(),
            );
            destination::set_allowed(
                cc.storage.and_then(|s| s.get_string("local_network")).is_some_and(|v| v == "1"),
            );

            let (audio_tx, audio_rx) = unbounded();
            let audio = audio::spawn(volume, log_volume, device, audio_tx, wake);

            let data_dir = crate::data_dir();
            let (resp_tx, resp_rx) = unbounded();
            let backend = backend::Backend::new(data_dir, resp_tx, audio.clone(), Arc::new(wake))?;

            egui_extras::install_image_loaders(&ctx);
            ctx.add_bytes_loader(Arc::new(images::HttpImages::new(backend.clone())));

            let (media_tx, media_rx) = unbounded();
            let media = media::Media::new(None, media_tx, media::Direct::new(audio.clone()), wake);

            let shader = std::env::var_os("YTM_NO_SHADER").is_none();
            let bg = if let Some(rs) = &cc.wgpu_render_state {
                let info = rs.adapter.get_info();
                log::info!("wgpu: {} ({:?}, driver {} {})", info.name, info.backend, info.driver, info.driver_info);
                shader.then(|| shader::Background::new_wgpu(rs))
            } else {
                None
            };

            Ok(Box::new(ui::App::new(
                backend,
                audio,
                ui::Channels { resp_rx, audio_rx, media_rx },
                media,
                bg,
                cc.storage,
                language,
            )))
        }),
    )
}
