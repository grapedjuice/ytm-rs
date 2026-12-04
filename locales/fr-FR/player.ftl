### The player: the bar along the bottom, now playing and the mini player.

# For screen readers, on the time beside the progress line ("0:36 / 1:27"), which a
# click switches to the time left ("-0:51 / 1:27") and back. { $time } is the time as shown.
player-time-show-left = { $time }. Afficher le temps restant
player-time-show-length = { $time }. Afficher la durée du titre
# For screen readers, a song marked E: { $title } is its title.
player-song-explicit = { $title }, Explicite

# From the interface-wide catalog (#228).
player-full-screen = Plein écran
player-exit-full-screen = Quitter le plein écran
player-pip = Image dans l’image
player-with-shortcut = { $action } ({ $key })
player-fit-video = Ajuster à l’écran
player-fill-video = Remplir l’écran
player-comments = Commentaires
player-related = Similaires
player-loading-related = Chargement des titres similaires…
player-no-related = Aucun titre similaire pour ce morceau
player-related-load-failed = Impossible de charger la musique similaire
player-no-lyrics = Pas de paroles pour ce titre
player-video-lyrics = Les paroles sont synchronisées avec le titre audio. Passez à Titre.
player-loading-lyrics = Chargement des paroles…
player-resume-autoscroll = Reprendre le défilement automatique
player-lyrics-unsynced = Ces paroles ne sont pas synchronisées
# A lyric line's right-click menu, and the notices after.
player-copy-lyric-line = Copier la ligne
player-copy-lyrics = Copier les paroles
player-lyric-line-copied = Ligne copiée
player-lyrics-copied = Paroles copiées
player-sync-syllable = Synchronisé par syllabe
player-sync-word = Synchronisé par mot
player-sync-line = Synchronisé par ligne
player-sync-none = Non synchronisé
player-lyrics-source = Source des paroles
player-only-lyrics-source = Source des paroles · une seule disponible
player-lyrics-source-name = Source des paroles : { $name }
player-lyrics-original-retimed = Recalées sur l’original
player-lyrics-from-unison = Paroles d’Unison
player-lyrics-submitted-by = proposées par { $name }
# Under the lyrics, who wrote the song.
player-lyrics-written-by = Écrit par { $name }
# { $names } is all but the last of them, between commas.
player-lyrics-written-by-several = Écrit par { $names } et { $last }
player-timing = Synchronisation
player-lyrics-later = Retarder les paroles (+0,1 s)
player-lyrics-earlier = Avancer les paroles (−0,1 s)
player-timing-reset = Décalage des paroles. Double-cliquez pour le réinitialiser.
player-translation-language = Traduction · { $language }
player-nothing-playing = Aucune lecture en cours
player-full-window = Fenêtre complète
player-more = Plus
player-less = Moins
player-volume-level = Volume { $percent } %
player-speed-pitch-details = { $name } · { $details }
player-pitch-semitones = { $count ->
    [one] { $pitch } demi-ton
   *[other] { $pitch } demi-tons
}
player-reverb-amount = Réverbération { $percent }%
player-playing-playlist = Lecture depuis la playlist
player-playing-album = Lecture depuis l’album
player-playing-artist = Lecture depuis la page de l’artiste
player-playing-podcast = Lecture depuis le podcast
player-shuffle-on = Activer la lecture aléatoire
player-shuffle-off = Désactiver la lecture aléatoire
player-repeat-off = Désactiver la répétition
player-repeat-all = Tout répéter
player-repeat-one = Répéter ce titre
player-hide-queue = Masquer la file d’attente
player-show-queue = Afficher la file d’attente
player-play-item = Lire { $title }
player-pause-item = Mettre { $title } en pause
player-next-song = Titre suivant
player-previous-song = Titre précédent
player-added-by = Ajouté par { $name }
player-play-next = Lire ensuite
player-start-radio = Lancer la radio
player-go-to-album = Aller à l’album
player-go-to-artist = Aller à l’artiste
player-sleep-timer = Minuteur de veille
player-sleep-off = Désactivé
player-sleep-minutes = { $minutes } min
player-sleep-song-end = Fin du titre
