### Dialog titles, buttons and explanatory text.

dialog-clear-cache-title = Cache leeren?
dialog-cache-freed-size = Dadurch werden { $size } frei.
dialog-clear-history-title = Hörverlauf löschen?
dialog-clear-history-body = Jede auf diesem Computer vermerkte Wiedergabe wird gelöscht, für alle Konten. Das lässt sich nicht rückgängig machen.
dialog-clear-recognized-title = Erkannte Titel löschen?
dialog-clear-recognized-body = Die Liste der von dir erkannten Titel wird von diesem Computer gelöscht. Dies kann nicht rückgängig gemacht werden.
dialog-clear-recognized = Erkannte Titel löschen
dialog-cache-frees-space = Dadurch wird Speicherplatz frei.
dialog-delete-playlist-title = Playlist löschen?
dialog-delete-playlist = Playlist löschen
dialog-delete-upload-title = Upload löschen?
dialog-delete-upload = Upload löschen
# Before each of the listener's own audio sources is added.
dialog-add-source-title = Diese Quelle hinzufügen?
dialog-add-source = Quelle hinzufügen
# Before a theme that came by a link is downloaded. { $id }: the theme's ID in the link.
dialog-theme-link-title = Dieses Design installieren?
dialog-theme-link-body = Aeri lädt das Design { $id } aus der Design-Galerie herunter und wechselt dazu.
# { $name }: the installed theme's name.
dialog-theme-link-replace = Es ersetzt dein installiertes Design { $name }, das dieselbe ID hat.
dialog-theme-link-install = Design installieren
# A link to one of the themes Aeri comes with. { $name }: its name.
dialog-theme-switch-title = Design wechseln?
dialog-theme-switch-body = Zum mitgelieferten Design { $name } wechseln?
dialog-theme-switch = Wechseln
dialog-theme-update-title = { $name } aktualisieren?
dialog-theme-update-body = Eine neue Version dieses Designs ist verfügbar. Deine Einstellungen bleiben erhalten.
dialog-theme-update-changelog = Neuigkeiten: { $text }
dialog-theme-updates-title = Design-Updates
dialog-theme-update = Aktualisieren
dialog-theme-update-all = Alle aktualisieren
dialog-theme-updates-later = Nicht jetzt
dialog-theme-updating = Wird aktualisiert…
dialog-theme-updated = Aktualisiert
# { $name }: what the source calls itself. { $host }: the host name in its address.
dialog-add-source-body = { $name } ({ $host }) erhält Titel und Interpret der Titel, die du abspielst, derer, die als Nächstes kommen, und derer, die du herunterlädst, wenn du „Von Quellen herunterladen“ einschaltest, und kann deine IP-Adresse sehen oder die deines Proxys, falls du einen verwendest. Aeri stellt keine Quellen bereit und prüft sie nicht. Füge nur solche hinzu, denen du vertraust und die du nutzen darfst.
dialog-name = Name
dialog-my-playlist = Meine Playlist
dialog-search-playlists = Deine Playlists durchsuchen
dialog-private-desc = Privat · nur für dich sichtbar
dialog-playlist-name = Playlistname
dialog-description = Beschreibung
dialog-optional-description = Optionale Beschreibung hinzufügen
dialog-visibility = Sichtbarkeit
dialog-private = Privat
dialog-unlisted = Nicht gelistet
dialog-public = Öffentlich
dialog-visibility-prompt = Unverändert. Wähle, wer sie sehen kann.
dialog-turn-off = Ausschalten
dialog-stop-collaboration = Zusammenarbeit beenden?
dialog-stop-collaboration-desc = Mitwirkende werden aus der Playlist entfernt. Ihre Titel bleiben erhalten.
dialog-collaboration-allow = Mitwirkende können Titel hinzufügen.
dialog-collaboration-allow-private = Mitwirkende können Titel hinzufügen. Die private Playlist wird auf „Nicht gelistet“ umgestellt.
dialog-new-collaborators = Neue Mitwirkende zulassen
dialog-new-collaborators-desc = Schalte das aus, damit niemand mehr über den Link beitreten kann.
dialog-copy-invite = Einladungslink kopieren
dialog-invite-copied = Einladungslink kopiert. Wer ihn öffnet, kann Titel hinzufügen.
dialog-invite-instructions = Sende den Link an die Personen, die du einladen möchtest. Sie treten über YouTube Music bei.
dialog-invites-off = Neue Mitwirkende können nicht beitreten. Aktiviere „Neue Mitwirkende zulassen“ für einen Einladungslink.
dialog-collaborators = Mitwirkende
dialog-no-collaborators = Noch niemand ist beigetreten.
dialog-no-credits = YouTube Music hat für diesen Titel keine Credits. Nur Titel haben sie, keine Videos.
dialog-credits-failed = Credits konnten nicht geladen werden.
dialog-delete-playlist-body = „{ $title }“ wird aus deiner YouTube-Music-Mediathek entfernt. Das lässt sich nicht rückgängig machen.
dialog-delete-upload-body = „{ $title }“ wird aus deinen YouTube-Music-Uploads gelöscht. Das lässt sich nicht rückgängig machen.
dialog-download-count = Herunterladen ({ $count })
dialog-edit-playlist = Playlist bearbeiten
dialog-picture = Bild
dialog-change-picture = Bild ändern
dialog-remove-picture = Entfernen
dialog-download-body = Noch { $count } Titel herunterzuladen. Downloads laufen im Hintergrund und beginnen mit dem aktuellen Titel.
dialog-download-collection-body = Aus „{ $title }“ sind noch { $count } Titel herunterzuladen. Downloads laufen im Hintergrund und beginnen mit dem aktuellen Titel.
dialog-add-duplicates-title = Schon in der Playlist
dialog-add-duplicates-some = Einige dieser Titel sind schon in „{ $title }“. Trotzdem hinzufügen?
dialog-add-duplicates-body =
    { $count ->
        [one] „{ $songs }“ ist schon in „{ $title }“. Trotzdem hinzufügen?
       *[other] { $more ->
            [0] Diese { $count } Titel sind schon in „{ $title }“: { $songs }. Trotzdem hinzufügen?
           *[other] Diese { $count } Titel sind schon in „{ $title }“: { $songs } und { $more } weitere. Trotzdem hinzufügen?
        }
    }
dialog-add-anyway = Trotzdem hinzufügen
dialog-skip-duplicates = Duplikate überspringen
dialog-lyrics-title = Liedtext suchen
dialog-lyrics-field-title = Titel
dialog-lyrics-hint-title = Titelname
dialog-lyrics-field-artist = Interpret
dialog-lyrics-hint-artist = Interpretenname
dialog-lyrics-field-album = Album
dialog-lyrics-hint-album = Optional
dialog-lyrics-field-duration = Dauer
dialog-lyrics-hint-duration = z. B. 3:45
dialog-lyrics-search = Suchen
dialog-lyrics-import = Datei importieren…
dialog-lyrics-searching = Suche läuft…
dialog-lyrics-no-results = Kein Liedtext gefunden. Passe Titel oder Interpret an oder importiere eine Datei.
dialog-lyrics-import-empty = Diese Datei enthält keinen verwendbaren Liedtext.
dialog-lyrics-import-failed = Datei konnte nicht gelesen werden: { $error }
dialog-lyrics-import-too-large = Diese Datei ist zu groß für Liedtexte (über { $limit } MB).
dialog-lyrics-import-not-utf8 = Diese Datei ist kein UTF-8- oder UTF-16-Text und kann daher nicht als Liedtext gelesen werden.
dialog-lyrics-search-failed = Die Liedtextdienste waren nicht erreichbar. Prüfe deine Verbindung und versuch es erneut.
dialog-lyrics-file-filter = Liedtexte
lyrics-source-local-file = Lokale Datei
dialog-lyrics-lines =
    { $count ->
        [one] { $count } Zeile
       *[other] { $count } Zeilen
    }
dialog-export-playlist = Playlist exportieren
dialog-export-csv = Als CSV speichern…
dialog-export-json = Als JSON speichern…
dialog-export-extension = Verwende für dieses Format die Dateiendung .{ $extension }.

dialog-move-downloads-title = ytm-rs heißt jetzt Aeri
dialog-move-downloads-body = Deine heruntergeladene Musik liegt im alten Ordner. In den neuen verschieben?
dialog-move-downloads-from = Alter Ordner
dialog-move-downloads-to = Neuer Ordner
dialog-move-downloads = Nach Aeri verschieben
dialog-move-downloads-keep = Alten Ordner behalten
dialog-move-downloads-moving = Deine Musik wird verschoben…
dialog-pair-phone-title = Handy koppeln
dialog-pair-phone-body = Öffne auf deinem Handy Einstellungen › Computer und gib diesen Code ein. Er ist zwei Minuten gültig.
dialog-pair-phone-left = Noch { $time }
dialog-pair-phone-out = Dieser Code ist abgelaufen.
dialog-pair-phone-new = Neuer Code
dialog-pair-phone-address =
    { $count ->
        [one] Wenn dein Handy diesen Computer nicht auflistet, gib dort diese Adresse ein: { $address }
       *[other] Wenn dein Handy diesen Computer nicht auflistet, gib dort eine dieser Adressen ein: { $address }
    }
dialog-pair-phone-firewall = Wenn sich dein Telefon nicht verbinden kann, blockiert möglicherweise die Firewall dieses Computers die Verbindung. Erlaube TCP-Port { $port } aus deinem Netzwerk.
