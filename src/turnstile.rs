//! Cloudflare Turnstile for the Better Lyrics API, completed the same way the browser
//! extension does: the API's own challenge page runs in a real browser engine
//! (WebView2) and its widget reports the token. The widget uses
//! `appearance: interaction-only`, so it normally passes invisibly; if Cloudflare wants
//! an interaction, the window is shown so the user can complete it. Nothing here
//! solves or forges the challenge.
//!
//! Like the sign-in window, this runs in a child process (`ytm-rs --turnstile <dir>`)
//! because tao and winit can't share a process.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use tao::event::{Event, StartCause, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder};
use tao::platform::run_return::EventLoopExtRunReturn;
use tao::window::WindowBuilder;
use wry::{PageLoadEvent, WebContext, WebViewBuilder};

pub const FLAG: &str = "--turnstile";
const CHALLENGE: &str = "https://lyrics.api.dacubeking.com/challenge";
/// The widget says when it needs an interaction; this is only a fallback in case that
/// never arrives. Counted from the page having loaded, since a cold WebView2 start can
/// take longer than an invisible pass does.
const SHOW_AFTER: Duration = Duration::from_secs(15);
/// Give Turnstile's own automatic retry time to finish after a retryable error.
const RETRY_WAIT: Duration = Duration::from_secs(20);
/// Give up if nothing happens (e.g. the user ignores a shown challenge).
const GIVE_UP_AFTER: Duration = Duration::from_secs(120);
/// The size the window is created and shown with (and centered with). It must not
/// change later: show() resizing it would keep the frame's top-left
/// fixed on macOS and knock the window off-center.
const WINDOW_SIZE: tao::dpi::LogicalSize<f64> = tao::dpi::LogicalSize::new(360.0, 160.0);

/// The challenge page posts to `window.parent`; at top level that is the page itself,
/// so forward those messages to the native side. The page doesn't say when the widget
/// wants an interaction, so give the widget a before-interactive callback too; it reads
/// it when it renders on DOMContentLoaded, and this listener runs first.
const BRIDGE: &str = r#"
window.addEventListener('message', function (e) {
  if (e.data && typeof e.data.type === 'string' && e.data.type.indexOf('turnstile-') === 0) {
    window.ipc.postMessage(JSON.stringify(e.data));
  }
});
window.ytmTurnstileInteractive = function () {
  window.ipc.postMessage(JSON.stringify({ type: 'turnstile-interactive' }));
};
document.addEventListener('DOMContentLoaded', function () {
  document.querySelectorAll('.cf-turnstile').forEach(function (el) {
    if (!el.getAttribute('data-before-interactive-callback')) {
      el.setAttribute('data-before-interactive-callback', 'ytmTurnstileInteractive');
    }
  });
});
"#;

/// Run the challenge in a child process; returns the Turnstile token.
pub fn obtain(profile_dir: PathBuf) -> anyhow::Result<String> {
    // The window's browser makes its own connections, which the app can't see.
    crate::offline::check()?;
    let exe = std::env::current_exe()?;
    let mut cmd = std::process::Command::new(exe);
    crate::proxy::pass_to(&mut cmd);
    crate::login::webkit_env(&mut cmd);
    // The player can use XWayland for window controls while verification uses native Wayland.
    #[cfg(target_os = "linux")]
    if let Some(display) = std::env::var_os("YTM_WAYLAND_DISPLAY") {
        cmd.env("WAYLAND_DISPLAY", display).env("XDG_SESSION_TYPE", "wayland").env("GDK_BACKEND", "wayland");
    }
    cmd.arg(FLAG)
        .arg(&profile_dir)
        .arg(crate::i18n::current())
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());
    let mut child = cmd.spawn()?;
    if let Some(stderr) = child.stderr.take() {
        crate::login::log_stderr("lyrics verification window", stderr);
    }
    let (pid, waited) = (child.id(), std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)));
    crate::offline::stop_when_on(waited.clone(), move || crate::offline::end_tree(pid, false));
    let out = child.wait_with_output();
    waited.store(true, std::sync::atomic::Ordering::Relaxed);
    crate::offline::check()?;
    let out = out?;
    let text = String::from_utf8_lossy(&out.stdout);
    let line = text.lines().last().unwrap_or_default();
    if let Some(t) = line.strip_prefix("token ") {
        Ok(t.to_owned())
    } else if let Some(e) = line.strip_prefix("failed ") {
        anyhow::bail!("lyrics verification failed: {e}")
    } else {
        anyhow::bail!("lyrics verification window exited ({})", out.status)
    }
}

/// Entry point of the child process.
pub fn child_main(profile_dir: PathBuf) {
    match run(profile_dir) {
        Ok(token) => println!("token {token}"),
        Err(e) => println!("failed {e:#}"),
    }
}

fn retryable_error(error: &serde_json::Value) -> bool {
    let code = error.as_u64().or_else(|| error.as_str()?.parse().ok());
    // Turnstile documents these timeouts, iframe errors, and generic failures as retryable.
    matches!(code, Some(110600 | 110620 | 200500 | 300000..=300999 | 600000..=600999))
}

fn run(profile_dir: PathBuf) -> anyhow::Result<String> {
    let mut event_loop = EventLoopBuilder::<String>::with_user_event().build();
    // macOS: no Dock icon for a window that's usually never shown, and no taking over
    // from the app the user is in when this starts (tao activates ignoring it otherwise,
    // on every run, even one that passes invisibly).
    #[cfg(target_os = "macos")]
    {
        use tao::platform::macos::{ActivationPolicy, EventLoopExtMacOS};
        event_loop.set_activation_policy(ActivationPolicy::Accessory);
        event_loop.set_activate_ignoring_other_apps(false);
    }
    let window = WindowBuilder::new()
        .with_title(crate::tr!("login-lyrics"))
        .with_inner_size(WINDOW_SIZE)
        .with_visible(false)
        // Nothing here takes the keyboard: not the window, not the page in it.
        .with_focused(false)
        .build(&event_loop)?;

    // Centered on the main screen. Physical pixels throughout: monitor position/size
    // and the window size on that monitor are all physical, with the window's logical
    // size scaled by that monitor's scale factor.
    if let Some(monitor) = window.primary_monitor() {
        let size: tao::dpi::PhysicalSize<u32> = WINDOW_SIZE.to_physical(monitor.scale_factor());
        // Center the frame, not just the content: set_outer_position pins the frame's
        // top-left, so sizing from the content alone leaves the title bar pushing the
        // whole window half a title bar low. The window is still hidden, but tao's
        // outer_size() reads NSWindow::frame, which exists from creation, so the
        // measured title-bar delta is real, not an estimate. The delta comes back in
        // the building screen's physical pixels; points are screen-independent, so
        // rescale it for this monitor, which may run at a different scale. Saturating:
        // on Linux, tao's outer size is meaningless until the window is first configured.
        let build_scale = window.scale_factor();
        let (outer, inner) = (window.outer_size(), window.inner_size());
        let frame_delta_w = outer.width.saturating_sub(inner.width) as f64 / build_scale;
        let frame_delta_h = outer.height.saturating_sub(inner.height) as f64 / build_scale;
        let monitor_scale = monitor.scale_factor();
        let frame = tao::dpi::PhysicalSize::new(
            (size.width as f64 + frame_delta_w * monitor_scale) as u32,
            (size.height as f64 + frame_delta_h * monitor_scale) as u32,
        );
        let origin = monitor.position();
        let at = tao::dpi::PhysicalPosition::new(
            origin.x + (monitor.size().width.saturating_sub(frame.width) / 2) as i32,
            origin.y + (monitor.size().height.saturating_sub(frame.height) / 2) as i32,
        );
        // macOS reports a screen in its own scale's pixels but turns a window position
        // back into points with the window's scale, which differs when the window starts
        // on another screen: hand it points.
        let at: tao::dpi::Position =
            if cfg!(target_os = "macos") { at.to_logical::<f64>(monitor_scale).into() } else { at.into() };
        window.set_outer_position(at);
    }

    let proxy = event_loop.create_proxy();
    let loaded_proxy = proxy.clone();
    let mut context = WebContext::new(Some(profile_dir));
    let webview = crate::login::build_in(
        crate::proxy::webview(WebViewBuilder::new_with_web_context(&mut context), false)
            .with_initialization_script(BRIDGE)
            .with_focused(false)
            .with_ipc_handler(move |req| {
                let _ = proxy.send_event(req.body().clone());
            })
            .with_on_page_load_handler(move |ev, _| {
                if matches!(ev, PageLoadEvent::Finished) {
                    let _ = loaded_proxy.send_event(r#"{"type":"loaded"}"#.to_owned());
                }
            })
            .with_url(CHALLENGE),
        &window,
    )?;

    let started = Instant::now();
    let mut loaded: Option<Instant> = None;
    let mut retry_until = None;
    let mut result: anyhow::Result<String> = Err(anyhow::anyhow!("closed before verification finished"));
    event_loop.run_return(|event, _, flow| {
        *flow = ControlFlow::WaitUntil(Instant::now() + Duration::from_millis(500));
        match event {
            Event::UserEvent(msg) => {
                let v: serde_json::Value = serde_json::from_str(&msg).unwrap_or_default();
                match v["type"].as_str() {
                    Some("turnstile-token") => {
                        result = v["token"]
                            .as_str()
                            .map(str::to_owned)
                            .ok_or_else(|| anyhow::anyhow!("empty token"));
                        *flow = ControlFlow::Exit;
                    }
                    Some("turnstile-error") => {
                        let error = &v["error"];
                        result = Err(anyhow::anyhow!("challenge error {error}"));
                        if retryable_error(error) {
                            retry_until.get_or_insert_with(|| Instant::now() + RETRY_WAIT);
                        } else {
                            *flow = ControlFlow::Exit;
                        }
                    }
                    Some("turnstile-timeout") => {
                        result = Err(anyhow::anyhow!("challenge timed out"));
                        *flow = ControlFlow::Exit;
                    }
                    Some("turnstile-interactive") => {
                        retry_until = None;
                        show(&window);
                    }
                    Some("loaded") => {
                        loaded.get_or_insert_with(Instant::now);
                    }
                    // Expired before use: ask the widget for a fresh one.
                    Some("turnstile-expired") => {
                        let _ = webview.evaluate_script("turnstile.reset()");
                    }
                    _ => {}
                }
            }
            Event::NewEvents(StartCause::ResumeTimeReached { .. }) => {
                let waited = started.elapsed();
                if waited > GIVE_UP_AFTER {
                    result = Err(anyhow::anyhow!("timed out waiting for verification"));
                    *flow = ControlFlow::Exit;
                } else if retry_until.is_some_and(|until| Instant::now() >= until) {
                    *flow = ControlFlow::Exit;
                } else if loaded.is_some_and(|t| t.elapsed() > SHOW_AFTER) {
                    show(&window);
                }
            }
            Event::WindowEvent { event: WindowEvent::CloseRequested, .. } => *flow = ControlFlow::Exit,
            _ => {}
        }
    });
    drop(webview);
    result
}

/// Cloudflare wants an interaction; let the user see the widget. The window can appear
/// around a song change while the user is typing in another app, so it must be visible
/// and floating but must not take the keyboard. Showing alone would on Windows (and with
/// some X11 window managers), so it's shown unfocusable, then made focusable again so a
/// click on it works as usual.
fn show(window: &tao::window::Window) {
    if !window.is_visible() {
        window.set_focusable(false);
        window.set_visible(true);
        window.set_always_on_top(true);
        window.set_focusable(true);
    }
}

#[cfg(test)]
mod tests {
    use super::retryable_error;
    use serde_json::json;

    #[test]
    fn only_documented_retryable_codes_keep_the_widget_running() {
        for error in [json!("600010"), json!(600999), json!(300001), json!(110600), json!(110620), json!(200500)] {
            assert!(retryable_error(&error), "{error}");
        }
        for error in [json!("110100"), json!(200100), json!(400070), json!(601000), json!("error"), json!(null)] {
            assert!(!retryable_error(&error), "{error}");
        }
    }
}
