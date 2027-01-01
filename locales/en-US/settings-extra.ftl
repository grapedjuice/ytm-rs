### Options and descriptions used in Settings.

extra-renderer-desc = Use { $api } (wgpu) instead of OpenGL. It takes about three times the memory and is useful if OpenGL draws incorrectly. Falls back to OpenGL if { $api } cannot start.
extra-channel-release-desc = Stable releases are ready for everyday listening. Nightly builds are experimental and may break.
extra-theme-accessible-name = Theme: { $name }
extra-built-in = Built in
extra-theme-author = by { $name }
extra-theme-source = From { $source }
extra-system-shortcuts = System-wide shortcuts
extra-system-shortcuts-desc = These work while another app is in front, or the window is minimized or in the tray.
extra-shortcut-failed = Couldn't save that shortcut
extra-shortcut-missing = No key came through. Another app may be using that shortcut, so try a different one.
extra-shortcut-hold = Hold { $keys } as well, so typing isn't taken from other apps.
extra-shortcut-occupied = Already assigned to “{ $command }”.
extra-shortcut-press = Press the new shortcut.
extra-shortcut-wait = Waiting for a key
extra-shortcuts-wayland = Wayland doesn't let apps watch for keys in the background. Use your desktop's media shortcuts to control Aeri.
extra-shortcuts-blocked = The system wouldn't let Aeri set up shortcuts.
extra-unavailable-here = Not available here
extra-shortcut-app-conflict = Another app may be using this
extra-reset = Reset
extra-shortcut-clear = Clear
extra-shortcuts-on = Use system-wide shortcuts
extra-shortcuts-focused = Only while this window is in front
extra-shortcuts-focused-desc = When another app is in front, it gets these keys instead. Show or hide the window still works.
themes-installed = Installed
themes-remove = Remove
# On an installed theme's card.
themes-update-available = Update available
themes-import = Import theme file
themes-community = Themes from the community
# The two lists of them: the most downloaded and the newest.
themes-popular = Popular
themes-new = New
themes-show-more = Show more
themes-all-installed = You already have all of these.
themes-browse = Browse all themes
themes-downloads =
    { $count ->
        [one] 1 download
       *[other] { $count } downloads
    }
themes-by-and-downloads = by { $name } · { $downloads }
# { $age }: how long a theme has been out, one of the themes-age- messages.
themes-by-and-age = by { $name } · { $age }
themes-age-today = today
themes-age-yesterday = yesterday
themes-age-days =
    { $count ->
        [one] { $count } day ago
       *[other] { $count } days ago
    }
themes-age-weeks =
    { $count ->
        [one] { $count } week ago
       *[other] { $count } weeks ago
    }
themes-age-months =
    { $count ->
        [one] { $count } month ago
       *[other] { $count } months ago
    }
themes-age-years =
    { $count ->
        [one] { $count } year ago
       *[other] { $count } years ago
    }
themes-link-install = Install this theme
themes-applied = Theme { $name } applied
themes-installed-toast = Installed { $name }
themes-updated = { $name } is up to date
themes-updated-several =
    { $count ->
        [one] { $count } theme is up to date
       *[other] { $count } themes are up to date
    }
# { $reason }: a sentence saying why, one of the themes-failed- messages.
themes-update-failed = Couldn't update { $name }. { $reason }
themes-update-failed-several =
    { $count ->
        [one] Couldn't update { $count } theme. { $reason }
       *[other] Couldn't update { $count } themes. { $reason }
    }
themes-removed = Removed { $name }
themes-remove-failed = Couldn't remove { $name }
themes-already-included = { $name } is already included
themes-failed-unreachable = Couldn't reach the theme site. Check your connection and try again.
themes-failed-no-site = Installing themes from the site isn't available yet.
themes-failed-not-found = That theme wasn't found. It may have been removed.
themes-failed-newer = This theme needs a newer version of Aeri.
themes-failed-invalid = That isn't a valid theme file.
themes-failed-save = Couldn't save the theme.
