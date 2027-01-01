### App interface.

window-update-ready = Update klaar

ui-off = Uit
ui-none = Geen
ui-loud = Luid
ui-normal = Normaal
ui-quiet = Stil
ui-crossfeed-light = Licht
ui-crossfeed-medium = Middel
ui-crossfeed-strong = Sterk
ui-mode-light = Licht
ui-mode-dark = Donker
ui-system = Systeem
ui-theme = Thema
ui-from-file = Uit bestand
ui-automatic = Automatisch
window-system-titlebar = Van het systeem
window-app-titlebar = Van Aeri
window-minimize = Minimaliseren
window-maximize = Maximaliseren
# macOS menu bar: the app menu's item that opens Settings, the Window menu and its Close.
window-mac-settings = Instellingen…
window-mac-window = Venster
window-mac-close = Sluiten
window-restore = Vorig formaat
window-tray-hide = Aeri verbergen
window-tray-show = Aeri tonen
window-quit = Afsluiten
window-startup-error-title = Aeri kon niet openen
window-startup-error-log = Details zijn geschreven naar { $path }.
window-update-available = Update beschikbaar
window-release-available = Aeri { $version } is uit
window-update-to = Herstart om bij te werken naar Aeri { $version }
window-release-notes-github = Volledige releaseopmerkingen op GitHub
window-current-version = De versie die je gebruikt.
window-loading-notes = Releaseopmerkingen laden…
window-later = Later
window-updated = Bijgewerkt naar { $version }
window-what-changed = Dit is er veranderd.
# Last in the card shown after updating, for the changes it leaves out.
window-more-changes = { $count ->
    [one] + { $count } andere wijziging
   *[other] + { $count } andere wijzigingen
}
window-dismiss = Sluiten
window-all-notes = Alle opmerkingen bekijken
window-got-it = Begrepen
window-installed-when-closed = Versie { $version } is klaar. De installatie begint als je de app sluit.
window-notes-status = Je gebruikt versie { $version }. { $step }
window-package-instructions = Download het nieuwe pakket en installeer het met sudo pacman -U.
window-package-download = Download en open het nieuwe .deb-bestand om het te installeren.
window-package-rpm = Download het nieuwe .rpm en installeer het over dit pakket heen, met sudo dnf install op Fedora of sudo zypper install --oldpackage --allow-unsigned-rpm op openSUSE.
window-package-appimage = Download de nieuwe AppImage en gebruik die in plaats van deze.
window-package-flatpak = Deze versie wordt bijgewerkt via Flatpak: voer flatpak update uit of kijk in je softwarewinkel.
window-keyboard-volume-up = Volume verhogen
window-keyboard-volume-down = Volume verlagen
widget-pin-playlist = Afspeellijst vastmaken
widget-unpin-playlist = Afspeellijst losmaken
widget-hide-from-sidebar = Verbergen in zijbalk
widget-show-in-sidebar = Tonen in zijbalk
widget-pin-speed-dial = Vastmaken aan Opnieuw luisteren
widget-unpin-speed-dial = Losmaken van Opnieuw luisteren
widget-not-interested = Niet geïnteresseerd
widget-show-in-folder = Tonen in map
widget-delete-download = Verwijderen uit de downloadmap
palette-pages = Pagina’s
palette-actions = Acties
palette-title = Opdrachtenpalet
palette-search = Zoek pagina’s, instellingen, afspeellijsten en acties
palette-search-for = Zoek naar ‘{ $query }’
