//! In-app Android updater: checks GitHub Releases for the current channel
//! (`android-dev` prerelease for debug builds, `android-v*` releases for release builds),
//! downloads the APK into `cache/updates/`, and hands it to Android's package installer.

use std::cmp::Ordering;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use jni::objects::JClass;
use serde::Deserialize;

use super::{bridge_class, cache_dir, call, jstr, with_env};
use crate::theme;

const DEV_MANIFEST_URL: &str =
    "https://github.com/lukitazr/ytm-rs-android/releases/download/android-dev/update-debug.json";
const RELEASES_API_URL: &str =
    "https://api.github.com/repos/lukitazr/ytm-rs-android/releases?per_page=20";
const APK_NAME: &str = "update.apk";
const USER_AGENT: &str = "ytm-rs-android";

const CHECK_INTERVAL: Duration = if cfg!(debug_assertions) {
    Duration::from_secs(15 * 60)
} else {
    Duration::from_secs(4 * 3600)
};

#[derive(Clone, Debug, PartialEq)]
enum State {
    Idle,
    Available {
        label: String,
        apk_url: String,
        remote_key: String,
    },
    Downloading {
        label: String,
        percent: u8,
    },
    Ready {
        label: String,
    },
    Failed {
        label: String,
        apk_url: String,
        remote_key: String,
        error: String,
    },
}

struct Inner {
    state: State,
    dismissed_key: Option<String>,
    show_permission_popup: bool,
    pending_install_after_settings: bool,
    checking: bool,
    last_check: Option<Instant>,
    ctx: Option<egui::Context>,
}

static STATE: OnceLock<Mutex<Inner>> = OnceLock::new();

fn inner() -> &'static Mutex<Inner> {
    STATE.get_or_init(|| {
        Mutex::new(Inner {
            state: State::Idle,
            dismissed_key: None,
            show_permission_popup: false,
            pending_install_after_settings: false,
            checking: false,
            last_check: None,
            ctx: None,
        })
    })
}

fn wake_ui() {
    if let Some(ctx) = inner().lock().unwrap().ctx.clone() {
        ctx.request_repaint();
    }
}

pub fn init(ctx: &egui::Context) {
    {
        let mut g = inner().lock().unwrap();
        g.ctx = Some(ctx.clone());
    }
    maybe_check(true);
}

/// Called when the activity becomes visible again (e.g. returning from Android Settings).
pub fn on_visible() {
    let should_install = {
        let mut g = inner().lock().unwrap();
        if g.pending_install_after_settings && matches!(g.state, State::Ready { .. }) {
            if can_install_packages() {
                g.pending_install_after_settings = false;
                g.show_permission_popup = false;
                true
            } else {
                g.pending_install_after_settings = false;
                false
            }
        } else {
            false
        }
    };
    if should_install {
        install_apk();
        wake_ui();
        return;
    }
    maybe_check(false);
}

/// Dismisses the permission popup on Back press; returns true if handled.
pub fn on_back() -> bool {
    let mut g = inner().lock().unwrap();
    if g.show_permission_popup {
        g.show_permission_popup = false;
        g.pending_install_after_settings = false;
        true
    } else {
        false
    }
}

fn maybe_check(force: bool) {
    {
        let mut g = inner().lock().unwrap();
        if g.checking || matches!(g.state, State::Downloading { .. } | State::Ready { .. }) {
            return;
        }
        if !force
            && let Some(last) = g.last_check
            && last.elapsed() < CHECK_INTERVAL
        {
            return;
        }
        g.checking = true;
        g.last_check = Some(Instant::now());
    }

    std::thread::Builder::new()
        .name("android-update-check".into())
        .spawn(|| {
            let result = run_async(check_remote());
            let mut g = inner().lock().unwrap();
            g.checking = false;
            match result {
                Ok(Some(found)) => {
                    let same_as_dismissed = g.dismissed_key.as_deref() == Some(found.remote_key.as_str());
                    if !same_as_dismissed && matches!(g.state, State::Idle | State::Available { .. } | State::Failed { .. }) {
                        g.state = State::Available {
                            label: found.label,
                            apk_url: found.apk_url,
                            remote_key: found.remote_key,
                        };
                        drop(g);
                        wake_ui();
                    }
                }
                Ok(None) => {}
                Err(e) => {
                    log::debug!("android update check: {e:#}");
                }
            }
        })
        .ok();
}

struct RemoteUpdate {
    label: String,
    apk_url: String,
    remote_key: String,
}

#[derive(Deserialize)]
struct DebugManifest {
    commit: String,
    short_commit: Option<String>,
    version_name: Option<String>,
    version_code: Option<u64>,
    built_at: Option<u64>,
    apk_url: String,
}

#[derive(Deserialize)]
struct GhRelease {
    tag_name: String,
    draft: bool,
    prerelease: bool,
    assets: Vec<GhAsset>,
}

#[derive(Deserialize)]
struct GhAsset {
    name: String,
    browser_download_url: String,
}

fn local_commit() -> &'static str {
    option_env!("YTM_ANDROID_COMMIT").unwrap_or("")
}

fn local_built_at() -> u64 {
    option_env!("YTM_ANDROID_BUILT_AT")
        .and_then(|s| s.parse().ok())
        .unwrap_or(0)
}

fn local_version_name() -> &'static str {
    option_env!("YTM_ANDROID_VERSION_NAME")
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| {
            include_str!("../../android/version.properties")
                .lines()
                .find_map(|l| l.strip_prefix("versionName="))
                .map(str::trim)
                .unwrap_or("0.1.0")
        })
}

fn local_version_code() -> u64 {
    option_env!("YTM_ANDROID_VERSION_CODE")
        .and_then(|s| s.parse().ok())
        .unwrap_or_else(|| {
            include_str!("../../android/version.properties")
                .lines()
                .find_map(|l| l.strip_prefix("versionCode="))
                .and_then(|s| s.trim().parse().ok())
                .unwrap_or(1)
        })
}

fn run_async<F: std::future::Future<Output = anyhow::Result<T>>, T>(fut: F) -> anyhow::Result<T> {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    rt.block_on(fut)
}

fn http_client() -> anyhow::Result<reqwest::Client> {
    Ok(reqwest::Client::builder()
        .user_agent(USER_AGENT)
        .timeout(Duration::from_secs(30))
        .build()?)
}

async fn check_remote() -> anyhow::Result<Option<RemoteUpdate>> {
    let client = http_client()?;
    if cfg!(debug_assertions) {
        let resp = client.get(DEV_MANIFEST_URL).send().await?;
        if !resp.status().is_success() {
            anyhow::bail!("HTTP {}", resp.status());
        }
        let m: DebugManifest = resp.json().await?;
        let local_sha = local_commit();
        let local_ts = local_built_at();
        let remote_ts = m.built_at.unwrap_or(0);
        let is_newer = if !local_sha.is_empty() {
            m.commit != local_sha && (local_ts == 0 || remote_ts > local_ts)
        } else {
            m.version_code.unwrap_or(0) > local_version_code()
        };
        if !is_newer {
            return Ok(None);
        }
        let short = m
            .short_commit
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| m.commit.chars().take(7).collect());
        let label = match m.version_name {
            Some(v) if !v.is_empty() => format!("{v} ({short})"),
            _ => format!("dev ({short})"),
        };
        Ok(Some(RemoteUpdate {
            label,
            apk_url: m.apk_url,
            remote_key: m.commit,
        }))
    } else {
        let resp = client.get(RELEASES_API_URL).send().await?;
        if !resp.status().is_success() {
            anyhow::bail!("HTTP {}", resp.status());
        }
        let releases: Vec<GhRelease> = resp.json().await?;
        let local = local_version_name();
        let mut best: Option<(String, String)> = None;
        for rel in releases {
            if rel.draft || rel.prerelease {
                continue;
            }
            let Some(ver) = rel.tag_name.strip_prefix("android-v") else {
                continue;
            };
            if compare_versions(ver, local) != Ordering::Greater {
                continue;
            }
            let Some(asset) = rel.assets.into_iter().find(|a| a.name == "app-release.apk") else {
                continue;
            };
            if best
                .as_ref()
                .is_none_or(|(b, _)| compare_versions(ver, b) == Ordering::Greater)
            {
                best = Some((ver.to_owned(), asset.browser_download_url));
            }
        }
        Ok(best.map(|(ver, apk_url)| RemoteUpdate {
            label: format!("v{ver}"),
            apk_url,
            remote_key: ver,
        }))
    }
}

fn compare_versions(a: &str, b: &str) -> Ordering {
    let parse = |s: &str| -> Vec<u64> {
        s.split(['.', '-', '+'])
            .map(|p| p.parse::<u64>().unwrap_or(0))
            .collect()
    };
    let pa = parse(a);
    let pb = parse(b);
    let len = pa.len().max(pb.len());
    for i in 0..len {
        let va = pa.get(i).copied().unwrap_or(0);
        let vb = pb.get(i).copied().unwrap_or(0);
        match va.cmp(&vb) {
            Ordering::Equal => continue,
            ord => return ord,
        }
    }
    Ordering::Equal
}

fn start_download(label: String, apk_url: String, remote_key: String) {
    {
        let mut g = inner().lock().unwrap();
        if matches!(g.state, State::Downloading { .. }) {
            return;
        }
        g.state = State::Downloading {
            label: label.clone(),
            percent: 0,
        };
    }
    wake_ui();

    std::thread::Builder::new()
        .name("android-update-dl".into())
        .spawn(move || {
            let res = run_async(download_apk(&label, &apk_url));
            match res {
                Ok(_) => {
                    let can_install = can_install_packages();
                    {
                        let mut g = inner().lock().unwrap();
                        g.state = State::Ready { label };
                        g.show_permission_popup = !can_install;
                    }
                    wake_ui();
                    if can_install {
                        install_apk();
                    }
                }
                Err(e) => {
                    let mut g = inner().lock().unwrap();
                    g.state = State::Failed {
                        label,
                        apk_url,
                        remote_key,
                        error: e.to_string(),
                    };
                    drop(g);
                    wake_ui();
                }
            }
        })
        .ok();
}

async fn download_apk(label: &str, apk_url: &str) -> anyhow::Result<PathBuf> {
    let dir = cache_dir().join("updates");
    std::fs::create_dir_all(&dir)?;
    let part = dir.join("update.apk.part");
    let dest = dir.join(APK_NAME);

    let client = reqwest::Client::builder()
        .user_agent(USER_AGENT)
        .timeout(Duration::from_secs(300))
        .build()?;
    let mut resp = client.get(apk_url).send().await?;
    if !resp.status().is_success() {
        anyhow::bail!("HTTP {}", resp.status());
    }
    let total = resp.content_length().unwrap_or(0);
    let mut file = std::fs::File::create(&part)?;
    let mut downloaded: u64 = 0;
    let mut last_pct: u8 = 0;

    use std::io::Write;
    while let Some(chunk) = resp.chunk().await? {
        file.write_all(&chunk)?;
        downloaded += chunk.len() as u64;
        if total > 0 {
            let pct = ((downloaded.saturating_mul(100)) / total).min(100) as u8;
            if pct != last_pct {
                last_pct = pct;
                let mut g = inner().lock().unwrap();
                if matches!(g.state, State::Downloading { .. }) {
                    g.state = State::Downloading {
                        label: label.to_owned(),
                        percent: pct,
                    };
                }
                drop(g);
                wake_ui();
            }
        }
    }
    file.flush()?;
    drop(file);
    std::fs::rename(&part, &dest)?;
    Ok(dest)
}

fn trigger_install(label: String) {
    if can_install_packages() {
        install_apk();
    } else {
        let mut g = inner().lock().unwrap();
        g.state = State::Ready { label };
        g.show_permission_popup = true;
    }
}

fn can_install_packages() -> bool {
    with_env(|env| {
        let class = bridge_class(env)?;
        // SAFETY: the global ref holds a java.lang.Class.
        let class = unsafe { JClass::from_raw(class.as_obj().as_raw()) };
        let res = env.call_static_method(&class, "canInstallPackages", "()Z", &[])?;
        res.z()
    })
    .unwrap_or(false)
}

fn open_install_settings() {
    call("openInstallSettings", "()V", |_| Ok(vec![]));
}

fn install_apk() {
    call("installApk", "(Ljava/lang/String;)V", |env| {
        Ok(vec![jstr(env, APK_NAME)?])
    });
}

/// Draws the in-app update banner and, when needed, the informative permission popup.
pub fn ui(ctx: &egui::Context) {
    let (state, show_popup) = {
        let g = inner().lock().unwrap();
        (g.state.clone(), g.show_permission_popup)
    };

    if !matches!(state, State::Idle) {
        draw_banner(ctx, &state);
    }
    if show_popup {
        draw_permission_popup(ctx);
    }
}

fn draw_banner(ctx: &egui::Context, state: &State) {
    let avail = ctx.content_rect();
    let width = (avail.width() - 24.0).clamp(240.0, 440.0);
    let mut dismiss: Option<String> = None;
    let mut start_dl: Option<(String, String, String)> = None;
    let mut install_label: Option<String> = None;

    egui::Area::new(egui::Id::unique("android-update-banner"))
        .order(egui::Order::Foreground)
        .anchor(egui::Align2::CENTER_TOP, egui::vec2(0.0, 8.0))
        .constrain_to(avail)
        .show(ctx, |ui| {
            egui::Frame::NONE
                .fill(theme::menu_fill_solid())
                .stroke(egui::Stroke::new(1.0, theme::text_faint().linear_multiply(0.35)))
                .corner_radius(12.0)
                .inner_margin(egui::Margin::symmetric(14, 10))
                .show(ui, |ui| {
                    ui.set_width(width - 28.0);
                    ui.horizontal(|ui| {
                        let text = match state {
                            State::Available { label, .. } => {
                                crate::tr!("android-update-available", version = label.as_str())
                            }
                            State::Downloading { percent, .. } => {
                                crate::tr!("android-update-downloading", percent = percent)
                            }
                            State::Ready { label } => {
                                crate::tr!("android-update-ready", version = label.as_str())
                            }
                            State::Failed { error, .. } => {
                                crate::tr!("android-update-failed", error = error.as_str())
                            }
                            State::Idle => String::new(),
                        };
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(text)
                                    .font(theme::regular(13.0))
                                    .color(theme::text()),
                            )
                            .wrap(),
                        );

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            match state {
                                State::Available {
                                    label,
                                    apk_url,
                                    remote_key,
                                } => {
                                    if ui.button(egui::RichText::new("×").color(theme::text_dim())).clicked() {
                                        dismiss = Some(remote_key.clone());
                                    }
                                    if action_button(ui, &crate::tr!("android-update-now")).clicked() {
                                        start_dl = Some((label.clone(), apk_url.clone(), remote_key.clone()));
                                    }
                                }
                                State::Downloading { .. } => {}
                                State::Ready { label } => {
                                    if ui.button(egui::RichText::new("×").color(theme::text_dim())).clicked() {
                                        dismiss = Some(String::new());
                                    }
                                    if action_button(ui, &crate::tr!("android-update-install")).clicked() {
                                        install_label = Some(label.clone());
                                    }
                                }
                                State::Failed {
                                    label,
                                    apk_url,
                                    remote_key,
                                    ..
                                } => {
                                    if ui.button(egui::RichText::new("×").color(theme::text_dim())).clicked() {
                                        dismiss = Some(remote_key.clone());
                                    }
                                    if action_button(ui, &crate::tr!("android-update-retry")).clicked() {
                                        start_dl = Some((label.clone(), apk_url.clone(), remote_key.clone()));
                                    }
                                }
                                State::Idle => {}
                            }
                        });
                    });

                    if let State::Downloading { percent, .. } = state {
                        ui.add_space(6.0);
                        ui.add(
                            egui::ProgressBar::new((*percent as f32) / 100.0)
                                .desired_height(4.0)
                                .fill(theme::RED),
                        );
                    }
                });
        });

    if let Some(key) = dismiss {
        let mut g = inner().lock().unwrap();
        if !key.is_empty() {
            g.dismissed_key = Some(key);
        }
        g.state = State::Idle;
    } else if let Some((label, url, key)) = start_dl {
        start_download(label, url, key);
    } else if let Some(label) = install_label {
        trigger_install(label);
    }
}

fn action_button(ui: &mut egui::Ui, text: &str) -> egui::Response {
    ui.add(
        egui::Button::new(
            egui::RichText::new(text)
                .font(theme::regular(13.0))
                .color(egui::Color32::WHITE),
        )
        .fill(theme::RED)
        .corner_radius(8.0),
    )
}

fn draw_permission_popup(ctx: &egui::Context) {
    let avail = ctx.content_rect();
    let width = (avail.width() - 32.0).clamp(260.0, 380.0);
    let mut open_settings = false;
    let mut close_popup = false;

    egui::Area::new(egui::Id::unique("android-install-perm-backdrop"))
        .order(egui::Order::Foreground)
        .fixed_pos(avail.min)
        .show(ctx, |ui| {
            let resp = ui.allocate_response(avail.size(), egui::Sense::click());
            ui.painter()
                .rect_filled(avail, 0.0, egui::Color32::from_black_alpha(165));
            if resp.clicked() {
                close_popup = true;
            }
        });

    egui::Area::new(egui::Id::unique("android-install-perm-dialog"))
        .order(egui::Order::Foreground)
        .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
        .constrain_to(avail)
        .show(ctx, |ui| {
            egui::Frame::NONE
                .fill(theme::menu_fill_solid())
                .stroke(egui::Stroke::new(1.0, theme::text_faint().linear_multiply(0.35)))
                .corner_radius(16.0)
                .inner_margin(egui::Margin::same(20))
                .show(ui, |ui| {
                    ui.set_width(width - 40.0);
                    ui.label(
                        egui::RichText::new(crate::tr!("android-install-perm-title"))
                            .font(theme::regular(17.0))
                            .strong()
                            .color(theme::text()),
                    );
                    ui.add_space(10.0);
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(crate::tr!("android-install-perm-body"))
                                .font(theme::regular(13.5))
                                .color(theme::text_dim()),
                        )
                        .wrap(),
                    );
                    ui.add_space(16.0);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if action_button(ui, &crate::tr!("android-install-perm-open")).clicked() {
                            open_settings = true;
                        }
                        ui.add_space(8.0);
                        if ui
                            .add(
                                egui::Button::new(
                                    egui::RichText::new(crate::tr!("android-install-perm-later"))
                                        .font(theme::regular(13.0))
                                        .color(theme::text_dim()),
                                )
                                .corner_radius(8.0),
                            )
                            .clicked()
                        {
                            close_popup = true;
                        }
                    });
                });
        });

    if open_settings {
        {
            let mut g = inner().lock().unwrap();
            g.pending_install_after_settings = true;
        }
        open_install_settings();
    } else if close_popup {
        let mut g = inner().lock().unwrap();
        g.show_permission_popup = false;
        g.pending_install_after_settings = false;
    }
}
