### App interface.

window-update-ready = Aktualizacja gotowa

ui-off = Wył.
ui-none = Brak
ui-loud = Głośny
ui-normal = Normalny
ui-quiet = Cichy
ui-crossfeed-light = Słaby
ui-crossfeed-medium = Średni
ui-crossfeed-strong = Mocny
ui-mode-light = Jasny
ui-mode-dark = Ciemny
ui-system = Systemowy
ui-theme = Motyw
ui-from-file = Z pliku
ui-automatic = Automatycznie
window-system-titlebar = Systemowy
window-app-titlebar = Aeri
window-minimize = Minimalizuj
window-maximize = Maksymalizuj
# macOS menu bar: the app menu's item that opens Settings, the Window menu and its Close.
window-mac-settings = Ustawienia…
window-mac-window = Okno
window-mac-close = Zamknij
window-restore = Przywróć
window-tray-hide = Ukryj Aeri
window-tray-show = Pokaż Aeri
window-quit = Zakończ
window-startup-error-title = Aeri nie mógł się otworzyć
window-startup-error-log = Szczegóły zapisano w { $path }.
window-update-available = Dostępna aktualizacja
window-release-available = Wydano Aeri { $version }
window-update-to = Uruchom ponownie, aby zaktualizować do Aeri { $version }
window-release-notes-github = Pełne informacje o wydaniu na GitHubie
window-current-version = Aktualnie używana wersja.
window-loading-notes = Wczytywanie informacji o wydaniu…
window-later = Później
window-updated = Zaktualizowano do { $version }
window-what-changed = Oto zmiany.
# Last in the card shown after updating, for the changes it leaves out.
window-more-changes = { $count ->
    [one] + { $count } kolejna zmiana
    [few] + { $count } kolejne zmiany
    [many] + { $count } kolejnych zmian
   *[other] + { $count } kolejnej zmiany
}
window-dismiss = Zamknij
window-all-notes = Zobacz wszystkie informacje
window-got-it = Rozumiem
window-installed-when-closed = Wersja { $version } jest gotowa. Zainstaluje się po zamknięciu aplikacji.
window-notes-status = Używasz wersji { $version }. { $step }
window-package-instructions = Pobierz nowy pakiet i zainstaluj go poleceniem sudo pacman -U.
window-package-download = Pobierz i otwórz nowy plik .deb, aby go zainstalować.
window-package-rpm = Pobierz nowy pakiet .rpm i zainstaluj go nad tym, używając sudo dnf install w Fedorze lub sudo zypper install --oldpackage --allow-unsigned-rpm w openSUSE.
window-package-appimage = Pobierz nowy AppImage i użyj go zamiast tego.
window-package-flatpak = Ta kopia aktualizuje się przez Flatpak: uruchom flatpak update albo sprawdź w sklepie z oprogramowaniem.
window-keyboard-volume-up = Zwiększ głośność
window-keyboard-volume-down = Zmniejsz głośność
widget-pin-playlist = Przypnij playlistę
widget-unpin-playlist = Odepnij playlistę
widget-hide-from-sidebar = Ukryj na pasku bocznym
widget-show-in-sidebar = Pokaż na pasku bocznym
widget-pin-speed-dial = Przypnij do Posłuchaj ponownie
widget-unpin-speed-dial = Odepnij od Posłuchaj ponownie
widget-not-interested = Nie interesuje mnie
widget-show-in-folder = Pokaż w folderze
widget-delete-download = Usuń z folderu pobranych
palette-pages = Strony
palette-actions = Działania
palette-title = Paleta poleceń
palette-search = Szukaj stron, ustawień, playlist i działań
palette-search-for = Szukaj „{ $query }”
