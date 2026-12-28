### App interface.

window-update-ready = Mise à jour prête

ui-off = Désactivé
ui-none = Aucun
ui-loud = Fort
ui-normal = Normal
ui-quiet = Faible
ui-crossfeed-light = Faible
ui-crossfeed-medium = Moyen
ui-crossfeed-strong = Fort
ui-mode-light = Clair
ui-mode-dark = Sombre
ui-system = Système
ui-theme = Thème
ui-from-file = Depuis un fichier
ui-automatic = Automatique
window-system-titlebar = Du système
window-app-titlebar = D’Aeri
window-minimize = Réduire
window-maximize = Agrandir
# macOS menu bar: the app menu's item that opens Settings, the Window menu and its Close.
window-mac-settings = Paramètres…
window-mac-window = Fenêtre
window-mac-close = Fermer
window-restore = Restaurer
window-tray-hide = Masquer Aeri
window-tray-show = Afficher Aeri
window-quit = Quitter
window-startup-error-title = Aeri n’a pas pu s’ouvrir
window-startup-error-log = Les détails ont été écrits dans { $path }.
window-update-available = Mise à jour disponible
window-release-available = Aeri { $version } est disponible
window-update-to = Redémarrez pour passer à Aeri { $version }
window-release-notes-github = Notes de version complètes sur GitHub
window-current-version = Votre version actuelle.
window-loading-notes = Chargement des notes de version…
window-later = Plus tard
window-updated = Mise à jour vers { $version }
window-what-changed = Voici les changements.
# Last in the card shown after updating, for the changes it leaves out.
window-more-changes = { $count ->
    [one] + { $count } autre modification
   *[other] + { $count } autres modifications
}
window-dismiss = Fermer
window-all-notes = Afficher toutes les notes
window-got-it = Compris
window-installed-when-closed = La version { $version } est prête. Elle s’installera à la fermeture de l’application.
window-notes-status = Vous utilisez la version { $version }. { $step }
window-package-instructions = Téléchargez le nouveau paquet et installez-le avec sudo pacman -U.
window-package-download = Téléchargez le nouveau .deb et ouvrez-le pour l’installer.
window-package-rpm = Téléchargez le nouveau .rpm et installez-le par-dessus celui-ci, avec sudo dnf install sur Fedora ou sudo zypper install --oldpackage --allow-unsigned-rpm sur openSUSE.
window-package-appimage = Téléchargez le nouvel AppImage et utilisez-le à la place de celui-ci.
window-package-flatpak = Cette copie se met à jour via Flatpak : lancez flatpak update, ou regardez dans votre logithèque.
window-keyboard-volume-up = Augmenter le volume
window-keyboard-volume-down = Baisser le volume
widget-pin-playlist = Épingler la playlist
widget-unpin-playlist = Désépingler la playlist
widget-hide-from-sidebar = Masquer de la barre latérale
widget-show-in-sidebar = Afficher dans la barre latérale
widget-pin-speed-dial = Épingler dans Réécouter
widget-unpin-speed-dial = Désépingler de Réécouter
widget-not-interested = Pas intéressé
widget-show-in-folder = Afficher dans le dossier
widget-delete-download = Supprimer du dossier de téléchargements
palette-pages = Pages
palette-actions = Actions
palette-title = Palette de commandes
palette-search = Rechercher des pages, paramètres, playlists et actions
palette-search-for = Rechercher « { $query } »
