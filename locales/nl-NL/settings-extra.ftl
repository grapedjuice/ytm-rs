### Options and descriptions used in Settings.

extra-renderer-desc = Gebruikt { $api } (wgpu) in plaats van OpenGL. Kost ongeveer drie keer zoveel geheugen. Probeer dit bij weergaveproblemen met OpenGL. Als { $api } niet start, schakelt de app terug.
extra-channel-release-desc = Stabiele versies zijn voor dagelijks gebruik. Nachtelijke builds zijn experimenteel en kunnen fouten bevatten.
extra-theme-accessible-name = Thema: { $name }
extra-built-in = Ingebouwd
extra-theme-author = door { $name }
extra-theme-source = Van { $source }
extra-system-shortcuts = Globale sneltoetsen
extra-system-shortcuts-desc = Werken ook met een andere app vooraan of met het venster geminimaliseerd of in het systeemvak.
extra-shortcut-failed = Sneltoets kon niet worden opgeslagen
extra-shortcut-missing = Geen toets gedetecteerd. Een andere app gebruikt deze sneltoets mogelijk al. Probeer een andere.
extra-shortcut-hold = Houd ook { $keys } ingedrukt om typen in andere apps niet te onderscheppen.
extra-shortcut-occupied = Al toegewezen aan ‘{ $command }’.
extra-shortcut-press = Druk op de nieuwe sneltoets.
extra-shortcut-wait = Wachten op een toets
extra-shortcuts-wayland = Wayland laat geen toetsdetectie op de achtergrond toe. Gebruik de mediatoetsen van je desktop voor Aeri.
extra-shortcuts-blocked = Het systeem liet Aeri geen sneltoetsen instellen.
extra-unavailable-here = Hier niet beschikbaar
extra-shortcut-app-conflict = Mogelijk in gebruik door een andere app
extra-reset = Herstellen
extra-shortcut-clear = Wissen
extra-shortcuts-on = Systeembrede sneltoetsen gebruiken
extra-shortcuts-focused = Alleen als dit venster vooraan staat
extra-shortcuts-focused-desc = Als een andere app vooraan staat, krijgt die deze toetsen. Venster tonen of verbergen blijft werken.
themes-installed = Geïnstalleerd
themes-remove = Verwijderen
themes-update-available = Update beschikbaar
themes-import = Themabestand importeren
themes-community = Thema's uit de community
themes-popular = Populair
themes-new = Nieuw
themes-show-more = Meer tonen
themes-all-installed = Je hebt al deze thema's al.
themes-browse = Alle thema’s bekijken
themes-downloads =
    { $count ->
        [one] 1 download
       *[other] { $count } downloads
    }
themes-by-and-downloads = door { $name } · { $downloads }
themes-by-and-age = door { $name } · { $age }
themes-age-today = vandaag
themes-age-yesterday = gisteren
themes-age-days =
    { $count ->
        [one] { $count } dag geleden
       *[other] { $count } dagen geleden
    }
themes-age-weeks =
    { $count ->
        [one] { $count } week geleden
       *[other] { $count } weken geleden
    }
themes-age-months =
    { $count ->
        [one] { $count } maand geleden
       *[other] { $count } maanden geleden
    }
themes-age-years =
    { $count ->
        [one] { $count } jaar geleden
       *[other] { $count } jaar geleden
    }
themes-link-install = Dit thema installeren
themes-applied = Thema { $name } toegepast
themes-installed-toast = { $name } geïnstalleerd
themes-updated = { $name } is up-to-date
themes-updated-several =
    { $count ->
        [one] { $count } thema is up-to-date
       *[other] { $count } thema’s zijn up-to-date
    }
themes-update-failed = Kan { $name } niet bijwerken. { $reason }
themes-update-failed-several =
    { $count ->
        [one] Kan { $count } thema niet bijwerken. { $reason }
       *[other] Kan { $count } thema’s niet bijwerken. { $reason }
    }
themes-removed = { $name } verwijderd
themes-remove-failed = Kan { $name } niet verwijderen
themes-already-included = { $name } is al inbegrepen
themes-failed-unreachable = De themasite was niet bereikbaar. Controleer je verbinding en probeer het opnieuw.
themes-failed-no-site = Thema’s van de site installeren is nog niet beschikbaar.
themes-failed-not-found = Dat thema is niet gevonden. Het is mogelijk verwijderd.
themes-failed-newer = Dit thema vereist een nieuwere versie van Aeri.
themes-failed-invalid = Dat is geen geldig themabestand.
themes-failed-save = Kan het thema niet opslaan.
