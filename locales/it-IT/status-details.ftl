### App interface.

status-upload-complete = Caricamento completato ({ $count }). YouTube Music può impiegare un minuto per elaborare i brani.
status-upload-failed = Caricamento non riuscito: { $details }
status-upload-partial = Caricati: { $count }. Errori: { $details }
status-upload-duplicate = { $name } (già nei tuoi caricamenti)
status-waiting-transfer = In attesa che finisca il trasferimento dei «Mi piace»…
status-liking-progress = Aggiunta di «Mi piace»: { $done } su { $total }…
status-unliking-progress = Rimozione dei «Mi piace»: { $done } su { $total }…
status-playlist-created = Playlist creata
status-new-playlist-tracks = Brani aggiunti alla nuova playlist: { $count }
status-playlist-added = Aggiunto alla playlist
status-playlist-updated = Playlist aggiornata
status-picture-unreadable = Impossibile leggere quell’immagine. Prova con JPEG, PNG o WebP.
status-playlist-sorted = Playlist ordinata
status-playlist-sort-failed = Impossibile ordinare la playlist
status-playlist-move-failed = YouTube Music non ha salvato lo spostamento
status-library-saved = Salvato nella raccolta
status-library-removed = Rimosso dalla raccolta
status-unsubscribed = Iscrizione annullata
status-subscribe-failed = Impossibile iscriversi
status-unsubscribe-failed = Impossibile annullare l’iscrizione
status-like-success = «Mi piace» aggiunti: { $count }
status-like-refused = YouTube Music non ha accettato la modifica. Riprova più tardi.
status-refused-count = Rifiutati da YouTube Music: { $count }
status-removed-liked = Rimosso dai brani che ti piacciono
status-download-batch = Download di brani: { $count }
status-download-collection = Download da «{ $title }»: { $count }
status-download-stopped = Download interrotto{ $name }. Salvati: { $songs }
status-download-already = Già scaricato
status-download-name-already = «{ $title }» è già stato scaricato
status-download-done = Scaricato{ $name }: { $songs }
status-download-already-count = { $count } già presenti
status-download-fail-count = Impossibile scaricarne { $count } ({ $details })
status-play-premium = «{ $title }» richiede YouTube Music Premium
status-play-sign-in = Accedi per riprodurre «{ $title }»
status-age-restricted = ha limiti di età
status-songs = { $count ->
    [one] { $count } brano
   *[other] { $count } brani
}
status-episodes = { $count ->
    [one] { $count } episodio
   *[other] { $count } episodi
}
# { $shown } is { $count } written short: "1.2M".
status-plays = { $count ->
    [one] { $shown } riproduzione
   *[other] { $shown } riproduzioni
}
status-subscribers = { $count ->
    [one] { $shown } iscritto
   *[other] { $shown } iscritti
}
status-download-quoted-title = «{ $title }»
discord-view-artist = Vai all’artista
discord-view-album = Vai all’album
status-kept-downloaded = Tenuta scaricata: i brani aggiunti a questa playlist vengono scaricati anche loro
status-not-kept-downloaded = Non è più tenuta scaricata. I brani già scaricati restano
status-resumed-at = Riprendi da dove avevi lasciato, a { $time }
status-downloads-moved = La tua musica ora è nella cartella Aeri
status-downloads-moved-but = { $count ->
    [one] Non è stato possibile spostare 1 file, che è ancora nella vecchia cartella
   *[other] Non è stato possibile spostare { $count } file, che sono ancora nella vecchia cartella
}
status-downloads-not-moved = Non è stato possibile spostare la tua musica. È ancora nella vecchia cartella.
