### Dialog titles, buttons and explanatory text.

dialog-clear-cache-title = Vider le cache ?
dialog-cache-freed-size = Cela libérera { $size }.
dialog-clear-history-title = Effacer l’historique d’écoute ?
dialog-clear-history-body = Toutes les lectures notées sur cet ordinateur sont supprimées, pour tous les comptes. Cette action est irréversible.
dialog-clear-recognized-title = Effacer les titres reconnus ?
dialog-clear-recognized-body = La liste des titres que vous avez reconnus est supprimée de cet ordinateur. Cette action est irréversible.
dialog-clear-recognized = Effacer les titres reconnus
dialog-cache-frees-space = Cela libérera de l’espace.
dialog-delete-playlist-title = Supprimer la playlist ?
dialog-delete-playlist = Supprimer la playlist
dialog-delete-upload-title = Supprimer le titre importé ?
dialog-delete-upload = Supprimer le titre importé
# Before each of the listener's own audio sources is added.
dialog-add-source-title = Ajouter cette source ?
dialog-add-source = Ajouter la source
# Before a theme that came by a link is downloaded. { $id }: the theme's ID in the link.
dialog-theme-link-title = Installer ce thème ?
dialog-theme-link-body = Aeri téléchargera le thème { $id } depuis la galerie de thèmes et l’appliquera.
# { $name }: the installed theme's name.
dialog-theme-link-replace = Il remplace votre thème installé { $name }, qui a le même identifiant.
dialog-theme-link-install = Installer le thème
# A link to one of the themes Aeri comes with. { $name }: its name.
dialog-theme-switch-title = Changer de thème ?
dialog-theme-switch-body = Passer au thème intégré { $name } ?
dialog-theme-switch = Changer
dialog-theme-update-title = Mettre à jour { $name } ?
dialog-theme-update-body = Une nouvelle version de ce thème est disponible. Vos paramètres restent inchangés.
dialog-theme-update-changelog = Nouveautés : { $text }
dialog-theme-updates-title = Mises à jour des thèmes
dialog-theme-update = Mettre à jour
dialog-theme-update-all = Tout mettre à jour
dialog-theme-updates-later = Pas maintenant
dialog-theme-updating = Mise à jour…
dialog-theme-updated = Mis à jour
# { $name }: what the source calls itself. { $host }: the host name in its address.
dialog-add-source-body = { $name } ({ $host }) recevra le titre et l’artiste des titres que vous lisez et de ceux à suivre, ainsi que de ceux que vous téléchargez si vous activez Télécharger depuis les sources, et pourra voir votre adresse IP, ou celle de votre proxy si vous en utilisez un. Aeri ne fournit ni ne vérifie les sources. N’ajoutez que celles auxquelles vous faites confiance et que vous avez le droit d’utiliser.
dialog-name = Nom
dialog-my-playlist = Ma playlist
dialog-search-playlists = Rechercher dans vos playlists
dialog-private-desc = Privée · visible par vous uniquement
dialog-playlist-name = Nom de la playlist
dialog-description = Description
dialog-optional-description = Ajouter une description facultative
dialog-visibility = Visibilité
dialog-private = Privée
dialog-unlisted = Non répertoriée
dialog-public = Publique
dialog-visibility-prompt = Inchangée. Choisissez qui peut accéder à la playlist.
dialog-turn-off = Désactiver
dialog-stop-collaboration = Désactiver la collaboration ?
dialog-stop-collaboration-desc = Les collaborateurs seront retirés de la playlist. Les titres ajoutés seront conservés.
dialog-collaboration-allow = Les collaborateurs peuvent ajouter des titres.
dialog-collaboration-allow-private = Les collaborateurs peuvent ajouter des titres. Cette playlist privée deviendra non répertoriée.
dialog-new-collaborators = Autoriser de nouveaux collaborateurs
dialog-new-collaborators-desc = Désactivez cette option pour bloquer les nouvelles inscriptions par lien.
dialog-copy-invite = Copier le lien d’invitation
dialog-invite-copied = Lien copié. Toute personne qui l’ouvre peut ajouter des titres.
dialog-invite-instructions = Envoyez le lien aux personnes à inviter. Elles rejoindront la playlist depuis YouTube Music.
dialog-invites-off = Les nouveaux collaborateurs ne peuvent pas rejoindre la playlist. Autorisez-les pour obtenir un lien d’invitation.
dialog-collaborators = Collaborateurs
dialog-no-collaborators = Personne n’a encore rejoint la playlist.
dialog-no-credits = YouTube Music n’a pas de crédits pour celui-ci. Seuls les titres en ont, pas les vidéos.
dialog-credits-failed = Impossible de charger les crédits.
dialog-delete-playlist-body = « { $title } » sera retirée de votre bibliothèque YouTube Music. Cette action est irréversible.
dialog-delete-upload-body = « { $title } » sera supprimé de vos titres importés dans YouTube Music. Cette action est irréversible.
dialog-download-count = Télécharger ({ $count })
dialog-edit-playlist = Modifier la playlist
dialog-picture = Image
dialog-change-picture = Changer d’image
dialog-remove-picture = Supprimer
dialog-download-body = Titres restant à télécharger : { $count }. Le téléchargement se fait en arrière-plan, en commençant par le titre en cours.
dialog-download-collection-body = Titres de « { $title } » restant à télécharger : { $count }. Le téléchargement se fait en arrière-plan, en commençant par le titre en cours.
dialog-add-duplicates-title = Déjà dans la playlist
dialog-add-duplicates-some = Certains de ces titres sont déjà dans « { $title } ». Les ajouter quand même ?
dialog-add-duplicates-body =
    { $count ->
        [one] « { $songs } » est déjà dans « { $title } ». L’ajouter quand même ?
       *[other] { $more ->
            [0] Ces { $count } titres sont déjà dans « { $title } » : { $songs }. Les ajouter quand même ?
           *[other] Ces { $count } titres sont déjà dans « { $title } » : { $songs } et { $more } de plus. Les ajouter quand même ?
        }
    }
dialog-add-anyway = Ajouter quand même
dialog-skip-duplicates = Ignorer les doublons
dialog-lyrics-title = Rechercher des paroles
dialog-lyrics-field-title = Titre
dialog-lyrics-hint-title = Titre du morceau
dialog-lyrics-field-artist = Artiste
dialog-lyrics-hint-artist = Nom de l’artiste
dialog-lyrics-field-album = Album
dialog-lyrics-hint-album = Facultatif
dialog-lyrics-field-duration = Durée
dialog-lyrics-hint-duration = ex. 3:45
dialog-lyrics-search = Rechercher
dialog-lyrics-import = Importer un fichier…
dialog-lyrics-searching = Recherche…
dialog-lyrics-no-results = Aucune parole trouvée. Essayez d’ajuster le titre ou l’artiste, ou importez un fichier.
dialog-lyrics-import-empty = Ce fichier ne contient aucune parole utilisable.
dialog-lyrics-import-failed = Impossible de lire le fichier : { $error }
dialog-lyrics-import-too-large = Ce fichier est trop volumineux pour des paroles (plus de { $limit } Mo).
dialog-lyrics-import-not-utf8 = Ce fichier n’est pas du texte UTF-8 ou UTF-16, il ne peut donc pas être lu comme des paroles.
dialog-lyrics-search-failed = Impossible de joindre les services de paroles. Vérifiez votre connexion et réessayez.
dialog-lyrics-file-filter = Paroles
lyrics-source-local-file = Fichier local
dialog-lyrics-lines =
    { $count ->
        [one] { $count } ligne
       *[other] { $count } lignes
    }
dialog-export-playlist = Exporter la playlist
dialog-export-csv = Enregistrer en CSV…
dialog-export-json = Enregistrer en JSON…
dialog-export-extension = Utilisez l’extension .{ $extension } pour ce format.

dialog-move-downloads-title = ytm-rs s’appelle désormais Aeri
dialog-move-downloads-body = Votre musique téléchargée se trouve dans l’ancien dossier. La déplacer dans le nouveau ?
dialog-move-downloads-from = Ancien dossier
dialog-move-downloads-to = Nouveau dossier
dialog-move-downloads = Déplacer vers Aeri
dialog-move-downloads-keep = Garder l’ancien dossier
dialog-move-downloads-moving = Déplacement de votre musique…
dialog-pair-phone-title = Associer un téléphone
dialog-pair-phone-body = Sur votre téléphone, ouvrez Settings › Computer et saisissez ce code. Il est valable deux minutes.
dialog-pair-phone-left = Encore { $time }
dialog-pair-phone-out = Ce code a expiré.
dialog-pair-phone-new = Nouveau code
dialog-pair-phone-address =
    { $count ->
        [one] Si votre téléphone n’affiche pas cet ordinateur, saisissez-y cette adresse : { $address }
       *[other] Si votre téléphone n’affiche pas cet ordinateur, saisissez-y l’une de ces adresses : { $address }
    }
dialog-pair-phone-firewall = Si votre téléphone ne peut pas se connecter, le pare-feu de cet ordinateur le bloque peut-être. Autorisez le port TCP { $port } sur votre réseau.
