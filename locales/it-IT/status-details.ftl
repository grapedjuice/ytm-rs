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
status-added-playlists =
    { $count ->
        [one] Aggiunto alla playlist
       *[other] Aggiunto a { $count } playlist
    }
status-removed-playlists =
    { $count ->
        [one] Rimosso dalla playlist
       *[other] Rimosso da { $count } playlist
    }
status-saved-to = Salvato in { $playlist }
status-playlist-updated = Playlist aggiornata
status-playlists-updated = Playlist aggiornate
status-picture-unreadable = Impossibile leggere quell’immagine. Prova con JPEG, PNG o WebP.
status-playlist-sorted = Playlist ordinata
status-playlist-sort-failed = Impossibile ordinare la playlist
status-playlist-move-failed = YouTube Music non ha salvato lo spostamento
status-library-saved = Salvato nella raccolta
status-library-removed = Rimosso dalla raccolta
status-speed-dial-pinned = Fissato in Ascolta di nuovo
status-speed-dial-unpinned = Sbloccato da Ascolta di nuovo
status-not-interested = Rimosso dalla Home
status-artist-hidden = { $name } è nascosto. Puoi ripristinarlo in Impostazioni › Contenuti e classificazioni.
status-hidden-from-sidebar = Nascosto dalla barra laterale. Mostralo di nuovo dal suo menu in Raccolta › Playlist.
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
status-upload-premium = i brani caricati richiedono YouTube Music Premium in questa app per ora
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
status-monthly-audience = { $count ->
    [one] { $shown } ascoltatore mensile
   *[other] { $shown } ascoltatori mensili
    }
status-download-quoted-title = «{ $title }»
discord-view-artist = Vai all’artista
discord-view-album = Vai all’album
status-kept-downloaded = Tenuta scaricata: i brani aggiunti a questa playlist vengono scaricati anche loro
status-not-kept-downloaded = Non è più tenuta scaricata. I brani già scaricati restano
status-kept-cleaned-up = { $count ->
    [one] Eliminato 1 brano uscito da una playlist tenuta
   *[other] Eliminati { $count } brani usciti dalle playlist tenute
    }
status-resumed-at = Riprendi da dove avevi lasciato, a { $time }
status-settings-exported = Impostazioni esportate
status-settings-export-failed = Impossibile esportare le impostazioni: { $error }
status-settings-imported = Impostazioni importate. Riavvio…
status-settings-not-a-settings-file = Non è un file di impostazioni di questa app, oppure è danneggiato. Non è stato cambiato nulla.
status-settings-from-newer-app = Quelle impostazioni sono di una versione più recente dell’app. Aggiornala prima. Non è stato cambiato nulla.
status-settings-file-empty = Quel file di impostazioni non contiene impostazioni. Non è stato cambiato nulla.
status-settings-file-unreadable = Impossibile leggere quel file. Non è stato cambiato nulla.
status-settings-bad-value = Quel file di impostazioni ha un valore che l’app non può usare per «{ $setting }». Non è stato cambiato nulla.

status-downloads-moved = La tua musica ora è nella cartella Aeri
status-downloads-moved-but = { $count ->
    [one] Non è stato possibile spostare 1 file, che è ancora nella vecchia cartella
   *[other] Non è stato possibile spostare { $count } file, che sono ancora nella vecchia cartella
}
status-downloads-not-moved = Non è stato possibile spostare la tua musica. È ancora nella vecchia cartella.
