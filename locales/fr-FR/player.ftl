### The player: the bar along the bottom, now playing and the mini player.

# For screen readers, on the time beside the progress line ("0:36 / 1:27"), which a
# click switches to the time left ("-0:51 / 1:27") and back. { $time } is the time as shown.
player-time-show-left = { $time }. Afficher le temps restant
player-time-show-length = { $time }. Afficher la durée du titre
# For screen readers, a song marked E: { $title } is its title.
player-song-explicit = { $title }, Explicite
player-live = EN DIRECT

# From the interface-wide catalog (#228).
player-full-screen = Plein écran
player-exit-full-screen = Quitter le plein écran
player-pip = Image dans l’image
player-with-shortcut = { $action } ({ $key })
player-fit-video = Ajuster à l’écran
player-fill-video = Remplir l’écran
player-comments = Commentaires
player-likes = J’aime · { $shown }
# YouTube's graph of the parts of a song people play again, shown over the progress line.
player-most-replayed = Les plus réécoutés
# The time tip over the progress line, at that graph's highest part. { $time } is like 0:58.
player-most-replayed-at = Les plus réécoutés · { $time }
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
player-bass-amount = Basses +{ $percent }%
player-vibe-slowed = Slowed
player-vibe-daycore = Daycore
player-vibe-nightcore = Nightcore
player-vibe-sped-up = Sped up
player-sound-saved = Enregistré pour ce titre
player-remember-song = Mémoriser pour ce titre
player-playing-playlist = Lecture depuis la playlist
player-playing-album = Lecture depuis l’album
player-playing-artist = Lecture depuis la page de l’artiste
player-playing-podcast = Lecture depuis le podcast
player-playing-library = Lecture depuis la bibliothèque
player-playing-search = Lecture depuis la recherche
player-playing-radio = Lecture depuis la radio
player-playing-from = Lecture depuis
player-reshuffle = Remélanger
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
player-search-lyrics = Rechercher des paroles…
player-reset-lyrics = Revenir aux paroles automatiques
np-look-theme = Pochette
np-look-record = Vinyle
np-look-poster = Affiche
np-look-words = Paroles seules
np-look-previous = Apparence précédente
np-look-next = Apparence suivante
# Sing: turns the singer down so you can sing along
sing = Chanter
sing-tip = Chanter avec le titre : baisser la voix
sing-unavailable = Chanter n’est pas disponible pour les podcasts, les directs ou les titres sans durée connue
sing-intro = Chanter baisse la voix pour que vous puissiez chanter avec n’importe quel titre.
sing-download = Il faut un téléchargement unique de { $size }.
sing-local = Cela s’exécute sur cet ordinateur : rien n’est envoyé ailleurs.
sing-off-idle = Rien ne s’exécute tant que c’est désactivé.
sing-install = Télécharger
sing-downloading = Téléchargement de { $done } sur { $total }
sing-cancel = Annuler
sing-install-failed = Le téléchargement ne s’est pas terminé : { $error }
sing-damaged = Certains fichiers de Chanter sont endommagés. Téléchargez-les à nouveau pour les réparer.
sing-turn-on = Activer
sing-turn-off = Désactiver
sing-reset = Réinitialiser
sing-vocals = Voix
sing-preparing = Préparation des voix…
sing-full = Voix complètes : rien n’est en cours.
sing-failed = Chanter s’est arrêté : { $error }
sing-out-of-step = Les voix ne correspondaient pas à ce titre, il est donc lu tel quel.
sing-jam = Vous seul entendez ceci, pas les autres dans la session.
sing-model = Quelles voix
sing-model-all = Toutes les voix
sing-model-lead = Voix principale seulement
sing-model-all-desc = Retire toutes les voix, y compris les chœurs.
sing-model-lead-desc = Garde les chœurs et les harmonies. Une voix principale doublée ou superposée peut rester.
