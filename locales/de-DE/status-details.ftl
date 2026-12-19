### App interface.

status-upload-complete = Upload abgeschlossen ({ $count }). Die Verarbeitung durch YouTube Music kann eine Minute dauern.
status-upload-failed = Upload fehlgeschlagen: { $details }
status-upload-partial = Hochgeladen: { $count }. Fehlgeschlagen: { $details }
status-upload-duplicate = { $name } (bereits in deinen Uploads)
status-waiting-transfer = Warte auf die Übertragung zu den gelikten Titeln…
status-liking-progress = Likes werden gesetzt: { $done } von { $total }…
status-unliking-progress = Likes werden entfernt: { $done } von { $total }…
status-playlist-created = Playlist erstellt
status-new-playlist-tracks = Zur neuen Playlist hinzugefügt: { $count }
status-playlist-added = Zur Playlist hinzugefügt
status-playlist-updated = Playlist aktualisiert
status-picture-unreadable = Das Bild konnte nicht gelesen werden. Versuche ein JPEG, PNG oder WebP.
status-playlist-sorted = Playlist sortiert
status-playlist-sort-failed = Playlist konnte nicht sortiert werden
status-playlist-move-failed = YouTube Music hat die Verschiebung nicht übernommen
status-library-saved = In der Mediathek gespeichert
status-library-removed = Aus der Mediathek entfernt
status-unsubscribed = Abo beendet
status-subscribe-failed = Abonnieren fehlgeschlagen
status-unsubscribe-failed = Abo konnte nicht beendet werden
status-like-success = Likes gesetzt: { $count }
status-like-refused = YouTube Music hat die Änderung nicht übernommen. Versuche es später erneut.
status-refused-count = Von YouTube Music abgelehnt: { $count }
status-removed-liked = Aus gelikten Titeln entfernt
status-download-batch = Lade Titel herunter: { $count }
status-download-collection = Download aus „{ $title }“: { $count }
status-download-stopped = Download{ $name } gestoppt. Gespeichert: { $songs }
status-download-already = Bereits heruntergeladen
status-download-name-already = „{ $title }“ ist bereits heruntergeladen
status-download-done = Heruntergeladen{ $name }: { $songs }
status-download-already-count = { $count } bereits vorhanden
status-download-fail-count = { $count } konnten nicht heruntergeladen werden ({ $details })
status-play-premium = „{ $title }“ erfordert YouTube Music Premium
status-play-sign-in = Melde dich an, um „{ $title }“ abzuspielen
status-age-restricted = altersbeschränkt
status-songs = { $count } Titel
status-episodes = { $count ->
    [one] { $count } Folge
   *[other] { $count } Folgen
}
# { $shown } is { $count } written short: "1.2M".
status-plays = { $count ->
    [one] { $shown } Wiedergabe
   *[other] { $shown } Wiedergaben
}
status-subscribers = { $count ->
    [one] { $shown } Abonnent
   *[other] { $shown } Abonnenten
}
status-download-quoted-title = „{ $title }“
discord-view-artist = Zum Interpreten
discord-view-album = Zum Album
status-kept-downloaded = Heruntergeladen behalten: Titel, die zu dieser Playlist kommen, werden auch heruntergeladen
status-not-kept-downloaded = Wird nicht mehr heruntergeladen behalten. Bereits heruntergeladene Titel bleiben
status-resumed-at = Es geht weiter, wo du warst, bei { $time }
status-downloads-moved = Deine Musik liegt jetzt im Aeri-Ordner
status-downloads-moved-but = { $count ->
    [one] 1 Datei konnte nicht verschoben werden und liegt weiterhin im alten Ordner
   *[other] { $count } Dateien konnten nicht verschoben werden und liegen weiterhin im alten Ordner
}
status-downloads-not-moved = Deine Musik konnte nicht verschoben werden. Sie liegt weiterhin im alten Ordner.
