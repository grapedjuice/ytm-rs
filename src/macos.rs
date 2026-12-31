//! macOS: Settings… (⌘,) in the app menu, a Window menu with Minimize and Close (⌘W), the
//! Dock icon bringing a hidden window back, and Quit (⌘Q) through the app's own quit.
//!
//! winit owns the app delegate and builds the default app menu, so this adds to that menu
//! and answers the Dock's "reopen" Apple event itself rather than replacing the delegate.
//! A URL opened for the app while it runs arrives as an Apple event too, and loads like a
//! pasted link.

use std::sync::{Mutex, OnceLock};

use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObjectProtocol, Sel};
use objc2::{MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::{NSApplication, NSMenu, NSMenuItem};
use objc2_foundation::{NSAppleEventDescriptor, NSAppleEventManager, NSObject, NSString};

/// What the menus and the Dock ask of the app, taken each frame by `ui`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cmd {
    /// Settings… in the app menu, or ⌘,.
    Settings,
    /// Window › Close, or ⌘W: what the red button does.
    Close,
    /// The Dock icon clicked, or the app opened again, while it runs.
    Reopen,
    /// Quit in the app menu, or ⌘Q: the app's own quit, which works with the window hidden.
    Quit,
}

static PENDING: Mutex<Vec<Cmd>> = Mutex::new(Vec::new());
static WAKE: OnceLock<fn()> = OnceLock::new();

fn push(cmd: Cmd) {
    PENDING.lock().unwrap().push(cmd);
    if let Some(wake) = WAKE.get() {
        wake();
    }
}

/// The commands since the last call.
pub fn take() -> Vec<Cmd> {
    std::mem::take(&mut *PENDING.lock().unwrap())
}

// 'aevt' and 'rapp': the Apple event the Dock sends a running app when its icon is clicked.
const CORE_EVENT_CLASS: u32 = u32::from_be_bytes(*b"aevt");
const REOPEN_APPLICATION: u32 = u32::from_be_bytes(*b"rapp");

// 'GURL' and 'GURL': the Internet event Launch Services sends when a URL is opened for the app.
const INTERNET_EVENT_CLASS: u32 = u32::from_be_bytes(*b"GURL");
const GET_URL: u32 = u32::from_be_bytes(*b"GURL");
// '----' (keyDirectObject): the keyword the event keeps its URL under.
const DIRECT_OBJECT: u32 = u32::from_be_bytes(*b"----");

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "YtmRsMenuTarget"]
    struct Target;

    unsafe impl NSObjectProtocol for Target {}

    impl Target {
        #[unsafe(method(openSettings:))]
        fn open_settings(&self, _sender: Option<&AnyObject>) {
            push(Cmd::Settings);
        }

        #[unsafe(method(closeWindow:))]
        fn close_window(&self, _sender: Option<&AnyObject>) {
            push(Cmd::Close);
        }

        #[unsafe(method(quitApp:))]
        fn quit_app(&self, _sender: Option<&AnyObject>) {
            push(Cmd::Quit);
        }

        #[unsafe(method(handleReopen:withReplyEvent:))]
        fn handle_reopen(&self, _event: &NSAppleEventDescriptor, _reply: &NSAppleEventDescriptor) {
            push(Cmd::Reopen);
        }

        #[unsafe(method(handleGetURL:withReplyEvent:))]
        fn handle_get_url(&self, event: &NSAppleEventDescriptor, _reply: &NSAppleEventDescriptor) {
            // Sent directly: the typed binding needs objc2-core-services just for this one u32.
            let direct: Option<Retained<NSAppleEventDescriptor>> =
                unsafe { msg_send![event, paramDescriptorForKeyword: DIRECT_OBJECT] };
            let Some(direct) = direct else {
                log::warn!("macos: a URL event came with no URL");
                return;
            };
            // One URL is the usual case; a list of them can come in one event.
            if let Some(url) = direct.stringValue() {
                open_url(&url);
            } else {
                // `descriptorAtIndex:` is one-based.
                for i in 1..=direct.numberOfItems() {
                    let Some(item) = direct.descriptorAtIndex(i) else { continue };
                    let Some(url) = item.stringValue() else { continue };
                    open_url(&url);
                }
            }
            if let Some(wake) = WAKE.get() {
                wake();
            }
        }
    }
);

/// A URL opened for the app: read it like a pasted one, and skip it if it isn't a link.
fn open_url(url: &NSString) {
    let url = url.to_string();
    if let Some(link) = crate::link::parse(&url) {
        crate::deeplink::push(link);
    } else {
        // Only the host: logs get shared, and the rest of the address may be private.
        log::warn!("macos: no link in the opened URL, on {}", reqwest::Url::parse(&url).ok().as_ref().and_then(reqwest::Url::host_str).unwrap_or("?"));
    }
}

/// Add the items to winit's menu and listen for the Dock. Once, on the main thread, after
/// the app has finished launching (winit's menu exists by then).
pub fn install(wake: fn()) {
    let Some(mtm) = MainThreadMarker::new() else { return };
    let _ = WAKE.set(wake);
    let target: Retained<Target> = unsafe { msg_send![super(Target::alloc(mtm).set_ivars(())), init] };
    let target_obj: &AnyObject = &target;
    let app = NSApplication::sharedApplication(mtm);
    if let Some(bar) = app.mainMenu() {
        if let Some(app_menu) = bar.itemAtIndex(0).and_then(|i| i.submenu()) {
            // Where macOS apps keep it: About, then Settings… on its own.
            let settings = item(mtm, tr!("window-mac-settings"), Some(sel!(openSettings:)), ",", Some(target_obj));
            let at = app_menu.numberOfItems().min(2);
            app_menu.insertItem_atIndex(&settings, at);
            app_menu.insertItem_atIndex(&NSMenuItem::separatorItem(mtm), at + 1);
            // winit's Quit ends the process from `terminate:`; the app's own quit saves and
            // closes as the tray's Quit does. Logging out still goes through `terminate:`.
            for i in 0..app_menu.numberOfItems() {
                if let Some(quit) = app_menu.itemAtIndex(i)
                    && quit.action() == Some(sel!(terminate:))
                {
                    unsafe {
                        quit.setTarget(Some(target_obj));
                        quit.setAction(Some(sel!(quitApp:)));
                    }
                }
            }
        }
        let title = NSString::from_str(tr!("window-mac-window"));
        let menu = NSMenu::initWithTitle(NSMenu::alloc(mtm), &title);
        // No target: AppKit sends it to the key window, and greys it out without one.
        menu.addItem(&item(mtm, tr!("window-minimize"), Some(sel!(performMiniaturize:)), "m", None));
        menu.addItem(&item(mtm, tr!("window-mac-close"), Some(sel!(closeWindow:)), "w", Some(target_obj)));
        let holder = NSMenuItem::new(mtm);
        holder.setSubmenu(Some(&menu));
        bar.addItem(&holder);
    }
    // Sent directly: the typed binding needs objc2-core-services just for these two u32s.
    let manager = NSAppleEventManager::sharedAppleEventManager();
    let _: () = unsafe {
        msg_send![
            &manager,
            setEventHandler: target_obj,
            andSelector: sel!(handleReopen:withReplyEvent:),
            forEventClass: CORE_EVENT_CLASS,
            andEventID: REOPEN_APPLICATION
        ]
    };
    // A URL opened for the app while it runs: its own (class, id), beside the reopen above.
    let _: () = unsafe {
        msg_send![
            &manager,
            setEventHandler: target_obj,
            andSelector: sel!(handleGetURL:withReplyEvent:),
            forEventClass: INTERNET_EVENT_CLASS,
            andEventID: GET_URL
        ]
    };
    // Menu items and the event manager don't keep their target: it lives as long as the app.
    std::mem::forget(target);
}

fn item(mtm: MainThreadMarker, title: &str, action: Option<Sel>, key: &str, target: Option<&AnyObject>) -> Retained<NSMenuItem> {
    let item = unsafe {
        NSMenuItem::initWithTitle_action_keyEquivalent(NSMenuItem::alloc(mtm), &NSString::from_str(title), action, &NSString::from_str(key))
    };
    unsafe { item.setTarget(target) };
    item
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn four_char_codes() {
        // A typo in any of these is a handler that silently never fires.
        assert_eq!(INTERNET_EVENT_CLASS, 0x47_55_52_4c); // 'GURL'
        assert_eq!(INTERNET_EVENT_CLASS, u32::from_be_bytes(*b"GURL"));
        assert_eq!(GET_URL, 0x47_55_52_4c); // 'GURL'
        assert_eq!(GET_URL, u32::from_be_bytes(*b"GURL"));
        assert_eq!(DIRECT_OBJECT, 0x2d_2d_2d_2d); // '----'
        assert_eq!(DIRECT_OBJECT, u32::from_be_bytes(*b"----"));
    }
}
