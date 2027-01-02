### Options and descriptions used in Settings.

extra-renderer-desc = Verwendet { $api } (wgpu) statt OpenGL. Benötigt etwa dreimal so viel Speicher. Probiere es bei Darstellungsfehlern mit OpenGL. Startet { $api } nicht, nutzt die App wieder OpenGL.
extra-channel-release-desc = Stabile Versionen sind für den Alltag. Nightly-Builds sind experimentell und können Fehler haben.
extra-theme-accessible-name = Design: { $name }
extra-built-in = Integriert
extra-theme-author = von { $name }
extra-theme-source = Quelle: { $source }
extra-system-shortcuts = Globale Tastenkürzel
extra-system-shortcuts-desc = Funktionieren bei anderen Apps im Vordergrund und bei minimiertem Fenster oder im Infobereich.
extra-shortcut-failed = Tastenkürzel konnte nicht gespeichert werden
extra-shortcut-missing = Kein Tastendruck erkannt. Möglicherweise nutzt eine andere App das Kürzel. Probiere ein anderes.
extra-shortcut-hold = Halte auch { $keys } gedrückt, damit Eingaben anderer Apps nicht abgefangen werden.
extra-shortcut-occupied = Bereits „{ $command }“ zugewiesen.
extra-shortcut-press = Drücke das neue Tastenkürzel.
extra-shortcut-wait = Warte auf eine Taste
extra-shortcuts-wayland = Wayland lässt Apps keine Tasten im Hintergrund erfassen. Nutze die Medientasten des Desktops für Aeri.
extra-shortcuts-blocked = Das System hat Aeri das Einrichten von Kürzeln verweigert.
extra-unavailable-here = Hier nicht verfügbar
extra-shortcut-app-conflict = Möglicherweise von einer anderen App belegt
extra-reset = Zurücksetzen
extra-shortcut-clear = Leeren
extra-shortcuts-on = Systemweite Tastenkürzel verwenden
extra-shortcuts-focused = Nur wenn dieses Fenster im Vordergrund ist
extra-shortcuts-focused-desc = Ist eine andere App im Vordergrund, erhält sie diese Tasten. Fenster anzeigen oder ausblenden funktioniert weiterhin.
themes-installed = Installiert
themes-remove = Entfernen
themes-update-available = Update verfügbar
themes-import = Designdatei importieren
themes-community = Designs aus der Community
themes-popular = Beliebt
themes-new = Neu
themes-show-more = Mehr anzeigen
themes-all-installed = Du hast diese alle bereits.
themes-browse = Alle Designs durchsuchen
themes-downloads =
    { $count ->
        [one] 1 Download
       *[other] { $count } Downloads
    }
themes-by-and-downloads = von { $name } · { $downloads }
themes-by-and-age = von { $name } · { $age }
themes-age-today = heute
themes-age-yesterday = gestern
themes-age-days =
    { $count ->
        [one] vor { $count } Tag
       *[other] vor { $count } Tagen
    }
themes-age-weeks =
    { $count ->
        [one] vor { $count } Woche
       *[other] vor { $count } Wochen
    }
themes-age-months =
    { $count ->
        [one] vor { $count } Monat
       *[other] vor { $count } Monaten
    }
themes-age-years =
    { $count ->
        [one] vor { $count } Jahr
       *[other] vor { $count } Jahren
    }
themes-link-install = Dieses Design installieren
themes-applied = Design { $name } angewendet
themes-installed-toast = { $name } installiert
themes-updated = { $name } ist aktuell
themes-updated-several =
    { $count ->
        [one] { $count } Design ist aktuell
       *[other] { $count } Designs sind aktuell
    }
themes-update-failed = { $name } konnte nicht aktualisiert werden. { $reason }
themes-update-failed-several =
    { $count ->
        [one] { $count } Design konnte nicht aktualisiert werden. { $reason }
       *[other] { $count } Designs konnten nicht aktualisiert werden. { $reason }
    }
themes-removed = { $name } entfernt
themes-remove-failed = { $name } konnte nicht entfernt werden
themes-already-included = { $name } ist bereits enthalten
themes-failed-unreachable = Die Design-Website war nicht erreichbar. Prüfe deine Verbindung und versuch es erneut.
themes-failed-no-site = Designs von der Website zu installieren ist noch nicht verfügbar.
themes-failed-not-found = Dieses Design wurde nicht gefunden. Es wurde möglicherweise entfernt.
themes-failed-newer = Dieses Design benötigt eine neuere Version von Aeri.
themes-failed-invalid = Das ist keine gültige Designdatei.
themes-failed-save = Das Design konnte nicht gespeichert werden.
