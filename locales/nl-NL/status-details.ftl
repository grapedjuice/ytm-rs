### App interface.

status-upload-complete = Upload klaar ({ $count }). YouTube Music kan een minuut nodig hebben om de nummers te verwerken.
status-upload-failed = Upload mislukt: { $details }
status-upload-partial = Geüpload: { $count }. Mislukt: { $details }
status-upload-duplicate = { $name } (al in je uploads)
status-waiting-transfer = Wachten tot de overdracht klaar is met gelikete nummers…
status-liking-progress = Likes toevoegen: { $done } van { $total }…
status-unliking-progress = Likes verwijderen: { $done } van { $total }…
status-playlist-created = Afspeellijst gemaakt
status-new-playlist-tracks = Toegevoegd aan nieuwe afspeellijst: { $count }
status-playlist-added = Toegevoegd aan afspeellijst
status-playlist-updated = Afspeellijst bijgewerkt
status-picture-unreadable = Kan die afbeelding niet lezen. Probeer een JPEG, PNG of WebP.
status-playlist-sorted = Afspeellijst gesorteerd
status-playlist-sort-failed = Afspeellijst sorteren mislukt
status-playlist-move-failed = YouTube Music heeft de verplaatsing niet opgeslagen
status-library-saved = Opgeslagen in bibliotheek
status-library-removed = Uit bibliotheek verwijderd
status-unsubscribed = Abonnement opgezegd
status-subscribe-failed = Abonneren is mislukt
status-unsubscribe-failed = Abonnement opzeggen is mislukt
status-like-success = Likes toegevoegd: { $count }
status-like-refused = YouTube Music heeft de wijziging geweigerd. Probeer het later opnieuw.
status-refused-count = Geweigerd door YouTube Music: { $count }
status-removed-liked = Uit gelikete nummers verwijderd
status-download-batch = Nummers downloaden: { $count }
status-download-collection = Downloaden uit ‘{ $title }’: { $count }
status-download-stopped = Downloaden{ $name } gestopt. Opgeslagen: { $songs }
status-download-already = Al gedownload
status-download-name-already = ‘{ $title }’ is al gedownload
status-download-done = Gedownload{ $name }: { $songs }
status-download-already-count = { $count } al aanwezig
status-download-fail-count = { $count } konden niet worden gedownload ({ $details })
status-play-premium = ‘{ $title }’ vereist YouTube Music Premium
status-play-sign-in = Log in om ‘{ $title }’ af te spelen
status-age-restricted = heeft een leeftijdsbeperking
status-songs = { $count ->
    [one] { $count } nummer
   *[other] { $count } nummers
}
status-episodes = { $count ->
    [one] { $count } aflevering
   *[other] { $count } afleveringen
}
# { $shown } is { $count } written short: "1.2M".
status-plays = { $count ->
    [one] { $shown } weergave
   *[other] { $shown } weergaven
}
status-subscribers = { $count ->
    [one] { $shown } abonnee
   *[other] { $shown } abonnees
}
status-download-quoted-title = ‘{ $title }’
discord-view-artist = Naar artiest
discord-view-album = Naar album
status-kept-downloaded = Gedownload houden: nummers die aan deze afspeellijst worden toegevoegd, worden ook gedownload
status-not-kept-downloaded = Wordt niet meer gedownload gehouden. Nummers die al gedownload zijn, blijven
status-resumed-at = Verder waar je was gebleven, bij { $time }
status-downloads-moved = Je muziek staat nu in de map Aeri
status-downloads-moved-but = { $count ->
    [one] 1 bestand kon niet worden verplaatst en staat nog in de oude map
   *[other] { $count } bestanden konden niet worden verplaatst en staan nog in de oude map
}
status-downloads-not-moved = Je muziek kon niet worden verplaatst. Alles staat nog in de oude map.
