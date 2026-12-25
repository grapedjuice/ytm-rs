### Status messages and notifications.

status-link-copied = Lien copié
status-starting-playback = Démarrage de la lecture…
status-playing-next = Sera lu ensuite
status-added-queue = Ajouté à la file d’attente
# In the system's list of what keeps the computer awake, while music plays.
status-keeping-awake = Lecture de musique
status-removed-queue = Retiré de la file d’attente
status-cleared-queue = File d’attente vidée
status-removed-playlist = Retiré de la playlist
status-not-added-duplicates =
    { $count ->
        [one] Non ajouté : déjà dans « { $title } »
       *[other] Rien n’a été ajouté : certains de ces titres sont déjà dans « { $title } »
    }
status-playlist-deleted = Playlist supprimée
status-added-liked = Ajouté aux titres aimés
status-sign-in-like = Connectez-vous pour aimer des titres
status-sign-in-rate = Connectez-vous pour évaluer des titres
status-sign-in-edit = Connectez-vous pour modifier vos playlists
status-sign-in-create = Connectez-vous pour créer des playlists
status-sign-in-save = Connectez-vous pour enregistrer dans la bibliothèque
status-sign-in-subscribe = Connectez-vous pour vous abonner
status-sign-in-upload = Connectez-vous pour importer de la musique
status-upload-formats = YouTube Music accepte uniquement les fichiers MP3, M4A, FLAC, OGG et WMA
status-uploading = Importation en cours : { $count }
status-liking = Ajout de « J’aime » : { $count }…
status-downloading = Téléchargement de « { $title } »
status-downloaded = « { $title } » téléchargé
status-playlist-exported = « { $title } » exportée
status-export-repeated-page = YouTube Music a renvoyé deux fois la même page de cette playlist, elle n’a donc pas été exportée. Réessayez plus tard.
status-deleted = « { $title } » supprimé
status-playlist-loading = Cette playlist est toujours en cours de chargement. Réessayez dans un instant.
status-playlist-reload = YouTube Music n’a pas indiqué la position des titres. Rechargez la playlist et réessayez.
status-song-sound-forgotten =
    { $count ->
        [one] Son propre de ce titre oublié
       *[other] Son propre de { $count } titres oublié
    }
status-queue-changed = La file d’attente a changé. L’action ne peut plus être annulée.
status-video-unavailable = Impossible d’afficher cette vidéo
status-upload-deleted = Supprimé de vos titres importés
status-disliked = Avis négatif enregistré
status-dislike-failed = Impossible d’enregistrer l’avis négatif
status-undisliked = Avis négatif retiré
status-undislike-failed = Impossible de retirer l’avis négatif
status-unlike-failed = Impossible de retirer le « J’aime »
status-explicit-skipped = Titre explicite ignoré
status-no-clean-tracks = Aucun titre sans contenu explicite à lire
status-signed-in = Connecté
status-signed-out = Déconnecté
status-switched-channel = Passage à { $name }
status-skipped-track = « { $title } » ignoré : { $reason }
status-track-failed = Impossible de lire « { $title } » : { $reason }
status-track-from-device = « { $title } » repris depuis votre autre appareil. Appuyez sur Lecture pour continuer.
status-track-disconnected = Connexion perdue pendant « { $title } ». Appuyez sur Lecture pour reprendre.
