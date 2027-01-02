### Settings: the page's categories, sections, rows and their descriptions.
###
### Each line is a message: its id, then `=`, then the text. Translate the text only.
### Keep { $name }-style variables as they are; they can go anywhere in the sentence.
### The descriptions under a setting say what it does in a sentence or two; buttons and
### row titles have less room, so keep those short.

## The page and its categories

settings-playback = Lecture
settings-lyrics = Paroles
settings-appearance = Apparence
settings-connections = Connexions
settings-account = Compte
settings-general = Général
settings-keyboard-shortcuts = Raccourcis clavier
settings-about = À propos
settings-content-and-ratings = Contenu & classifications
settings-advanced = Avancé
# The headings the categories are grouped under, down the side.
settings-group-listening = Écoute
settings-group-look = Apparence
settings-group-accounts = Comptes
settings-group-app = Application
settings-group-more = Plus
settings-section-text = Texte et taille
settings-section-layout = Disposition
settings-section-motion = Mouvement
settings-section-between-songs = Entre les titres
settings-section-translation = Traduction et romanisation
# Above the settings a search finds, where a category's name goes otherwise.
settings-search-results = Résultats de recherche
# Sections: what's shown (Content & ratings), and light or dark and the accent (Themes).
settings-content = Contenu
settings-colours = Couleurs
settings-no-match = Aucun réglage ne correspond à « { $query } »
settings-title = Paramètres
settings-search-box = Rechercher
settings-clear = Effacer
# A button above the settings, there while one changed here waits for the next start.
settings-restart-to-apply = Redémarrer pour appliquer

## Account

settings-signed-in-desc = Connecté avec Google. L’accueil, la bibliothèque et les « J’aime » proviennent de ce compte. Les identifiants sont chiffrés dans le Gestionnaire d’identification Windows.
settings-signed-in-desc-system = Connecté avec Google. L’accueil, la bibliothèque et les « J’aime » proviennent de ce compte. Les identifiants sont dans le trousseau du système ou, s’il ne peut pas être utilisé, dans un fichier que vous seul pouvez lire.
settings-sign-out = Se déconnecter
settings-channel = Chaîne
settings-channel-desc = Votre compte Google et chaque chaîne YouTube qu’il gère ont leur propre bibliothèque, leurs « J’aime », leur historique et leurs recommandations.
settings-not-signed-in = Non connecté
settings-not-signed-in-desc = Connectez-vous pour retrouver votre accueil, votre bibliothèque et vos « J’aime ».
settings-sign-in-with-google = Se connecter avec Google
settings-sign-in-finish = Terminez la connexion dans la fenêtre qui s’est ouverte.
settings-sign-in-with-cookies = Se connecter avec des cookies
settings-sign-in-with-cookies-desc = Collez l’en-tête Cookie de youtube.com ou music.youtube.com depuis votre navigateur.
settings-paste-cookies = Coller les cookies
settings-open-in-browser = Ouvrir dans le navigateur
settings-cookie-instructions = Connectez-vous sur youtube.com ou music.youtube.com dans une fenêtre de navigation privée et ouvrez les outils de développement (F12, ou ⌥⌘I sur un Mac). Sous Réseau, rechargez la page, cliquez sur une requête et copiez son en-tête Cookie. Fermez ensuite la fenêtre privée sans vous déconnecter, pour que le navigateur cesse d’utiliser cette connexion.
settings-cookie-hint = En-tête Cookie (SAPISID=…; SID=…)
settings-sign-in = Se connecter
settings-no-channel = { $name } (aucune chaîne)
settings-another-channel = Autre chaîne
settings-channel-not-during-transfer = Indisponible pendant un transfert
settings-switching = Changement en cours…
settings-music-premium = Mon compte dispose de YouTube Music Premium
settings-music-premium-desc = Activez cette option si les titres mettent du temps à démarrer avec Music Premium. Ils démarrent via le lecteur intégré plus rapide, et si YouTube en refuse un, il est lu normalement.

## Playback

settings-autoplay = Lecture automatique
settings-autoplay-desc = Continue à lire des titres similaires à la fin de la file d’attente.
settings-autoplay-from = Lecture automatique depuis
settings-autoplay-from-desc = Radio joue des titres dans le même style. Similaires ajoute un titre à la fois depuis « Vous aimerez aussi », pour une musique plus variée.
settings-pick-up-queue = Reprendre la file d’attente d’autres appareils
settings-pick-up-queue-desc = Lorsque rien ne lit ici, récupérer la file d’attente lue en dernier sur votre téléphone ou ailleurs, en pause. Nécessite Premium.
settings-resume-on-open = Reprendre la lecture à l’ouverture de l’application
settings-resume-on-open-desc = Reprend le dernier titre là où vous l’avez laissé, y compris lorsque l’application démarre dans la zone de notification à la connexion.
settings-shuffle-mode = Mode de lecture aléatoire
settings-shuffle-mode-desc = « Équilibré » répartit les artistes et les albums dans toute la file d’attente. « Hasard total » mélange simplement les titres, sans espacer les artistes.
settings-shuffle-mode-balanced = Équilibré
settings-shuffle-mode-random = Hasard total
settings-shuffle-unplayed-albums = Mélanger seulement les titres d’album non lus
settings-shuffle-unplayed-albums-desc = Lorsque vous activez la lecture aléatoire pendant un album, seuls les titres qui n’ont pas encore commencé dans cette file sont mélangés ensuite.
settings-smart-shuffle = Lecture aléatoire intelligente
settings-smart-shuffle-desc = Permet de passer en lecture aléatoire intelligente, qui intercale des titres similaires à un intervalle défini. Désactivée, elle retire les recommandations et laisse le bouton à 2 états.
settings-shuffle-off = Lecture aléatoire désactivée
settings-shuffle-tip-off = Lecture aléatoire désactivée (cliquer pour activer)
settings-shuffle-tip-off-menu = Cliquer pour aléatoire · Clic droit pour les options
settings-shuffle-tip-on = Lecture aléatoire activée (cliquer pour désactiver)
settings-shuffle-tip-on-smart = Lecture aléatoire activée (cliquer pour Lecture aléatoire intelligente)
settings-shuffle-tip-smart = Lecture aléatoire intelligente activée (cliquer pour désactiver)
settings-smart-shuffle-interval = Intervalle de l’aléatoire intelligent
settings-smart-shuffle-interval-desc = Nombre de titres de la file lus avant d’insérer un titre recommandé (par défaut : 3).
settings-smart-shuffle-interval-songs =
    { $count ->
        [one] { $count } titre
       *[other] { $count } titres
    }
settings-gapless-playback = Lecture sans coupure
settings-gapless-playback-desc = Enchaîne les titres sans pause, pour les albums et les lives qui se suivent.
settings-crossfade-songs = Fondu enchaîné
settings-crossfade-songs-desc = Mélange la fin de chaque titre avec le début du suivant.
settings-crossfade-length = Durée du fondu
settings-crossfade-style = Style du fondu
settings-crossfade-style-desc = Mélange à un rythme constant, adoucit le début et la fin du fondu, ou bascule les basses vers le milieu.
settings-crossfade-linear = Linéaire
settings-crossfade-smooth = Doux
settings-crossfade-bass-swap = Échange des basses
settings-crossfade-when-skipping = Fondu en passant au titre suivant
settings-crossfade-when-skipping-desc = Applique aussi le fondu en passant au titre suivant. Le retour en arrière et la sélection d’un titre restent immédiats.
settings-skip-silence = Ignorer le silence de la fin
settings-skip-silence-desc = Si un titre se tait quelques secondes dans sa seconde moitié, on passe au suivant. Les longues fins silencieuses et les pistes cachées après elles sont sautées.
settings-keep-screen-on = Garder l’écran allumé pendant la lecture de musique
settings-keep-screen-on-desc = Pendant la lecture d’un titre, l’application demande au système de garder l’écran allumé, comme pour un clip vidéo. Dans tous les cas, la musique empêche l’ordinateur de se mettre en veille.
settings-double-click-play = Double-cliquer pour lire les titres
settings-double-click-play-desc = Un simple clic met en surbrillance la ligne d’un titre sans passer en mode sélection ; double-cliquez (ou cliquez sur l’icône de lecture de la pochette) pour le lire. Ctrl-clic, Maj-clic ou Sélectionner permettent toujours de choisir des lignes.
settings-queue-up-next = Lire ensuite les titres ajoutés à la file d’attente
settings-queue-up-next-desc = Place les titres ajoutés à la file d’attente avant la suite de la playlist et de la lecture automatique, dans l’ordre où vous les ajoutez. Si l’option est désactivée, ils sont placés avant le prochain titre de la lecture automatique, ou à la fin s’il n’y en a pas.
settings-keep-queued-on-play = Conserver la file en lançant autre chose
settings-keep-queued-on-play-desc = Garde les titres ajoutés via Lire ensuite ou Ajouter à la file avant la nouvelle playlist, l’album ou le titre au lieu de les effacer.
settings-hide-disconnected-outputs = Masquer les sorties audio indisponibles
settings-hide-disconnected-outputs-desc = Masque les sorties audio HDMI et DisplayPort déconnectées sans écran branché.
settings-hide-explicit-songs = Masquer les titres explicites
settings-hide-explicit-songs-desc = Retire les titres marqués E des listes, de la recherche, de la file d’attente et de la lecture automatique. Un titre en cours se termine normalement.
settings-hidden-artists = Artistes masqués
settings-hidden-artists-none = Aucun artiste masqué. Pour en masquer un, utilisez Masquer l’artiste sur sa page ou dans le menu d’un titre.
settings-hidden-songs = Titres masqués
settings-hidden-songs-none = Aucun titre masqué. Pour en masquer un, utilisez Masquer le titre dans son menu.
settings-personal-search = Résultats de recherche personnalisés
settings-personal-search-desc = YouTube Music classe les titres, les vidéos et le meilleur résultat pour votre compte. Désactivé, ils apparaissent comme hors connexion, ce qui trouve souvent mieux les titres exacts.
settings-playlist-suggestions = Titres suggérés dans les playlists
settings-playlist-suggestions-desc = Sous vos propres playlists, les titres que YouTube Music leur suggère, chacun avec un bouton pour l’ajouter.
settings-show-podcasts = Afficher les podcasts
settings-show-podcasts-desc = Affiche les émissions et épisodes dans les résultats, ajoute un filtre Podcasts à l’accueil et montre vos podcasts enregistrés dans la bibliothèque.
settings-show-comments = Afficher les commentaires
settings-show-comments-desc = Ajoute l’onglet Commentaires à la lecture en cours, à côté de À suivre et Paroles. Lisez les commentaires populaires ou récents et leurs réponses. Connectez-vous pour commenter, répondre et aimer.
settings-use-youtubes-restricted-mode = Utiliser le mode restreint de YouTube
settings-use-youtubes-restricted-mode-desc = YouTube masque aussi les autres contenus qu’il juge réservés à un public averti. S’applique aux pages chargées à partir de maintenant.

## Song ratings

settings-song-ratings = Évaluations des titres
settings-ratings-player-button = Bouton « Je n’aime pas » dans le lecteur
settings-ratings-player-button-desc = Affiche le pouce vers le bas à côté du cœur.
settings-ratings-list-icons = Icônes d’évaluation dans les listes
settings-ratings-list-icons-desc = Affiche les évaluations à côté de la durée. Survolez un titre sans évaluation pour afficher « J’aime ».
settings-ratings-dim-disliked = Estomper les titres non aimés
settings-ratings-dim-disliked-desc = Affiche les titres non aimés dans des couleurs atténuées dans les listes.
settings-ratings-skip-disliked = Passer au titre suivant après un avis négatif
settings-ratings-skip-disliked-desc = Passe au titre suivant après confirmation par YouTube Music. En écoute collective, les invités suivent la lecture de l’hôte.
settings-ratings-dislike-notices = Notifications d’avis négatif
settings-ratings-dislike-notices-desc = Affiche un message lorsqu’un avis négatif est enregistré ou retiré.
settings-ratings-unlike-notices = Notifications de retrait d’un « J’aime »
settings-ratings-unlike-notices-desc = Propose d’annuler avant d’envoyer le retrait à YouTube Music.
settings-ratings-safe-likes = Protéger les « J’aime »
settings-ratings-safe-likes-desc = Maintenez le bouton « J’aime » enfoncé pour retirer l’évaluation.
settings-ratings-hold-to-remove = Maintenir pour retirer le « J’aime »

## Sound

settings-sound = Son
settings-volume-normalization = Normalisation du volume
settings-logarithmic-volume = Volume logarithmique
settings-logarithmic-volume-desc = Adapte le curseur à la perception de l’oreille et donne plus de place aux faibles volumes.
settings-volume-step = Pas du volume
settings-volume-step-desc = De combien un cran de la molette, ou Monter / baisser le volume, déplace le volume.
settings-fade-when-pausing = Fondu sonore lors de la pause
settings-fade-when-pausing-desc = Diminue progressivement le volume à la pause et le rétablit à la reprise, en 0,2 seconde. Si cette option est désactivée, la lecture s'arrête et reprend immédiatement.
settings-high-quality-audio = Audio haute qualité
settings-high-quality-audio-desc = 256 kbit/s au lieu de 128 kbit/s avec YouTube Premium. S’applique à partir du titre suivant.
settings-output-device = Lire sur
settings-output-device-desc = Où la musique est lue : les haut-parleurs ou le casque de cet ordinateur, ou une enceinte de votre réseau (avec Chercher des enceintes sur votre réseau activé). Un choix qui n’est pas là laisse la place au périphérique par défaut de Windows jusqu’à son retour.
settings-output-device-desc-system = Où la musique est lue : les haut-parleurs ou le casque de cet ordinateur, ou une enceinte de votre réseau (avec Chercher des enceintes sur votre réseau activé). Un choix qui n’est pas là laisse la place au périphérique par défaut du système jusqu’à son retour.
settings-pinned-devices = Périphériques épinglés
settings-pinned-devices-desc = Épingle deux cartes son ; le raccourci clavier bascule la lecture entre elles. Définissez le raccourci dans Paramètres › Raccourcis clavier.
settings-pin-a = Épingler A
settings-pin-b = Épingler B
settings-pin-none = Rien d’épinglé
settings-this-computer = Cet ordinateur
settings-on-your-network = Sur votre réseau
settings-playing-on = Lecture sur { $name }
# The player bar's "Play on" button, with speakers picked that aren't playing (not found yet, or let go of while nothing plays).
settings-play-on-picked = Lire sur : { $name }
settings-connecting-to = Connexion à { $name }…
settings-couldnt-play-on = Impossible de lire sur { $name } : lecture sur cet ordinateur
settings-windows-default = Par défaut (Windows)
settings-system-default = Par défaut (système)
settings-not-connected = { $name } (non connecté)
settings-normalization-off-desc = Les titres sont lus au volume d’origine. Normal les égalise tous, Fort les égalise à un niveau plus élevé, et Faible à un niveau plus faible.
settings-normalization-loud-desc = Les titres sont lus au même niveau, plus élevé, 3 dB au-dessus de Normal : les plus forts sont moins atténués, et les plus faibles sont amplifiés jusqu’à 6 dB.
settings-normalization-normal-desc = Les titres ont le même volume. Les plus forts sont atténués, comme sur YouTube Music, et les plus faibles sont amplifiés jusqu’à 6 dB.
settings-normalization-quiet-desc = Les titres ont le même volume, à un niveau plus faible. Les titres forts sont davantage atténués, et les plus faibles ont rarement besoin d’être amplifiés.
# After the level's description, while a song plays: what normalization does to it. { $db } is a number of decibels, such as 3.2.
settings-normalization-song-no-figure = Ce titre : aucune donnée d’intensité sonore de YouTube, il est donc lu tel quel.
settings-normalization-song-level = Ce titre : déjà au bon niveau.
settings-normalization-song-up = Ce titre : augmenté de { $db } dB.
settings-normalization-song-down = Ce titre : abaissé de { $db } dB.
settings-headphone-crossfeed = Mélange des canaux au casque
settings-headphone-crossfeed-desc = Envoie un peu des basses du canal opposé à chaque oreille, comme avec des enceintes devant vous. Les mixages très latéralisés sont ainsi plus agréables au casque.
settings-mono-audio = Audio mono
settings-mono-audio-desc = Diffuse les deux canaux dans chaque oreille, par exemple avec un seul écouteur ou une audition d’un seul côté.
settings-balance = Balance
settings-balance-desc = Déplace le son vers la gauche ou la droite à volume global constant. Un côté monte à mesure que l’autre baisse.
settings-centre = Centre

## Equalizer

settings-equalizer = Égaliseur
settings-equalizer-desc = Ajuste le son des basses profondes aux aigus. Seule votre écoute change. Les téléchargements et le son des autres participants restent inchangés.
settings-preset = Préréglage
settings-custom = Personnalisé
settings-equalizer-preset = Préréglage de l’égaliseur
# The equalizer's presets.
settings-eq-flat = Plat
settings-eq-bass-boost = Basses renforcées
settings-eq-treble-boost = Aigus renforcés
settings-eq-vocal = Voix
settings-eq-rock = Rock
settings-eq-pop = Pop
settings-eq-electronic = Électronique
settings-eq-acoustic = Acoustique
settings-eq-classical = Classique
settings-eq-late-night = Nuit
# Not shown: words a search in Settings finds the equalizer by.
settings-equalizer-search-words = égaliseur bandes graves médiums aigus fréquence
settings-prevent-clipping = Éviter l’écrêtage
settings-prevent-clipping-desc = Réduit le niveau général en fonction de l’amplification des bandes pour limiter la distorsion des titres forts.
settings-0-db = 0 dB

## Speed and effects

settings-playback-speed = Vitesse et effets
settings-playback-speed-desc = Lit les titres plus vite ou plus lentement, dans une autre tonalité, avec de la réverbération ou plus de basses, aussi depuis un bouton de la barre de lecture. Les paroles restent synchronisées. Revient à la normale à chaque démarrage d’Aeri, sauf pour les titres mémorisés.
settings-speed = Vitesse
settings-podcast-speed = Vitesse des podcasts
settings-podcast-speed-desc = Les épisodes de podcast sont lus à cette vitesse, qui reste enregistrée au redémarrage d’Aeri. La vitesse de la barre de lecture la modifie pendant un épisode.
settings-keep-pitch = Garder la hauteur
settings-keep-pitch-desc = Plus vite ou plus lentement sans monter ni descendre. Désactivé, la hauteur suit la vitesse, comme un disque.
settings-transpose = Transposer
settings-transpose-desc = Plus aigu ou plus grave par demi-tons, à la même vitesse. 12 correspond à une octave.
settings-reverb = Réverbération
settings-reverb-desc = Les titres sonnent comme s’ils étaient joués dans une pièce ou une salle. Vous seul l’entendez : les téléchargements ne l’incluent pas.
settings-reverb-room-size = Taille de la pièce
settings-reverb-room = Pièce
settings-reverb-hall = Salle
settings-reverb-big-hall = Grande salle
settings-bass-desc = Renforce les graves, en plus de l’égaliseur. Vous seul l’entendez : les téléchargements ne changent pas.
settings-playback-speed-jam-note = En écoute collective, la vitesse redevient normale pour que tout le monde entende le même titre.
settings-playback-speed-phone-note = La lecture se fait sur votre téléphone, à sa propre vitesse et sans ces effets. Ils reviennent quand la musique est lue sur cet ordinateur.
settings-remembered-songs = Titres mémorisés
settings-remembered-eq = Égaliseur : { $preset }
settings-remembered-forget = Oublier
settings-remembered-forget-all = Tout oublier
settings-remembered-count =
    { $count ->
        [one] { $count } titre
       *[other] { $count } titres
    }
settings-sources = Sources
settings-sources-empty = Ajoutez votre propre source audio, et les titres sont lus depuis elle lorsqu’elle les a. Aeri ne fournit aucune source.
settings-sources-note = Interrogées dans cet ordre, avant YouTube Music. Les changements s’appliquent à partir du titre suivant.
settings-sources-downloads = Télécharger depuis les sources
settings-sources-downloads-desc = Les titres que vous téléchargez viennent de vos sources lorsqu’elles les ont. Le fichier d’origine est conservé sauf si les téléchargements sont réglés sur MP3. Les fichiers sans perte peuvent être dix fois plus volumineux ou plus, y compris les titres téléchargés automatiquement.
settings-source-address = Adresse de la source
settings-source-add = Ajouter
settings-source-kept-note = L’adresse est conservée dans le Gestionnaire d’identification Windows ou, s’il ne peut pas être utilisé, dans un fichier que vous seul pouvez lire.
settings-source-kept-note-system = L’adresse est conservée dans le trousseau du système ou, s’il ne peut pas être utilisé, dans un fichier que vous seul pouvez lire.
# { $name }: what the source calls itself. { $host }: the host name in its address.
settings-source-added = { $name } ({ $host }) ajouté.
# Under the source address, when it can't be added.
settings-source-bad-address = Ce n’est pas une adresse qu’une source peut avoir.
settings-source-insecure = Utilisez une adresse https://. Le http:// simple ne fonctionne que sur cet ordinateur ou votre réseau domestique.
settings-source-unreachable = Impossible de se connecter à cette adresse. Elle est peut-être hors service, ou bloquée par votre réseau ou votre fournisseur d’accès.
settings-source-not-a-source = Cette adresse n’a pas répondu comme le fait une source.
settings-source-no-search = Cette source ne peut pas rechercher de titres, elle ne peut donc pas être utilisée.
settings-source-declined = Cette source n’accepte pas les requêtes d’Aeri.
settings-source-already-added = Cette source est déjà dans votre liste.
settings-source-save-failed = Impossible d’enregistrer vos sources : { $error }
settings-source-answered = Cette source a répondu.

## Music videos

settings-music-videos = Clips musicaux
settings-songs-not-videos = Privilégier les titres audio
settings-songs-not-videos-desc = Si YouTube Music dispose de l’enregistrement d’album, il remplace le clip officiel, sans ses intros, interludes ni montages exclusifs. Les entrées des listes restent les mêmes.
settings-show-music-videos = Afficher les clips musicaux
settings-show-music-videos-desc = Les clips sont lus avec leur image, leur propre son et sans paroles. Si l’option est désactivée et que les titres audio sont privilégiés, seuls les clips conservent le bouton Titre / Vidéo dans la lecture en cours.
settings-video-quality = Qualité vidéo
settings-video-quality-desc = Les clips utilisent cette résolution ou la plus proche disponible en dessous. Le 1080p demande environ trois fois plus de ressources que le 720p, ce qui peut ralentir les ordinateurs modestes.
settings-ambient-light = Éclairage ambiant
settings-ambient-light-desc = Éclaire le pourtour de la lecture en cours aux couleurs du clip.
settings-animated-covers = Pochettes animées
settings-animated-covers-desc = Anime certaines pochettes dans la lecture en cours si Apple Music fournit un clip. La recherche envoie le titre et l’artiste de chaque morceau à Apple Music.
settings-hide-videos-in-search = Masquer les vidéos dans la recherche
settings-hide-videos-in-search-desc = Affiche uniquement les titres, albums, artistes et playlists dans les résultats.
settings-home-music-videos = Afficher les clips sur l’accueil
settings-home-music-videos-desc = Inclure les rangées de clips et les vidéos dans votre fil d’accueil au lieu de les masquer.
settings-widescreen-home-videos = Vignettes larges sur l’accueil
settings-widescreen-home-videos-desc = Afficher les clips sur l’accueil en 16:9 au lieu de les recadrer en carrés.
settings-skip-non-music-parts = Ignorer les passages sans musique
settings-skip-non-music-parts-desc = Saute les dialogues, interludes et passages sponsorisés signalés dans les clips par la communauté SponsorBlock. Les versions d’album n’en contiennent pas.

## Lyrics

settings-romanization = Romanisation
settings-romanization-desc = Transcrit en caractères latins le japonais, le coréen, le chinois, le cyrillique et d’autres écritures. La transcription suit les paroles si la source fournit la synchronisation.
settings-skip-romanization = Ne pas romaniser ces langues
settings-skip-romanization-desc = Conserve l’écriture d’origine pour ces langues, même lorsque la source des paroles n’en indique aucune. La traduction fonctionne toujours.
settings-roman-only = Paroles romanisées seulement
settings-roman-only-desc = Afficher la romanisation à la place de chaque ligne. Garder l’original lorsqu’aucune romanisation n’est disponible.
settings-translation = Traduction
settings-translation-desc = La traduction fournie avec les paroles est prioritaire. À défaut, Unison traduit le texte, ou Google si Unison ne le peut pas.
settings-translate-into = Traduire en
settings-translate-fallback = Langue de traduction de secours
settings-translate-fallback-desc = Utilisée lorsque les paroles du titre sont déjà dans la langue de traduction principale.
settings-translate-fallback-none = Aucune
settings-skip-translation = Ne pas traduire ces langues
settings-skip-translation-desc = Conserve les paroles d’origine dans ces langues. La romanisation fonctionne toujours.
settings-lyrics-look = Style des paroles
settings-lyrics-look-desc = Les paroles d’un autre thème installé, pendant que le reste de l’app garde les vôtres.
settings-text-size = Taille du texte
settings-text-size-desc = Agrandit ou réduit les paroles par rapport à la taille définie par le thème.
settings-larger = Plus grand
settings-smaller = Plus petit
settings-line-weight = Graisse du texte
settings-line-weight-desc = À quel point les paroles sont grasses, à la place de celles du thème.
settings-theme-default = Celui du thème
settings-lyrics-font = Police des paroles
settings-lyrics-font-desc = Pour les lignes de paroles seulement. La romanisation et la traduction gardent la police de l’application.
settings-lyrics-font-app = Police de l’app
settings-weight-light = Fine
settings-weight-regular = Normale
settings-weight-medium = Moyenne
settings-weight-semibold = Demi-gras
settings-weight-bold = Grasse
settings-weight-extra-bold = Extra-grasse
settings-translation-size = Taille de la traduction
settings-translation-size-desc = Agrandit ou réduit les lignes traduites et romanisées à côté des paroles. 100 % est celui du thème.
settings-quick-line-changes = Changement rapide de ligne
settings-quick-line-changes-desc = La ligne suivante se met rapidement en place, comme dans Better Lyrics. Si l’option est désactivée, chaque thème utilise sa propre vitesse.
settings-lyrics-full-frame-rate = Paroles à la fréquence de l’écran
settings-lyrics-full-frame-rate-desc = Anime les paroles synchronisées à la fréquence de l’écran, par exemple à 144 i/s sur un écran 144 Hz au lieu de 60 i/s. Le rendu est plus fluide et sollicite davantage le processeur et le circuit graphique.

## Lyrics timing

settings-lyrics-timing = Synchronisation des paroles
settings-timing-offset = Décalage
settings-timing-offset-desc = Retarde (+) ou avance (−) toutes les paroles.
settings-word-synced-trim = Ajustement par mot
settings-word-synced-trim-desc = Décalage supplémentaire pour les paroles synchronisées par syllabe ou par mot.
settings-line-synced-trim = Ajustement par ligne
settings-line-synced-trim-desc = Décalage supplémentaire pour les paroles synchronisées par ligne.
settings-later = Plus tard
settings-earlier = Plus tôt

## Lyrics sources

settings-netease-source-desc = Recherche le titre sur NetEase Cloud Music par titre, artiste et durée. Très bon pour les chansons chinoises, avec souvent une traduction en chinois et une romanisation.
settings-lyrics-sources = Sources des paroles
settings-lyrics-sources-note = Les sources sont essayées dans cet ordre. Désactivez une source pour l’ignorer. Le menu ⋯ de Lecture en cours permet d’en choisir une autre pour un titre donné.
settings-lyrics-sources-no-key = Better Lyrics, BiniLyrics, QQ Music (Portato) et KuGou (Legato) ne fonctionnent que dans les versions officielles d’Aeri. Les autres sources fonctionnent aussi ici.
settings-lower = Descendre
settings-higher = Monter

## Appearance

settings-mode-desc-windows = Pages claires ou sombres avec n’importe quel thème. Système suit le mode d’application de Windows. La lecture en cours reste sombre sur la pochette.
settings-mode-desc = Pages claires ou sombres avec n’importe quel thème. Système suit le réglage de l’ordinateur. La lecture en cours reste sombre sur la pochette.
settings-mode = Mode
settings-accent-desc-file = Utilise les couleurs d’accentuation et du texte de theme.conf, ainsi que le fond si vous le souhaitez. Le changement s’applique quelques secondes après l’enregistrement. wallust ou pywal peuvent aussi écrire ce fichier.
settings-accent-desc-windows = Utilise la couleur du thème, l’accentuation de Windows, un fichier ou une couleur de votre choix.
settings-accent-desc = Utilise la couleur du thème, d’un fichier ou de votre choix.
settings-accent-colour = Couleur d’accentuation
settings-edit-file = Modifier le fichier
settings-custom-accent-colour = Couleur d’accentuation personnalisée
settings-accent-coloured-controls = Commandes en couleur d’accentuation
settings-accent-coloured-controls-desc = Applique la couleur d’accentuation au bouton de lecture et au curseur de volume, comme à la barre de progression.
settings-always-show-seek-knob = Toujours afficher le curseur de lecture
settings-always-show-seek-knob-desc = Dans les thèmes qui en disposent, le curseur reste visible même sans survoler la barre de progression.
settings-waveform-seek-bar = Forme d’onde sur la barre de progression
settings-waveform-seek-bar-desc = Montre le volume du titre du début à la fin, au-dessus de la barre de progression dans Lecture en cours, et ailleurs quand vous survolez la barre. Elle apparaît une fois le titre téléchargé.
settings-quality-badge = Qualité à côté du titre
settings-quality-badge-desc = Affiche la pastille de qualité audio à côté du titre au lieu de l’en-tête de Lecture en cours.
settings-centered-search-bar = Barre de recherche centrée
settings-centered-search-bar-desc = Place la zone de recherche au milieu de la barre supérieure, au lieu de l’afficher à côté des boutons de navigation.
settings-artist-column = Colonne artiste dans les listes
settings-artist-column-desc = Afficher les artistes dans leur propre colonne sur les listes larges au lieu de sous le titre.
settings-playlist-track-numbers = Numéros de piste dans les playlists
settings-playlist-track-numbers-desc = Affiche le numéro de position de chaque titre à gauche de sa pochette dans les playlists.
settings-hide-covers = Masquer les pochettes
settings-hide-covers-desc = Laisse chaque pochette comme une tuile neutre sans rien télécharger, afin que l’arrière-plan et les couleurs d’accentuation viennent du thème plutôt que du titre.
settings-animated-background = Arrière-plan animé
settings-animated-background-desc = Dans les thèmes à fond animé, la pochette se déplace lentement en arrière-plan.
settings-background-speed = Vitesse du fond
settings-background-speed-desc = La vitesse à laquelle le fond dérive, dans les thèmes dont le fond bouge. 100 % est celle du thème.
settings-faster = Plus vite
settings-slower = Plus lentement
settings-background-brightness = Luminosité du fond
settings-background-brightness-desc = Éclaircit ou assombrit la pochette derrière Lecture en cours et les pages. 100 % est celle du thème.
settings-brighter = Plus clair
settings-darker = Plus sombre
settings-animation-speed = Vitesse des animations
settings-animation-speed-desc = Vitesse de déplacement et d’apparition des pages, menus et panneaux. Les paroles restent synchronisées avec le titre. 100 % correspond au thème.
settings-high-refresh = Fréquence d’affichage élevée
settings-high-refresh-desc = La lecture et les animations suivent la fréquence de votre écran, par exemple 120 images/s. Consomme plus d’énergie tant que la fenêtre est visible.
settings-smooth-scrolling = Défilement fluide
settings-smooth-scrolling-desc = Les crans de la molette glissent en douceur. Désactivé, chaque cran défile d’un coup. Les pavés tactiles défilent de la même manière dans les deux cas.
settings-always-show-scrollbars = Toujours afficher les barres de défilement
settings-always-show-scrollbars-desc = Affiche les barres de défilement même dans les thèmes qui les masquent.
settings-compact-collection-actions = Actions compactes d’en-tête de playlist
settings-compact-collection-actions-desc = Utilise des boutons icône pour Bibliothèque et Télécharger, déplace Sélectionner et Radio dans le menu, et place la recherche et Trier sur leur propre ligne au-dessus des titres.
settings-rubber-band-scrolling = Défilement élastique
settings-rubber-band-scrolling-desc = Une page dépasse son haut ou son bas puis revient. Désactivé, elle s’arrête à ses extrémités.
settings-flat-background = Fond uni
settings-flat-background-desc = Une seule couleur derrière les pages et Lecture en cours, sans pochette ni dégradé.
settings-flat-background-colour = Couleur de fond
settings-frosted-glass = Verre dépoli
settings-frosted-glass-desc = Dans les thèmes compatibles, les menus et barres flottantes floutent l’arrière-plan. Une fois l’effet désactivé, ils sont un peu plus opaques.
settings-np-playlist = Lien vers la playlist dans Lecture en cours
settings-np-playlist-desc = Lorsque À suivre est masqué, affiche la playlist dans l’en-tête. Cliquez sur son nom pour retrouver le titre en cours.
settings-classic-title-bar = Barre de titre classique
settings-classic-title-bar-desc = Des boutons de fenêtre carrés en haut à droite, au lieu d'un décrochement. Les boutons de Lecture en cours et le bouton du compte sont à côté.
settings-up-next-beside-lyrics = À suivre à côté des paroles
settings-up-next-beside-lyrics-desc = Dans Now playing, les boutons Paroles et File d’attente (et les touches L et Q) peuvent être activés ensemble, avec la file d’attente dans une colonne à côté des paroles. Demande une fenêtre large et un thème qui affiche la pochette à côté des paroles.
settings-np-look = Apparence de Lecture en cours
settings-np-look-desc = Comment Lecture en cours affiche le titre. Les points sous la pochette permettent aussi de la changer.
settings-np-rest = Estomper les commandes
settings-np-rest-desc = Dans Lecture en cours, les boutons, la barre de lecture et le pointeur de la souris s’estompent pendant la lecture lorsque rien ne bouge. Bougez la souris pour les faire réapparaître.
settings-lyrics-hide-bar = Masquer la barre de lecture avec les paroles
settings-lyrics-hide-bar-desc = Dans Lecture en cours, la barre s’escamote pendant l’affichage des paroles. Pointez le bas de la fenêtre pour la faire revenir.
settings-lyrics-hide-title = Masquer le titre et l’artiste dans les paroles
settings-lyrics-hide-title-desc = Dans Lecture en cours, la pochette s’affiche seule pendant que les paroles sont visibles.
settings-pulse-with-the-music = Pulsation au rythme de la musique
settings-pulse-with-the-music-desc = Dans les thèmes à fond animé, le décor s’agrandit au rythme de la musique.
settings-visualizer = Visualiseur
settings-visualizer-desc = Des barres en bas de Lecture en cours bougent avec la musique, dans la couleur d’accent.
settings-dim-bright-covers = Assombrir les pochettes claires
settings-dim-bright-covers-desc = Assombrit le fond des pochettes claires pour que les paroles et les titres restent lisibles. Les pochettes sombres gardent leur luminosité.
settings-font = Police
settings-font-desc = Police de toute l’application et des paroles. Vous pouvez utiliser n’importe quelle police installée, par exemple une conçue pour votre langue.
settings-themes = Thèmes
settings-themes-included-note = Chaque thème transforme l’arrière-plan, les paroles, la pochette, la barre de lecture et le reste de l’app, et tous les réglages ci-dessus fonctionnent avec chacun. Aeri inclut ces deux thèmes, et vous pouvez en installer d’autres ci-dessous.
settings-zoom = Zoom
settings-zoom-desc = Agrandit ou réduit l’interface. Ctrl + plus et Ctrl + moins font la même chose. Ctrl + 0 ramène le zoom à 100 %.
settings-window-material-desc = Applique le matériau de Windows 11 derrière les pages à la place du fond du thème.
settings-window-material-desc-needs-opengl = Applique le matériau de Windows 11 derrière les pages. Nécessite OpenGL.
settings-window-material = Matériau de la fenêtre
settings-window-material-restart-desc = Le matériau de la fenêtre changera au prochain démarrage.
settings-themes-font = Police du thème
settings-installed-on-this-pc = Installées sur cet ordinateur
settings-looking-for-fonts = Recherche des polices…

## Mini player

settings-pill-mini-player-desc = Expérimental. Les commandes de la petite pilule apparaissent au survol. Double-cliquez pour retrouver la fenêtre complète.
settings-pill-mini-player-desc-needs-opengl = Expérimental. Les commandes de la petite pilule apparaissent au survol. Nécessite OpenGL.
settings-mini-player = Mini-lecteur
settings-auto-mini-player = Mini-lecteur hors premier plan
settings-auto-mini-player-desc = Lorsque vous passez à une autre application, la fenêtre devient le mini-lecteur. Revenir à Aeri ramène la fenêtre complète ; cliquer sur le mini-lecteur le conserve.
settings-pill-mini-player = Mini-lecteur en pilule
settings-mini-autohide = Masquer les commandes automatiquement
settings-mini-scroll-action = Action de défilement
settings-mini-scroll-action-desc = Ce que fait le défilement au-dessus du mini-lecteur.
settings-mini-scroll-volume = Volume
settings-mini-scroll-seek = Parcourir le titre
settings-mini-swipe = Glisser vers un coin
settings-mini-autohide-desc = En mode paroles, la barre du haut et les commandes du lecteur se retirent, et il ne reste que les paroles. Elles reviennent quand vous pointez le mini-lecteur.
settings-mini-next-line = Afficher la ligne de paroles suivante
settings-mini-next-line-desc = Affiche la ligne suivante sous la ligne actuelle en plus discret lorsque les deux tiennent.
settings-mini-translation = Afficher les traductions des paroles
settings-mini-translation-desc = Lorsque la traduction est activée dans Paroles, afficher la traduction sous chaque ligne sur la carte ou à sa place sur la pilule.
settings-mini-pill-extended = Garder la pilule déployée en mode paroles
settings-mini-pill-extended-desc = Le mini-lecteur reste à la largeur du survol pendant l’affichage des paroles, ce qui laisse plus de place à la ligne. Le pointer affiche toujours les commandes.
settings-mini-pill-snap = Aimantation après un glissement
settings-mini-pill-snap-desc = Si vous déposez la pilule près d’un coin de l’écran ou du milieu du bord supérieur ou inférieur, elle s’y glisse. Ailleurs, elle reste où vous la posez.
settings-mini-cover-bg = Fond avec la pochette
settings-mini-cover-bg-desc = La pochette du titre remplit la carte du mini-lecteur, assombrie derrière les paroles et les commandes.
settings-mini-cover-blur = Indice de flou de la pochette
settings-mini-cover-opacity = Opacité de la pochette
settings-mini-pill-opacity = Opacité de la pilule
settings-mini-pill-opacity-desc = À quel point le fond de la pilule est opaque, et celui de la carte sans pochette. Le texte, la pochette et les boutons restent opaques.
settings-mini-scale = Échelle du mini-lecteur
settings-mini-scale-desc = Taille du texte, de la pochette et des commandes du mini-lecteur, indépendante du zoom de la fenêtre principale. Ctrl + plus / moins / 0 l’ajuste aussi lorsque le mini-lecteur est ouvert.
settings-keep-on-top = Garder au premier plan
settings-keep-on-top-desc = Le mini-lecteur reste au-dessus des autres fenêtres.
settings-mini-all-spaces = Afficher sur tous les bureaux
settings-mini-all-spaces-desc = Désactivez cette option pour garder le mini-lecteur épinglé sur un seul bureau.
settings-pill-mini-player-restart-desc = Le style du mini-lecteur changera au prochain démarrage.
settings-keep-on-top-wayland = Garder au premier plan sous Wayland
settings-keep-on-top-wayland-desc = Wayland n'autorise pas les applications à garder leur fenêtre au-dessus des autres, donc l'application s'ouvre via XWayland. Le défilement du pavé tactile n'y a pas d'inertie, et le texte peut paraître plus flou avec une mise à l'échelle fractionnaire.
settings-keep-on-top-wayland-restart-desc = La fenêtre change au prochain démarrage.

## App icon

settings-app-icon-note-linux = Change l’icône dans le menu des applications, sur la fenêtre et dans la zone de notification.
settings-app-icon-note = Change l’icône sur la fenêtre, dans la barre des tâches, la zone de notification et le menu Démarrer.
settings-app-icon-note-desktop = Le raccourci du bureau a été installé pour tous les utilisateurs, il garde donc l’icône avec laquelle il a été installé
settings-app-icon = Icône de l’application
settings-preview = Aperçu
settings-preview-desc = Aspect dans la barre des tâches et la zone de notification.
settings-app-icon-named = Icône de l’application : { $name }
# The app icons' names. "YT Music" and "Fluent" stay as they are.
settings-app-icon-classic = Classique
settings-app-icon-smile-ring = Anneau souriant
settings-app-icon-rust-gear = Engrenage Rust
settings-app-icon-waveform = Onde sonore
settings-app-icon-record = Vinyle
settings-app-icon-lit-line = Ligne lumineuse
settings-app-icon-duet = Duo
settings-app-icon-warp = Distorsion

## Connections

settings-stream-deck = Stream Deck
settings-stream-deck-desc = Autorise un module Stream Deck ou une autre application sur cet ordinateur à contrôler la lecture et à afficher les paroles.
settings-stream-deck-playlists = Gérer les playlists
settings-stream-deck-playlists-desc = Autorise un plugin Stream Deck ou un autre contrôleur à lister vos playlists et à y ajouter des titres.
settings-link-phone = Aeri sur votre téléphone
settings-link = Aeri Link
settings-link-desc = Écoutez sur cet ordinateur ou sur un téléphone associé, contrôlez l’un depuis l’autre et gardez-les synchronisés, sur votre réseau domestique.
settings-link-pair = Associer un téléphone
settings-link-pair-desc = Affiche un code à saisir sur le téléphone. Les deux appareils doivent être sur le même réseau.
settings-link-show-code = Afficher le code
settings-link-paired = { $name } est associé.
settings-link-here-now = Connecté en ce moment
settings-link-here-moment = Vu à l’instant
settings-link-here-minutes =
    { $count ->
        [one] Vu il y a { $count } minute
       *[other] Vu il y a { $count } minutes
    }
settings-link-here-hours =
    { $count ->
        [one] Vu il y a { $count } heure
       *[other] Vu il y a { $count } heures
    }
settings-link-here-days =
    { $count ->
        [one] Vu il y a { $count } jour
       *[other] Vu il y a { $count } jours
    }
settings-link-forget = Oublier
settings-link-not-forgotten = Impossible d’oublier { $name } définitivement : il reviendra au prochain démarrage d’Aeri.
settings-link-your-phone = Votre téléphone
settings-link-open-there = Ouvrez-y Aeri pour vous connecter
settings-link-reconnecting = Reconnexion…
settings-link-reconnecting-to = Reconnexion à { $name }…
settings-link-not-moved = Impossible de passer la musique sur { $name }
settings-link-not-back = Impossible de reprendre la musique depuis { $name }
settings-link-cant-play = { $name } ne peut pas lire les fichiers de cet ordinateur
settings-link-their-song = Un titre sur { $name }
settings-link-share-sources = Partager mes sources avec { $name }
settings-link-share-sources-desc = Envoie à { $name } les adresses de vos sources, avec les clés qu’elles contiennent, par la connexion chiffrée.
settings-link-share-sources-left-out =
    { $count ->
        [one] { $count } source située sur cet ordinateur n’est pas envoyée.
       *[other] { $count } sources situées sur cet ordinateur ne sont pas envoyées.
    }
settings-link-sources-added =
    { $count ->
        [one] { $count } source ajoutée depuis { $name }. Elle est activée, mais pas utilisée pour les téléchargements.
       *[other] { $count } sources ajoutées depuis { $name }. Elles sont activées, mais pas utilisées pour les téléchargements.
    }
settings-link-share-plays = Partager mon historique d’écoute avec { $name }
settings-link-share-plays-desc = Envoie vos écoutes à { $name } et reçoit les siennes via la connexion chiffrée. Désactivé tant que vous ne l’activez pas ici et sur { $name }, car deux historiques fusionnés sont difficiles à séparer.
settings-link-sync = Synchroniser maintenant
settings-link-sync-desc = Envoie aux téléphones ce qui a changé ici et demande ce qui a changé là-bas immédiatement, sans attendre.
settings-link-sync-done = Tout ce qui se synchronise a été vérifié et transmis aux téléphones.
settings-lastfm-connected = Les écoutes sont scrobblées sur le profil de { $name }.
settings-lastfm-allow = Autorisez Aeri sur la page Last.fm ouverte dans votre navigateur.
# After "Last.fm: ", when signing in wasn't allowed on that page in time.
settings-lastfm-not-allowed = Last.fm n’a pas été autorisé à temps
settings-lastfm-desc = Scrobblez vos écoutes sur votre profil Last.fm.
# When this copy of Aeri was built without a Last.fm API key, as builds from source are.
settings-lastfm-unavailable = Last.fm n’est pas disponible dans cette version d’Aeri.
# A notice when Last.fm no longer accepts the saved sign-in, for example after an update.
settings-lastfm-signed-out = Last.fm vous a déconnecté. Reconnectez-le dans Paramètres pour continuer à scrobbler.
settings-disconnect = Déconnecter
settings-connect = Connecter
settings-listenbrainz-connected = Les écoutes sont envoyées au profil de { $name }.
# When connected to a server other than listenbrainz.org. { $server } is its host name, such as "music.example.com".
settings-listenbrainz-connected-server = Les écoutes sont envoyées au profil de { $name } sur { $server }.
settings-listenbrainz-desc = Envoyez vos écoutes à votre profil ListenBrainz.
settings-user-token = Jeton utilisateur
settings-listenbrainz-token-hint = Collez votre jeton ListenBrainz
settings-listenbrainz-token-link = Obtenez votre jeton sur listenbrainz.org
# After "ListenBrainz: ", when Connect is pressed.
settings-listenbrainz-token-missing = collez d’abord votre jeton utilisateur
settings-listenbrainz-token-refused = ListenBrainz n’a pas accepté ce jeton
settings-listenbrainz-server = Serveur
settings-listenbrainz-server-hint = Laissez vide pour ListenBrainz, ou collez l’adresse API d’un autre serveur
# After "ListenBrainz: ", when the Server field isn't a web address.
settings-listenbrainz-server-invalid = le serveur doit être une adresse web, comme https://music.example.com/apis/listenbrainz/1
# After "ListenBrainz: ", when the Server address answers, but not as a ListenBrainz API.
settings-listenbrainz-not-a-server = cette adresse de serveur ne répond pas comme l’API ListenBrainz

## Language

# { $language } is the system's language, in its own name.
settings-language-system = Système ({ $language })
settings-language = Langue
settings-language-desc = Langue de l'interface. Les titres, noms et rubriques de YouTube Music utilisent la langue des informations sur les titres choisie ci-dessous.
settings-language-restart-desc = La langue changera au prochain démarrage.

## Song info: the language and country YouTube Music answers in. Separate from Language above.

settings-song-info = Informations sur les titres
settings-song-info-language = Langue des informations sur les titres
settings-song-info-language-desc = Langue des titres de chansons, noms d'artistes et d'albums et rubriques de YouTube Music, lorsqu'une traduction est disponible.
settings-song-info-country = Pays des classements et recommandations
settings-song-info-country-desc = Pays auquel correspondent les classements et les recommandations.
settings-sharing = Partage
settings-youtube-links = Copier en liens YouTube
settings-youtube-links-desc = Les liens copiés et partagés pointent vers youtube.com au lieu de music.youtube.com.
settings-hidden-home = Masqué sur l’accueil
settings-hidden-home-none = Rien n’est masqué. Pour masquer une section sur l’accueil, utilisez le ⋮ à côté de son titre.
settings-hidden-home-show = Afficher

## Window

settings-window = Fenêtre
settings-window-on-top = Garder la fenêtre au premier plan
settings-window-on-top-desc = La fenêtre principale reste au-dessus des autres. Le mini-lecteur a son propre réglage.
settings-open-on = Page au démarrage
settings-open-on-desc = Page affichée au démarrage. Les onglets de la bibliothèque nécessitent une connexion, sauf Téléchargements. Sans connexion, l’accueil s’ouvre.
settings-home = Accueil
settings-close-to-tray-desc-linux = Garde une icône dans la zone de notification. × masque la fenêtre et laisse la musique jouer. Cliquez sur l’icône pour afficher ou masquer la fenêtre, ou utilisez son menu pour l’afficher, la masquer ou quitter. Sur certains bureaux, comme GNOME, un clic ouvre le menu. La molette sur l’icône règle le volume lorsque le bureau la transmet. Un clic sur le titre dans les commandes multimédias du système réaffiche aussi la fenêtre. Ctrl+Q quitte l’application.
settings-close-to-tray-desc-macos = Garde une icône dans la barre des menus. Cliquer sur × y masque la fenêtre tout en laissant la musique jouer. Cliquez sur l’icône pour l’afficher ou la masquer, ou faites un clic droit pour masquer, afficher ou quitter. Faire défiler sur l’icône change le volume.
settings-close-to-tray-desc = Garde une icône dans la zone de notification. × masque la fenêtre et laisse la musique jouer. Cliquez sur l’icône pour afficher ou masquer la fenêtre, ou faites un clic droit pour la masquer, l’afficher ou quitter.
settings-close-to-tray = Fermer vers la zone de notification
settings-autostart = Ouvrir à la connexion
settings-autostart-desc = Démarre l’application lorsque vous vous connectez à votre ordinateur. « Dans la zone de notification » active aussi « Fermer dans la zone de notification ».
settings-autostart-off = Désactivé
settings-autostart-window = Dans une fenêtre
settings-autostart-minimized = Réduit
settings-autostart-tray = Dans la zone de notification
settings-autostart-failed = Impossible de modifier le démarrage automatique : { $error }
settings-tray-click-plays = Cliquer sur l’icône de la zone de notification pour lire ou mettre en pause
settings-tray-click-plays-desc = Un clic sur l’icône lance la lecture ou met en pause un instant plus tard, au lieu d’afficher ou de masquer la fenêtre. Un double-clic l’affiche ou la masque, tout comme un clic lorsqu’il n’y a rien à lire.
# Under Close to tray on Linux, when the desktop has no tray to put the icon in.
settings-tray-no-host = Ce bureau n’a pas de zone de notification pour l’icône. Sous GNOME, l’extension AppIndicator en ajoute une.
settings-song-notifications-desc = Affiche le titre, l’artiste et la pochette du nouveau morceau si la fenêtre est réduite, dans la zone de notification ou derrière d’autres fenêtres.
settings-song-notifications-unavailable = Nécessite l’application installée. Windows affiche uniquement les notifications des applications du menu Démarrer.
settings-song-notifications = Notifications de titre
settings-media-controls = Commandes multimédias
settings-media-controls-desc = Affiche le titre dans les commandes multimédias du système, comme la superposition que Windows affiche pour les touches multimédias et de volume. Désactivé, les touches multimédias du clavier n’atteignent plus l’application.
settings-close-to-tray-restart-desc = Sous Wayland, masquer et réafficher la fenêtre depuis la zone de notification nécessite un redémarrage. D’ici là, × réduit la fenêtre.
settings-title-bar = Barre de titre
settings-title-bar-desc = Choisit qui dessine la barre de titre et ses boutons. Le mode automatique utilise celle d’Aeri si le bureau n’en fournit pas, comme GNOME sous Wayland.
settings-title-bar-restart-desc = La barre de titre changera au prochain démarrage.
settings-collapse-sidebar = Réduire la barre latérale
settings-collapse-sidebar-desc = Affiche seulement les icônes pour les fenêtres étroites. Le bouton de menu en haut de la barre fait la même chose.
settings-draw-with = Rendu avec { $api }
settings-renderer-restart-desc = L’application utilisera le nouveau moteur de rendu au prochain démarrage.
settings-disable-rtss = Désactiver la superposition RTSS
settings-disable-rtss-desc = Demande à RivaTuner Statistics Server de ne pas afficher sa superposition FPS et matériel par-dessus cette fenêtre.
settings-settings-file = Fichier de paramètres
settings-settings-file-desc = Enregistrez vos préférences dans un fichier, ou importez-les depuis un fichier, par exemple sur un autre ordinateur. Votre connexion et votre compte n’y figurent pas, ni la fenêtre, le périphérique audio et le dossier de téléchargement de cet ordinateur. L’importation redémarre l’application.
settings-export-settings = Exporter…
settings-import-settings = Importer…
settings-export-settings-title = Exporter les paramètres
settings-import-settings-title = Importer les paramètres
settings-rtss-restart-desc = Le réglage de la superposition RTSS prend effet au prochain démarrage.

## Downloads

settings-downloads = Téléchargements
settings-downloads-note = Téléchargez des titres depuis leur menu ou des albums et playlists entiers depuis leur page. Les fichiers incluent la pochette, utilisent la meilleure qualité disponible pour votre compte et se lisent hors connexion.
settings-download-folder = Dossier de téléchargement
settings-change = Modifier
settings-open = Ouvrir
settings-download-liked = Télécharger les titres aimés
settings-download-liked-desc = Les titres que vous aimez se téléchargent tout de suite. À l’activation, et à chaque ouverture de l’app, ceux qui ne le sont pas encore aussi. Connecté seulement ; environ 4 Mo par titre.
settings-keep-downloaded-playlists = Garder les playlists téléchargées synchronisées
settings-keep-downloaded-playlists-desc = Télécharger une playlist active aussi Garder téléchargé, pour que les titres ajoutés plus tard soient aussi téléchargés. Connecté seulement.
settings-kept-cleanup = Supprimer les titres qui quittent les playlists conservées
settings-kept-cleanup-desc = Supprime le fichier d’un titre lorsqu’il quitte une playlist conservée téléchargée, ou lorsqu’il n’est plus aimé avec Télécharger les titres aimés activé. Les titres que vous avez téléchargés vous-même ou qu’une autre playlist conservée contient restent, tout comme les titres téléchargés avant l’activation.
settings-folder-per-list = Enregistrer chaque album et playlist dans son dossier
settings-folder-per-list-desc = Le téléchargement d'un album ou d'une playlist depuis sa page ou son menu enregistre les titres dans un dossier portant son nom. Les titres déjà téléchargés conservent leur emplacement.
settings-folder-per-artist = Placer les albums dans un dossier pour leur artiste
settings-folder-per-artist-desc = Avec le réglage ci-dessus activé, le dossier d’un album va dans un dossier nommé d’après son artiste. Les albums sans un seul artiste sur chaque titre, et les playlists, restent dans le dossier de téléchargements. Les albums déjà téléchargés restent où ils sont.
settings-file-lyrics = Paroles dans le fichier
settings-file-lyrics-desc = Les titres téléchargés emportent les paroles que vous voyez, pour d’autres lecteurs. Les paroles minutées sont enregistrées en LRC.
settings-file-lyrics-synced = Minutée
settings-file-lyrics-plain = Texte seul
settings-file-lyrics-off = Aucune
settings-file-format = Format de fichier
settings-file-format-desc = Pour les titres téléchargés à partir de maintenant. L'AAC se lit presque partout. L'Opus sonne un peu mieux pour la même taille, mais certains lecteurs et appareils ne le lisent pas.
settings-file-format-aac = AAC (.m4a)
settings-file-format-opus = Opus (.opus)
settings-file-format-mp3 = MP3 (converti)
settings-file-format-mp3-desc = Pour les titres téléchargés à partir de maintenant. Le MP3 se lit sur tous les lecteurs et appareils, mais il est converti depuis le flux de YouTube, il sonne donc un peu moins bien que l’AAC ou l’Opus et les fichiers sont plus volumineux.
settings-no-opus = Si un titre n'existe pas en Opus
settings-no-opus-desc = Quelques titres n'existent qu'en AAC.
settings-no-opus-aac = L'enregistrer en AAC
settings-no-opus-skip = L'ignorer
settings-opus-as-ogg = Enregistrer les téléchargements Opus en .ogg
settings-opus-as-ogg-desc = Utilise l’extension .ogg au lieu de .opus, pour une meilleure compatibilité avec les autres lecteurs. Rien n’est converti : le son, la pochette, les métadonnées et les paroles restent identiques.
settings-opus-as-ogg-prompt =
    { $count ->
        [one] Renommer aussi en .ogg { $count } fichier .opus existant ?
       *[other] Renommer aussi en .ogg { $count } fichiers .opus existants ?
    }
settings-opus-as-ogg-rename = Renommer maintenant
settings-opus-as-ogg-keep = Garder en .opus
settings-opus-as-ogg-renamed =
    { $count ->
        [one] { $count } fichier .opus renommé en .ogg.
       *[other] { $count } fichiers .opus renommés en .ogg.
    }

## Network

settings-network = Réseau
settings-backup-stream = Flux de secours en cas d'interruption
settings-backup-stream-desc = Avec une session ouverte, si YouTube interrompt un titre pour vérifier que vous n'êtes pas un robot (cela peut arriver avec un VPN), utilise un flux incluant la vidéo. Consomme plus de données.
settings-local-network = Chercher des enceintes sur votre réseau
settings-local-network-desc = Recherche les enceintes AirPlay, Chromecast et DLNA (de nombreux téléviseurs et écrans connectés en font partie) sur votre réseau pour y lire la musique. Votre pare-feu peut demander une fois l’autorisation.
settings-local-network-hint = Le pare-feu peut demander de laisser passer l’app
settings-airplay-searching = Recherche d’enceintes…
settings-speakers-searching-more = Recherche d’autres…
settings-speakers-none = Aucune enceinte trouvée
settings-backup-stream-prompt-title = Lecture interrompue
settings-backup-stream-prompt-body = YouTube a interrompu ce titre pour vérifier que vous n'êtes pas un robot. Cela peut arriver avec un VPN. Un flux de secours permet de reprendre la lecture. Il inclut la vidéo et consomme donc plus de données.
settings-backup-stream-prompt-enable = Activer et réessayer
settings-backup-stream-prompt-settings = Paramètres
settings-backup-stream-prompt-dismiss = Pas maintenant
settings-proxy = Proxy
settings-proxy-use-system = Utiliser les paramètres de Windows
settings-proxy-use-system-system = Utiliser les paramètres du système
settings-proxy-off = Aucun proxy
settings-proxy-desc = Fait passer tout le trafic d’Aeri par un proxy, notamment les titres, les paroles, la connexion et l’écoute collective.
settings-proxy-windows-uses = Windows est configuré pour utiliser { $proxy }.
settings-proxy-windows-none = Windows n’a pas de proxy configuré. Aeri se connecte directement.
settings-proxy-environment-sets = L’environnement définit { $proxy }.
settings-proxy-environment-none = Ni HTTPS_PROXY ni ALL_PROXY ne sont définis. Aeri se connecte directement.
settings-windows-proxy = Proxy de Windows
settings-system-proxy = Proxy système
settings-proxy-address = Adresse du proxy
settings-address = Adresse
settings-saved = Enregistré
settings-save = Enregistrer
settings-proxy-password-note = Si l’adresse contient un mot de passe, il est conservé dans le Gestionnaire d’identification Windows.
settings-proxy-password-note-system = Si l’adresse contient un mot de passe, il est conservé dans le trousseau du système ou, s’il ne peut pas être utilisé, dans un fichier que vous seul pouvez lire.
settings-checking = Vérification…
settings-proxy-test-desc = Vérifie que YouTube Music répond avec ce réglage.
settings-test-connection = Tester la connexion
settings-test = Tester
settings-test-working = Connexion établie. YouTube Music a répondu en { $ms } ms.
settings-test-failed = Échec de la connexion : { $error }
# Under the proxy address, when it isn't one.
settings-proxy-not-an-address = ce n’est pas une adresse de proxy, comme http://127.0.0.1:8080
settings-proxy-scheme = utilisez une adresse http:// ou socks5://
settings-proxy-no-host = l’adresse nécessite un hôte
settings-proxy-no-port = l’adresse nécessite un port, comme :8080
# After "Didn't connect: ", why the proxy didn't work. { $address } is its host and port.
settings-proxy-not-answering = rien ne répond sur { $address }. Le proxy est-il lancé ?
settings-proxy-timed-out = le proxy n’a pas répondu à temps.
settings-proxy-sign-in-refused = le proxy n’a pas accepté le nom d’utilisateur ou le mot de passe.
settings-proxy-not-found = impossible de trouver l’adresse de ce proxy.
settings-proxy-restart-desc = Le nouveau réglage du proxy sera utilisé au prochain démarrage.
settings-dns = DNS via HTTPS
settings-dns-desc = Recherche les adresses des serveurs par HTTPS au lieu du DNS du système. Ignoré quand un proxy est actif.
settings-dns-desc-macos = Recherche les adresses des serveurs par HTTPS au lieu du DNS du système. Ignoré quand un proxy est actif ; sous macOS, les fenêtres de connexion utilisent toujours le DNS du système.
settings-dns-system = Utiliser le DNS du système
settings-dns-cloudflare = Cloudflare (1.1.1.1)
settings-dns-google = Google (8.8.8.8)
settings-dns-address = URL DNS via HTTPS
settings-dns-custom-note = Adresse de n’importe quel serveur DNS via HTTPS conforme à la RFC 8484 (https://).
settings-dns-not-an-address = ce n’est pas une URL DNS via HTTPS, comme https://1.1.1.1/dns-query
settings-dns-scheme = utilisez une adresse https://
settings-dns-no-host = l’adresse doit contenir un nom d’hôte
settings-dns-restart-desc = Le nouveau réglage DNS s’appliquera au prochain démarrage.

## Storage

settings-cache-cleared = Cache vidé. { $size } libérés.
# How much the cache takes up, or a clear freed. { $size } is a number, such as 12 or 1.4.
settings-size-mb = { $size } Mo
settings-size-gb = { $size } Go
settings-size-under-mb = Moins de 1 Mo
settings-storage = Stockage
settings-clearing = Effacement…
settings-measuring = Calcul en cours…
settings-cache = Cache
settings-clear-cache = Vider le cache
settings-audio-cache = Garder les titres lus sur le disque
settings-audio-cache-desc = Les titres que vous lisez sont conservés dans le cache, donc les relire ne les télécharge pas à nouveau. Les téléchargements restent prioritaires. Désactivé, les titres conservés restent jusqu’à ce que vous vidiez le cache.
settings-audio-cache-limit = Espace pour les titres lus
# How much the songs kept on disk take up, of the most they may. { $used } and { $limit } are sizes, such as 312 MB and 2 GB.
settings-audio-cache-used = { $used } sur { $limit } utilisés
settings-history = Conserver l’historique d’écoute
settings-history-desc = Note ce que vous écoutez et combien vous en entendez, pour vos statistiques. Cela reste sur cet ordinateur et n’est envoyé nulle part. Désactivé, rien de nouveau n’est noté.
settings-history-data = Historique d’écoute
settings-clear-history = Effacer l’historique
settings-export-history = Exporter l’historique
settings-history-cleared = Historique d’écoute effacé
# { $count } is how many plays were written to the file.
settings-history-exported = { $count ->
    [one] { $count } lecture exportée
   *[other] { $count } lectures exportées
    }

## Keyboard shortcuts

settings-play-pause = Lire / mettre en pause
settings-space = Espace
settings-next-previous-song = Titre suivant / précédent
settings-ctrl = Ctrl
settings-volume-up-down = Monter / baisser le volume
settings-shortcut-seek = Reculer / avancer de 5 secondes dans le titre
settings-shortcut-jump = Aller à 0 %, 10 % … 90 % du titre
settings-shortcut-now-playing = Ouvrir / fermer la lecture en cours
settings-shortcut-device = Basculer entre les deux périphériques de sortie épinglés
settings-shortcut-like = Aimer le titre en cours, ou retirer le « J’aime »
settings-shortcut-command-palette = Palette de commandes (pages, paramètres, playlists et actions)
settings-shortcut-open-settings = Ouvrir les paramètres
settings-shortcut-toggle-window = Afficher ou masquer la fenêtre
settings-other-keyboard-shortcuts = Autres raccourcis clavier dans l’application
settings-search = Rechercher
settings-shortcut-find-in-list = Rechercher dans une liste de titres
settings-shift = Maj
settings-lyrics-and-now-playing = Paroles et lecture en cours
settings-shortcut-queue = Afficher / masquer la file d’attente
settings-shortcut-full-screen = Plein écran pour les paroles ou la vidéo
settings-shortcut-video-fill = Vidéo en plein écran : remplir ou ajuster
settings-mini-player-on-off = Activer / désactiver le mini-lecteur
settings-back-forward = Précédent / suivant
settings-alt = Alt
settings-shortcut-back-forward-mouse = Précédent / suivant avec la souris
settings-side-buttons = Boutons latéraux
settings-refresh-the-page = Actualiser la page
settings-f5-ctrl-r = F5 / Ctrl + R
settings-zoom-in-out = Agrandir / réduire
settings-shortcut-zoom-reset = Revenir à un zoom de 100 %
settings-shortcut-leave = Quitter le plein écran, la lecture en cours ou la sélection
settings-shortcut-undo = Annuler ce que le dernier message propose d’annuler
settings-shortcut-quit = Quitter, même avec Fermer vers la zone de notification activé
settings-esc = Échap

## Updates

settings-updates = Mises à jour
settings-updates-dev-build = Les mises à jour fonctionnent avec l’application installée ou portable. Vous utilisez une version de développement.
settings-checking-for-updates = Recherche de mises à jour…
settings-up-to-date = Vous utilisez la dernière version ({ $version }).
settings-update-downloading = Téléchargement de { $version }… { $percent } %
settings-update-ready = La version { $version } est prête. Elle s’installera à la fermeture d’Aeri.
settings-update-available = La version { $version } est disponible. { $step }
settings-update-failed = Impossible de rechercher les mises à jour : { $error }
settings-update-rate-limited = { $minutes ->
    [one] GitHub limite les recherches de mises à jour depuis votre réseau. Réessayez dans { $minutes } minute.
   *[other] GitHub limite les recherches de mises à jour depuis votre réseau. Réessayez dans { $minutes } minutes.
}
settings-version = Version { $version }.
settings-automatic-updates-desc-packaged = Recherche les nouvelles versions et vous avertit lorsqu’elles paraissent.
settings-automatic-updates-desc = Télécharge les nouvelles versions en arrière-plan et les installe à la fermeture de l’application.
settings-automatic-updates = Mises à jour automatiques
settings-update-channel = Canal de mise à jour
settings-nightly = Versions nocturnes
settings-stable = Stable
settings-status = État
settings-restart-to-update = Redémarrer pour mettre à jour
settings-download = Télécharger
settings-check-now = Vérifier maintenant
settings-another-copy = Autre installation
settings-another-copy-desc = Aeri est aussi installé depuis { $kind }. Commande de désinstallation : { $cmd }
# { $kind } above, for the copy from the .deb, the .rpm or the Arch package (install.sh stays as it is).
settings-another-copy-deb = le paquet .deb
settings-another-copy-arch = le paquet Arch
settings-another-copy-rpm = le paquet .rpm
settings-whats-new = Nouveautés
settings-whats-new-in = Nouveautés de { $version }

## About

settings-about-tagline = Un client natif et rapide pour YouTube Music.
settings-copy = Copier
settings-copy-version-tip = Double-cliquez pour copier la version
settings-version-copied = Version copiée
settings-log-files = Fichiers journaux
settings-log-files-desc = Le fichier aeri.log de cette session et aeri.prev.log de la précédente, à joindre à un rapport de bogue.
settings-about-lyrics-sources = Better Lyrics API : LRCLIB, QQ, KuGou et Better Lyrics TTML
settings-about-themes-credit = Créés par la communauté, beaucoup adaptés du catalogue Better Lyrics. Chaque carte indique les auteurs du thème.
settings-background = Arrière-plan
settings-about-background-credit = Portage de Kawarp, MIT © Better Lyrics
settings-fonts-and-icons = Polices et icônes
settings-about-fonts-credit = Inter, DM Sans, Google Sans Flex, Figtree, Instrument Sans (SIL OFL 1.1) • Lucide (ISC)
# { $shown } is { $count } written with its thousands separators.
settings-downloads-and-counting = { $count ->
    [one] Déjà { $shown } téléchargement
   *[other] Déjà { $shown } téléchargements
}
settings-counting-downloads = Comptage des téléchargements…
settings-sing-desc = Téléchargement de Chanter : { $size }
settings-sing-none = Non téléchargé
settings-sing-remove = Retirer
settings-sing-removed = Téléchargement de Chanter retiré
settings-sing-remove-failed = Impossible de retirer tout le téléchargement de Chanter : { $error }
