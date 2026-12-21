### App interface.

window-update-ready = Update ready

ui-off = Off
ui-none = None
ui-loud = Loud
ui-normal = Normal
ui-quiet = Quiet
ui-crossfeed-light = Light
ui-crossfeed-medium = Medium
ui-crossfeed-strong = Strong
ui-mode-light = Light
ui-mode-dark = Dark
ui-system = System
ui-theme = Theme
ui-from-file = From file
ui-automatic = Automatic
window-system-titlebar = System's
window-app-titlebar = Aeri's
window-minimize = Minimize
window-maximize = Maximize
# macOS menu bar: the app menu's item that opens Settings, the Window menu and its Close.
window-mac-settings = Settings…
window-mac-window = Window
window-mac-close = Close
window-restore = Restore
window-tray-hide = Hide Aeri
window-tray-show = Show Aeri
window-quit = Quit
window-startup-error-title = Aeri couldn't open
window-startup-error-log = Details were written to { $path }.
window-update-available = Update available
window-release-available = Aeri { $version } is out
window-update-to = Restart to update to Aeri { $version }
window-release-notes-github = Full release notes on GitHub
window-current-version = The version you're running.
window-loading-notes = Loading release notes…
window-later = Later
window-updated = Updated to { $version }
window-what-changed = Here's what changed.
# Last in the card shown after updating, for the changes it leaves out.
window-more-changes = { $count ->
    [one] + { $count } more change
   *[other] + { $count } more changes
}
window-dismiss = Dismiss
window-all-notes = See all notes
window-got-it = Got it
window-installed-when-closed = Version { $version } is ready. It installs when you close the app.
window-notes-status = You’re on { $version }. { $step }
window-package-instructions = Download the new package and install it with sudo pacman -U.
window-package-download = Download the new .deb and open it to install it over this one.
window-package-rpm = Download the new .rpm and install it over this one, with sudo dnf install on Fedora or sudo zypper install --oldpackage --allow-unsigned-rpm on openSUSE.
window-package-appimage = Download the new AppImage and use it in place of this one.
window-package-flatpak = This copy updates through Flatpak: run flatpak update, or check your software store.
window-package-android = This copy updates by hand: build the new APK on your computer and install it over this one.
window-keyboard-volume-up = Volume up
window-keyboard-volume-down = Volume down
widget-pin-playlist = Pin playlist
widget-unpin-playlist = Unpin playlist
widget-hide-from-sidebar = Hide from sidebar
widget-show-in-sidebar = Show in sidebar
widget-pin-speed-dial = Pin to Listen again
widget-unpin-speed-dial = Unpin from Listen again
widget-show-in-folder = Show in folder
widget-delete-download = Delete from downloads folder
palette-pages = Pages
palette-actions = Actions
palette-title = Command palette
palette-search = Search pages, settings, playlists and actions
palette-search-for = Search for “{ $query }”
