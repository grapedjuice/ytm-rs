### App interface.

status-upload-complete = Importation terminée ({ $count }). YouTube Music peut prendre une minute pour traiter les titres.
status-upload-failed = Échec de l’importation : { $details }
status-upload-partial = Importés : { $count }. Échecs : { $details }
status-upload-duplicate = { $name } (déjà dans vos importations)
status-waiting-transfer = En attente de la fin du transfert des titres aimés…
status-liking-progress = Ajout de « J’aime » : { $done } sur { $total }…
status-unliking-progress = Retrait des « J’aime » : { $done } sur { $total }…
status-playlist-created = Playlist créée
status-new-playlist-tracks = Titres ajoutés à la nouvelle playlist : { $count }
status-playlist-added = Ajouté à la playlist
status-added-playlists =
    { $count ->
        [one] Ajouté à la playlist
       *[other] Ajouté à { $count } playlists
    }
status-removed-playlists =
    { $count ->
        [one] Retiré de la playlist
       *[other] Retiré de { $count } playlists
    }
status-saved-to = Enregistré dans { $playlist }
status-playlist-updated = Playlist mise à jour
status-playlists-updated = Playlists mises à jour
status-picture-unreadable = Impossible de lire cette image. Essayez un JPEG, PNG ou WebP.
status-playlist-sorted = Playlist triée
status-playlist-sort-failed = Impossible de trier la playlist
status-playlist-move-failed = YouTube Music n’a pas enregistré le déplacement
status-library-saved = Enregistré dans la bibliothèque
status-library-removed = Retiré de la bibliothèque
status-speed-dial-pinned = Épinglé dans Réécouter
status-speed-dial-unpinned = Désépinglé de Réécouter
status-not-interested = Retiré de l’accueil
status-artist-hidden = { $name } est masqué. Réaffichez-le dans Paramètres › Contenu & classifications.
status-hidden-from-sidebar = Masqué de la barre latérale. Réaffichez-le depuis son menu dans Bibliothèque › Playlists.
status-unsubscribed = Abonnement annulé
status-subscribe-failed = Impossible de s’abonner
status-unsubscribe-failed = Impossible d’annuler l’abonnement
status-like-success = « J’aime » ajoutés : { $count }
status-like-refused = YouTube Music n’a pas accepté la modification. Réessayez dans un instant.
status-refused-count = Refusés par YouTube Music : { $count }
status-removed-liked = Retiré des titres aimés
status-download-batch = Téléchargement de titres : { $count }
status-download-collection = Téléchargements depuis « { $title } » : { $count }
status-download-stopped = Téléchargement{ $name } arrêté : { $songs } enregistrés
status-download-already = Déjà téléchargé
status-download-name-already = « { $title } » est déjà téléchargé
status-download-done = Téléchargé{ $name } : { $songs }
status-download-already-count = { $count } déjà présents
status-download-fail-count = { $count } n’ont pas pu être téléchargés ({ $details })
status-play-premium = « { $title } » nécessite YouTube Music Premium
status-play-sign-in = Connectez-vous pour lire « { $title } »
status-age-restricted = soumis à une limite d’âge
status-upload-premium = les titres importés nécessitent YouTube Music Premium dans cette application pour l’instant
status-songs = { $count ->
    [one] { $count } titre
   *[other] { $count } titres
}
status-episodes = { $count ->
    [one] { $count } épisode
   *[other] { $count } épisodes
}
# { $shown } is { $count } written short: "1.2M".
status-plays = { $count ->
    [one] { $shown } lecture
   *[other] { $shown } lectures
}
status-subscribers = { $count ->
    [one] { $shown } abonné
   *[other] { $shown } abonnés
}
status-monthly-audience = { $count ->
    [one] { $shown } auditeur mensuel
   *[other] { $shown } auditeurs mensuels
    }
status-download-quoted-title = « { $title } »
discord-view-artist = Aller à l’artiste
discord-view-album = Aller à l’album
status-kept-downloaded = Conservée téléchargée : les titres ajoutés à cette playlist sont aussi téléchargés
status-not-kept-downloaded = N’est plus conservée téléchargée. Les titres déjà téléchargés restent
status-kept-cleaned-up = { $count ->
    [one] 1 titre supprimé, il a quitté une playlist conservée
   *[other] { $count } titres supprimés, ils ont quitté des playlists conservées
    }
status-resumed-at = Reprise là où vous vous étiez arrêté, à { $time }
status-settings-exported = Paramètres exportés
status-settings-export-failed = Impossible d’exporter les paramètres : { $error }
status-settings-imported = Paramètres importés. Redémarrage…
status-settings-not-a-settings-file = Ce n’est pas un fichier de paramètres de cette application, ou il est endommagé. Rien n’a été modifié.
status-settings-from-newer-app = Ces paramètres viennent d’une version plus récente de l’application. Mettez-la à jour d’abord. Rien n’a été modifié.
status-settings-file-empty = Ce fichier de paramètres ne contient aucun paramètre. Rien n’a été modifié.
status-settings-file-unreadable = Impossible de lire ce fichier. Rien n’a été modifié.
status-settings-bad-value = Ce fichier de paramètres a une valeur que l’application ne peut pas utiliser pour « { $setting } ». Rien n’a été modifié.

status-downloads-moved = Votre musique est maintenant dans le dossier Aeri
status-downloads-moved-but = { $count ->
    [one] { $count } fichier n’a pas pu être déplacé et reste dans l’ancien dossier
   *[other] { $count } fichiers n’ont pas pu être déplacés et restent dans l’ancien dossier
}
status-downloads-not-moved = Votre musique n’a pas pu être déplacée. Elle est toujours dans l’ancien dossier.
